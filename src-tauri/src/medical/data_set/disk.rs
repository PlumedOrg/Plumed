//! Downloaded data sets on disk, in the folder of their kind in the app data
//! folder (`medical-data/`, `dictation-rules/`): one `<version>/` folder per set (its signed manifest and its
//! files) and `active.json` naming the one in use. Written with Claude Code.

use super::manifest::{self, parse_signed, Encoding, Manifest, ManifestFile};
use super::{SetError, Spec};
use crate::utils::atomic_file::write_atomic;
use crate::utils::verified_file::{VerifiedFile, VerifyError};
use crate::utils::verified_gzip::VerifiedGzip;
use log::warn;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const ACTIVE_FILE: &str = "active.json";
const STAGING_PREFIX: &str = ".staging-";

#[derive(Serialize, Deserialize)]
struct ActivePointer {
    version: String,
}

/// The active version, `None` when no downloaded set is active.
pub fn read_active(dir: &Path) -> Result<Option<String>, String> {
    let path = dir.join(ACTIVE_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<ActivePointer>(&text)
            .map(|p| Some(p.version))
            .map_err(|e| format!("Invalid {ACTIVE_FILE}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Writes `active.json` through a temp file and a rename, so a crash never
/// leaves half a file.
pub fn write_active(dir: &Path, version: &str) -> Result<(), String> {
    let json = serde_json::to_string(&ActivePointer {
        version: version.to_string(),
    })
    .map_err(|e| e.to_string())?;
    write_atomic(&dir.join(ACTIVE_FILE), json).map_err(|e| e.to_string())
}

/// The files of the set in `set_dir`, after checking the manifest signature
/// and every file's size and SHA-256 again (the disk may have changed).
pub fn read_verified(
    spec: &Spec,
    set_dir: &Path,
    version: &str,
    key: &str,
    app_version: &semver::Version,
) -> Result<HashMap<String, String>, String> {
    let read = |name: &str| fs::read(set_dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let signature = String::from_utf8(read(spec.signature_file)?).map_err(|e| e.to_string())?;
    let (manifest, _) = parse_signed(
        spec,
        key,
        &read(spec.manifest_file)?,
        &signature,
        app_version,
    )?;
    if manifest.version != version {
        return Err(format!(
            "Folder {version} holds version {}",
            manifest.version
        ));
    }
    let mut files = HashMap::new();
    for file in &manifest.files {
        let bytes = read(&file.name)?;
        if bytes.len() as u64 != file.size || manifest::sha256_hex(&bytes) != file.sha256 {
            return Err(format!("{} does not match the manifest", file.name));
        }
        let text = String::from_utf8(bytes).map_err(|e| format!("{}: {e}", file.name))?;
        files.insert(file.name.clone(), text);
    }
    Ok(files)
}

/// Saves the signed manifest next to the files it lists.
pub fn write_manifest(
    spec: &Spec,
    set_dir: &Path,
    manifest: &[u8],
    signature: &str,
) -> Result<(), String> {
    fs::write(set_dir.join(spec.manifest_file), manifest).map_err(|e| e.to_string())?;
    fs::write(set_dir.join(spec.signature_file), signature).map_err(|e| e.to_string())
}

/// One file of a set being written into a staging folder, downloaded or
/// copied from files the user picked: refused unless its size and SHA-256
/// are those of its manifest entry, and for a gzip stream unless the stream
/// too has its signed size and SHA-256 (decompressed as it comes, never past
/// the signed size: see [`VerifiedGzip`]).
pub struct StagedFile<'a> {
    entry: &'a ManifestFile,
    out: StagedOut,
}

#[allow(
    clippy::large_enum_variant,
    reason = "one lives at a time, while a file is staged"
)]
enum StagedOut {
    Plain(VerifiedFile),
    Gzip(VerifiedGzip),
}

impl<'a> StagedFile<'a> {
    /// `entry` comes from a checked manifest, so its name is allowlisted;
    /// `incoming` says how the bytes written arrive.
    pub fn create(
        staging: &Path,
        entry: &'a ManifestFile,
        incoming: Encoding,
    ) -> Result<Self, SetError> {
        let path = staging.join(&entry.name);
        let out = match incoming {
            Encoding::Plain => {
                VerifiedFile::create(&path, entry.size, &entry.sha256).map(StagedOut::Plain)
            }
            Encoding::Gzip(gzip) => {
                VerifiedGzip::create(&path, gzip.size, &gzip.sha256, entry.size, &entry.sha256)
                    .map(StagedOut::Gzip)
            }
        };
        Ok(Self {
            entry,
            out: out.map_err(SetError::other)?,
        })
    }

    pub fn write(&mut self, chunk: &[u8]) -> Result<(), SetError> {
        let result = match &mut self.out {
            StagedOut::Plain(out) => out.write(chunk),
            StagedOut::Gzip(out) => out.write(chunk),
        };
        result.map_err(|e| staged_error(&self.entry.name, e))
    }

    pub fn finish(self) -> Result<(), SetError> {
        let result = match self.out {
            StagedOut::Plain(out) => out.finish(),
            StagedOut::Gzip(out) => out.finish(),
        };
        result.map_err(|e| staged_error(&self.entry.name, e))
    }
}

fn staged_error(name: &str, e: VerifyError) -> SetError {
    match e {
        VerifyError::Mismatch => SetError::FileMismatch {
            name: name.to_owned(),
        },
        VerifyError::Io(e) => SetError::other(e),
    }
}

/// Copies the files of `manifest` from the files the user picked (found by
/// size and hash, the file itself or its gzip stream, see
/// [`super::picked::data_file`]) into `staging`, checking each one again
/// while copying.
pub fn stage_picked(
    staging: &Path,
    manifest: &Manifest,
    picked: &[PathBuf],
) -> Result<(), SetError> {
    for entry in &manifest.files {
        let (path, incoming) = super::picked::data_file(entry, picked)?;
        let mut staged = StagedFile::create(staging, entry, incoming)?;
        let mut file = fs::File::open(path).map_err(SetError::other)?;
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer).map_err(SetError::other)?;
            if read == 0 {
                break;
            }
            staged.write(&buffer[..read])?;
        }
        staged.finish()?;
    }
    Ok(())
}

/// A new empty folder in `dir` to download a set into.
pub fn new_staging(dir: &Path) -> Result<PathBuf, String> {
    let staging = dir.join(format!("{STAGING_PREFIX}{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    Ok(staging)
}

/// Renames the complete `staging` folder to `dir/<version>` (replacing a
/// leftover folder of the same version, never the active one).
pub fn commit_staging(dir: &Path, staging: &Path, version: &str) -> Result<(), String> {
    let target = dir.join(version);
    if read_active(dir).ok().flatten().as_deref() == Some(version) {
        return Err(format!("Version {version} is already active"));
    }
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    fs::rename(staging, &target).map_err(|e| e.to_string())
}

fn remove_dir(path: &Path) {
    if let Err(e) = fs::remove_dir_all(path) {
        warn!("Could not delete {}: {e}", path.display());
    }
}

pub fn remove_set(dir: &Path, version: &str) {
    remove_dir(&dir.join(version));
}

/// Deletes every set and leftover staging folder but `keep`.
pub fn remove_others(dir: &Path, keep: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && entry.file_name() != keep {
            remove_dir(&path);
        }
    }
}

/// Deletes `active.json` then every set.
pub fn remove_all(dir: &Path) -> Result<(), String> {
    match fs::remove_file(dir.join(ACTIVE_FILE)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    remove_others(dir, "");
    Ok(())
}
