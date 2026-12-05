//! Offline model install (Plumed fork, written with Claude Code): when no
//! source can be reached from the app, the user downloads the files with the
//! browser (`download_links`) and picks them (`install_picked`).
//!
//! Picked files are matched to the variant's files by size, then SHA-256, so
//! their names do not matter (a browser may add " (1)"). A file already
//! complete in the model folder (left by a failed download) counts as found.

use super::catalog::{ModelFile, Variant};
use super::store::{self, Source};
use crate::utils::verified_file::file_sha256;
use plumed_relay_protocol::models::{hub_path, HUB_URL};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OfflineInstallError {
    /// Files of the variant found neither among the picked files nor in the
    /// model folder (names in the repository).
    Missing {
        files: Vec<String>,
    },
    /// A download of this model is running.
    Busy,
    Unavailable,
    Io {
        detail: String,
    },
}

impl From<io::Error> for OfflineInstallError {
    fn from(e: io::Error) -> Self {
        Self::Io {
            detail: e.to_string(),
        }
    }
}

/// Hugging Face links downloading each file of `variant` in a browser
/// (`download=true` makes Hugging Face send it as an attachment).
pub fn download_links(variant: &Variant) -> Vec<String> {
    let repo = variant.family.repo;
    variant
        .files
        .iter()
        .map(|f| {
            format!(
                "{HUB_URL}{}?download=true",
                hub_path(repo.repo, repo.revision, f.path)
            )
        })
        .collect()
}

/// Installs `variant` from the picked `paths` into `root`, marked
/// [`Source::Offline`]. Nothing is marked installed unless every file is
/// found with its published hash.
pub fn install_picked(
    root: &Path,
    variant: &Variant,
    paths: &[PathBuf],
) -> Result<(), OfflineInstallError> {
    let dir = store::variant_dir(root, variant);
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for file in variant.files {
        match find_file(&dir, file, paths)? {
            Some(path) => found.push((file, path)),
            None => missing.push(file.path.to_owned()),
        }
    }
    if !missing.is_empty() {
        return Err(OfflineInstallError::Missing { files: missing });
    }
    fs::create_dir_all(&dir)?;
    for (file, path) in found {
        let target = dir.join(file.local_name);
        if path == target {
            continue;
        }
        // Copied beside, then renamed: the folder never holds half a file
        // under the name the engine loads.
        let partial = store::partial_path(&dir, file.local_name);
        fs::copy(&path, &partial)?;
        fs::rename(&partial, &target)?;
    }
    store::write_marker(root, variant, Source::Offline)?;
    Ok(())
}

/// The picked file (or the one already in `dir`) with `file`'s size and hash.
fn find_file(dir: &Path, file: &ModelFile, paths: &[PathBuf]) -> io::Result<Option<PathBuf>> {
    let in_place = dir.join(file.local_name);
    let candidates = std::iter::once(&in_place).chain(paths);
    for path in candidates {
        let size_ok = fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == file.size);
        if size_ok && file_sha256(path)? == file.sha256 {
            return Ok(Some(path.clone()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::store::tests::{temp_root, tiny_variant};

    fn picked(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn links_point_to_hugging_face_downloads_at_the_pinned_revision() {
        let links = download_links(tiny_variant());
        assert_eq!(
            links[0],
            "https://huggingface.co/owner/tiny/resolve/0123456789abcdef0123456789abcdef01234567/x/a.bin?download=true"
        );
        assert_eq!(links.len(), 2);
    }

    #[test]
    fn renamed_files_in_any_order_install_the_variant() {
        let root = temp_root();
        let downloads = root.join("Downloads");
        let variant = tiny_variant();
        let paths = vec![
            picked(&downloads, "b (1).bin", b"beta!"),
            picked(&downloads, "unrelated.txt", b"hello"),
            picked(&downloads, "a.bin", b"alpha"),
        ];
        install_picked(&root, variant, &paths).unwrap();
        assert_eq!(
            store::installed_source(&root, variant),
            Some(Source::Offline)
        );
        assert!(store::verify(&root, variant).unwrap());
        assert!(downloads.join("a.bin").exists(), "picked files are copied");
    }

    #[test]
    fn a_missing_or_altered_file_installs_nothing() {
        let root = temp_root();
        let downloads = root.join("Downloads");
        let variant = tiny_variant();
        let paths = vec![
            picked(&downloads, "a.bin", b"alpha"),
            // Right size, wrong bytes.
            picked(&downloads, "b.bin", b"BETA!"),
        ];
        let error = install_picked(&root, variant, &paths).unwrap_err();
        assert_eq!(
            error,
            OfflineInstallError::Missing {
                files: vec!["b.bin".to_owned()]
            }
        );
        assert_eq!(store::installed_source(&root, variant), None);
    }

    #[test]
    fn a_file_left_by_a_failed_download_counts() {
        let root = temp_root();
        let variant = tiny_variant();
        let dir = store::variant_dir(&root, variant);
        picked(&dir, variant.files[0].local_name, b"alpha");
        let paths = vec![picked(&root.join("Downloads"), "b.bin", b"beta!")];
        install_picked(&root, variant, &paths).unwrap();
        assert_eq!(
            store::installed_source(&root, variant),
            Some(Source::Offline)
        );
    }
}
