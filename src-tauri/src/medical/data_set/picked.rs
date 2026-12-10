//! Set files the user downloaded with a browser and picked (Plumed fork,
//! written with Claude Code). They are found by content, not by name, since a
//! browser may rename a download ("manifest (1).json"): the manifest and its
//! signature are the pair that verifies, a data file is the one with its
//! manifest entry's size and SHA-256. A file under its published name is
//! always a candidate, so its errors (bad signature, wrong content) are the
//! ones reported.

use super::manifest::{Encoding, Manifest, ManifestFile, MAX_MANIFEST_SIZE, MAX_SIGNATURE_SIZE};
use super::{checked_manifest, SetError, Spec};
use crate::utils::verified_file::file_sha256;
use std::fs;
use std::path::{Path, PathBuf};

/// The signed manifest of a set, found among the picked files and checked.
pub struct SignedManifest {
    pub manifest: Vec<u8>,
    pub signature: String,
    pub parsed: Manifest,
    pub newer: bool,
}

/// Whether the picked files hold a manifest of the set `spec` describes
/// (signature not checked yet).
pub fn holds_manifest(spec: &Spec, paths: &[PathBuf]) -> bool {
    !manifests(spec, paths).is_empty()
}

/// The manifest and signature pair among `paths` that passes
/// [`checked_manifest`]. When none does, the first error, trying files
/// under their published names first.
pub fn signed_manifest(
    spec: &Spec,
    key: &str,
    app_version: &semver::Version,
    active: &str,
    paths: &[PathBuf],
) -> Result<SignedManifest, SetError> {
    let manifests = manifests(spec, paths);
    let signatures = small_files(spec.signature_file, paths, MAX_SIGNATURE_SIZE, |bytes| {
        std::str::from_utf8(bytes).is_ok_and(|text| text.contains("trusted comment:"))
    });
    let missing = |name: &str| SetError::MissingFile {
        name: name.to_string(),
    };
    if manifests.is_empty() {
        return Err(missing(spec.manifest_file));
    }
    if signatures.is_empty() {
        return Err(missing(spec.signature_file));
    }
    let mut first_error = None;
    for manifest in &manifests {
        for signature in &signatures {
            let Ok(signature) = String::from_utf8(signature.clone()) else {
                first_error.get_or_insert(SetError::BadSignature {
                    detail: "not UTF-8".to_string(),
                });
                continue;
            };
            match checked_manifest(spec, key, manifest, &signature, app_version, active) {
                Ok((parsed, newer)) => {
                    return Ok(SignedManifest {
                        manifest: manifest.clone(),
                        signature,
                        parsed,
                        newer,
                    })
                }
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
    }
    Err(first_error.unwrap_or_else(|| missing(spec.manifest_file)))
}

/// The picked file holding `entry`, whatever its name, and how: the file
/// itself (its size and SHA-256) or, for a set published compressed, its
/// gzip stream as published (the stream's signed size and SHA-256).
pub fn data_file<'a, 'e>(
    entry: &'e ManifestFile,
    paths: &'a [PathBuf],
) -> Result<(&'a Path, Encoding<'e>), SetError> {
    let mut forms = vec![(entry.size, entry.sha256.as_str(), Encoding::Plain)];
    if let Some(gzip) = &entry.gzip {
        forms.push((gzip.size, gzip.sha256.as_str(), Encoding::Gzip(gzip)));
    }
    for path in paths {
        let Ok(meta) = fs::metadata(path) else {
            continue;
        };
        if !meta.is_file() || forms.iter().all(|(size, _, _)| meta.len() != *size) {
            continue;
        }
        let hash = file_sha256(path).map_err(SetError::other)?;
        let found = forms
            .iter()
            .find(|(size, sha256, _)| meta.len() == *size && hash == *sha256);
        if let Some(&(_, _, incoming)) = found {
            return Ok((path, incoming));
        }
    }
    let asset = entry.asset_name();
    if paths
        .iter()
        .any(|path| has_name(path, &entry.name) || has_name(path, &asset))
    {
        Err(SetError::FileMismatch {
            name: entry.name.clone(),
        })
    } else {
        Err(SetError::MissingFile {
            name: entry.name.clone(),
        })
    }
}

/// Contents of the picked files that may be a manifest of this set: the
/// file under its published name, then any JSON manifest listing only files
/// this set allows (so a manifest of the other set is not one).
fn manifests(spec: &Spec, paths: &[PathBuf]) -> Vec<Vec<u8>> {
    small_files(spec.manifest_file, paths, MAX_MANIFEST_SIZE, |bytes| {
        serde_json::from_slice::<Manifest>(bytes).is_ok_and(|m| {
            !m.files.is_empty()
                && m.files
                    .iter()
                    .all(|f| spec.allowed.contains(&f.name.as_str()))
        })
    })
}

/// Contents of the picked files up to `max` bytes named `name` (first), or
/// whose content `looks_right`. Unreadable files are skipped.
fn small_files(
    name: &str,
    paths: &[PathBuf],
    max: u64,
    looks_right: impl Fn(&[u8]) -> bool,
) -> Vec<Vec<u8>> {
    let (named, others): (Vec<&PathBuf>, Vec<&PathBuf>) =
        paths.iter().partition(|path| has_name(path, name));
    let read = |path: &&PathBuf| {
        let small = fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= max);
        small.then(|| fs::read(path).ok()).flatten()
    };
    named
        .iter()
        .filter_map(read)
        .chain(
            others
                .iter()
                .filter_map(read)
                .filter(|bytes| looks_right(bytes)),
        )
        .collect()
}

fn has_name(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|n| n == name)
}
