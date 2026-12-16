//! Plumed fork: a speech model folder imposed by the administrator policy
//! (`model_folder` in `policy.json`), for computers that cannot or must not
//! download one. The folder holds the engine files under their usual names
//! (`catalog::ENGINE_FILES`) and must belong to the administrator, like
//! `policy.json`. It is used when its files are identical to a catalog variant
//! (size and SHA-256, checked once per run), or, with
//! `allow_non_plumed_models`, as soon as the engine files are there. A refused
//! folder leaves Plumed without a model: nothing is downloaded instead.

use super::catalog::{self, Variant};
use super::store;
use crate::admin::admin::report;
use log::info;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug)]
pub enum AdminModelKind {
    /// Identical to this catalog variant.
    Catalog(&'static Variant),
    /// Not a Plumed model, accepted with `allow_non_plumed_models`.
    Other,
}

#[derive(Debug)]
pub struct AdminModel {
    pub dir: PathBuf,
    pub kind: AdminModelKind,
}

impl AdminModel {
    /// The catalog variant it matches, if any.
    pub fn variant(&self) -> Option<&'static Variant> {
        match self.kind {
            AdminModelKind::Catalog(variant) => Some(variant),
            AdminModelKind::Other => None,
        }
    }
}

/// Whether the policy imposes a model folder, accepted or not: while it does,
/// the user can neither download nor choose a speech model.
pub fn is_imposed() -> bool {
    crate::admin::policy::current().model_folder.is_some()
}

/// The imposed model folder once accepted. Evaluated on first use (hashing a
/// model takes a few seconds), then kept for the run.
pub fn imposed() -> Option<&'static AdminModel> {
    static MODEL: OnceLock<Option<AdminModel>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            let policy = crate::admin::policy::current();
            let folder = policy.model_folder.as_deref()?;
            evaluate(
                Path::new(folder),
                policy.allow_non_plumed_models,
                catalog::VARIANTS,
                crate::admin::admin::check_trusted,
            )
            .inspect_err(|e| {
                report(
                    log::Level::Error,
                    format!("Administrator model folder refused: {e}"),
                )
            })
            .ok()
        })
        .as_ref()
}

fn evaluate(
    dir: &Path,
    allow_other: bool,
    variants: &'static [Variant],
    check: impl Fn(&Path) -> Result<(), String>,
) -> Result<AdminModel, String> {
    check(dir)?;
    let accepted = |kind| AdminModel {
        dir: dir.to_path_buf(),
        kind,
    };
    let matching = variants.iter().find(|variant| {
        variant.files.iter().all(|file| {
            let path = dir.join(file.local_name);
            check(&path).is_ok() && store::file_matches(&path, file).unwrap_or(false)
        })
    });
    match (matching, allow_other) {
        (Some(variant), _) => {
            info!(
                "Administrator model folder {} accepted: {}",
                dir.display(),
                variant.id
            );
            Ok(accepted(AdminModelKind::Catalog(variant)))
        }
        (None, false) => Err(format!(
            "{} is not a Plumed model (set allow_non_plumed_models to use it)",
            dir.display()
        )),
        (None, true) => {
            for name in catalog::ENGINE_FILES {
                let path = dir.join(name);
                check(&path)?;
                if !path.is_file() {
                    return Err(format!("{} is missing", path.display()));
                }
            }
            info!(
                "Administrator model folder {} accepted: not a Plumed model",
                dir.display()
            );
            Ok(accepted(AdminModelKind::Other))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::store::tests::{temp_root, tiny_variant};
    use std::fs;

    fn trusted(_: &Path) -> Result<(), String> {
        Ok(())
    }

    fn variants() -> &'static [Variant] {
        std::slice::from_ref(tiny_variant())
    }

    /// A folder holding the tiny variant's files under their local names.
    fn folder(a: &[u8]) -> PathBuf {
        let dir = temp_root();
        let files = variants()[0].files;
        fs::write(dir.join(files[0].local_name), a).unwrap();
        fs::write(dir.join(files[1].local_name), b"beta!").unwrap();
        dir
    }

    fn engine_files(dir: &Path) {
        for name in catalog::ENGINE_FILES {
            fs::write(dir.join(name), b"x").unwrap();
        }
    }

    #[test]
    fn a_folder_identical_to_a_variant_is_that_variant() {
        let dir = folder(b"alpha");
        let model = evaluate(&dir, false, variants(), trusted).unwrap();
        assert_eq!(model.variant().map(|v| v.id), Some("ultra-int8"));
        assert_eq!(model.dir, dir);
    }

    #[test]
    fn another_model_is_refused_unless_allowed() {
        // Same size as "alpha", other hash.
        let dir = folder(b"ALPHA");
        assert!(evaluate(&dir, false, variants(), trusted).is_err());
        // Allowed, but the engine files are not there yet.
        assert!(evaluate(&dir, true, variants(), trusted).is_err());
        engine_files(&dir);
        let model = evaluate(&dir, true, variants(), trusted).unwrap();
        assert!(matches!(model.kind, AdminModelKind::Other));
    }

    #[test]
    fn an_untrusted_folder_or_file_is_refused() {
        let dir = folder(b"alpha");
        engine_files(&dir);
        let folder_refused = |_: &Path| Err("not owned by root".to_string());
        assert!(evaluate(&dir, true, variants(), folder_refused).is_err());
        // A trusted folder whose files anyone could have written.
        let files_refused = |path: &Path| match path == dir {
            true => Ok(()),
            false => Err("writable by others".to_string()),
        };
        assert!(evaluate(&dir, false, variants(), files_refused).is_err());
        assert!(evaluate(&dir, true, variants(), files_refused).is_err());
    }
}
