//! The data sets Plumed can update without an app update (Plumed fork, see
//! `medical-data/SOURCE.md`): for each [`Kind`], the set bundled with the
//! app, or a newer signed set downloaded from its GitHub release. The one
//! place that knows which: everything reads [`active`]. The bundled set stays
//! the fallback whenever a downloaded one is missing, corrupt, for another
//! model or does not parse. Written with Claude Code.
//!
//! Two kinds: the French medical data ([`ActiveData`], `medical-data`
//! release) and the dictation rules ([`DictationData`], `dictation-rules`
//! release). They share the signing key, the checks and the disk layout.

mod dictation;
pub mod diff;
mod disk;
mod error;
pub mod manifest;
mod picked;
pub use picked::holds_manifest;
#[cfg(test)]
mod tests;

pub use dictation::DictationData;
pub use disk::StagedFile;
pub use error::SetError;

use super::drug_names::DrugNames;
use super::drug_rules::{Bundled, DrugRules};
use crate::engine::confusion::ConfusionGroups;
use crate::engine::phrase_boost::list::parse_boost_list;
use log::{info, warn};
use manifest::DataVersion;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use tauri::{AppHandle, Manager};

/// The model the bundled rules were mined from (UltiMed v2). Every variant,
/// v1 included, uses them, see `model::catalog::VARIANTS`.
/// A downloaded set for another model is refused.
pub const MODEL_ID: &str = "ultimed-v2";
/// Version of the bundled data, the same shape as a manifest version.
pub const BUNDLED_VERSION: &str = "2026.12.10.1";

/// Where a kind of set is published and stored, and its files.
#[derive(Debug)]
pub struct Spec {
    /// The GitHub release tag, also the folder in the app data folder.
    pub name: &'static str,
    /// Version of the bundled set, the same shape as a manifest version.
    pub bundled_version: &'static str,
    pub manifest_file: &'static str,
    pub signature_file: &'static str,
    /// Files a manifest may list, in the order the review shows them.
    pub allowed: &'static [&'static str],
    /// Files a manifest must list.
    pub required: &'static [&'static str],
}

/// A kind of updatable data set: its bundled form, how verified files
/// become usable data, and where the data in use is kept.
pub trait Kind: Sized + Send + Sync + 'static {
    const SPEC: &'static Spec;
    fn bundled() -> Self;
    /// A downloaded set from its verified files, refused when they do not
    /// parse well enough to replace the bundled set.
    fn from_files(version: &str, files: HashMap<String, String>) -> Result<Self, String>;
    /// The bundled set under its file names, as a downloaded set has it.
    fn bundled_files() -> HashMap<String, String>;
    /// Downloaded version, `None` for the bundled set.
    fn downloaded(&self) -> Option<&str>;
    /// The data in use, `None` until first read.
    fn slot() -> &'static Mutex<Option<Arc<Self>>>;

    /// Version shown to the user and compared with online sets.
    fn version(&self) -> &str {
        self.downloaded().unwrap_or(Self::SPEC.bundled_version)
    }
}

/// Rule file names, in the order they apply: UltiMed's, then Plumed's own
/// (last, so it also respells what an UltiMed rule wrote). A downloaded set
/// must have all of them. Keep the file table of
/// the website page website/src/content/docs/docs/fonctionnalites/corrections.md in sync.
pub const RULE_FILES: [&str; 7] = [
    "drug_fix_rules.jsonl",
    "dictionary_fix_rules.jsonl",
    "parhaf_fix_rules.jsonl",
    "parrot_fix_rules.jsonl",
    "acronyms_fix_rules.jsonl",
    "manual_fix_rules.jsonl",
    "plumed_fix_rules.jsonl",
];
/// Optional in a downloaded set: missing means the bundled one is kept.
pub const CONFUSION_FILE: &str = "confusion_groups.jsonl";
pub const PHRASE_FILE: &str = "french_medical.txt";
/// Drug name lists (Corrections > Clean-up options), also optional; known
/// from Plumed 1.11.0 on, so a set listing them needs that `min_app_version`.
pub const DCI_FILE: &str = "dci.txt";
pub const BRANDS_FILE: &str = "brands.tsv";

const MEDICAL_SPEC: Spec = Spec {
    name: "medical-data",
    bundled_version: BUNDLED_VERSION,
    manifest_file: "manifest.json",
    signature_file: "manifest.json.minisig",
    allowed: &[
        RULE_FILES[0],
        RULE_FILES[1],
        RULE_FILES[2],
        RULE_FILES[3],
        RULE_FILES[4],
        RULE_FILES[5],
        RULE_FILES[6],
        PHRASE_FILE,
        CONFUSION_FILE,
        DCI_FILE,
        BRANDS_FILE,
    ],
    required: &RULE_FILES,
};

/// Plumed-only rules, same JSONL shape as UltiMed's `manual_fix_rules.jsonl`.
pub(super) const PLUMED_RULES: &str =
    include_str!("../../../medical-data/plumed-rules/plumed_fix_rules.jsonl");
/// The bundled rule files, in the order of [`RULE_FILES`].
const BUNDLED_RULES: [&str; 7] = [
    include_str!("../../../medical-data/regex-fixes/drug_fix_rules.jsonl"),
    include_str!("../../../medical-data/regex-fixes/dictionary_fix_rules.jsonl"),
    include_str!("../../../medical-data/regex-fixes/parhaf_fix_rules.jsonl"),
    include_str!("../../../medical-data/regex-fixes/parrot_fix_rules.jsonl"),
    include_str!("../../../medical-data/regex-fixes/acronyms_fix_rules.jsonl"),
    include_str!("../../../medical-data/regex-fixes/manual_fix_rules.jsonl"),
    PLUMED_RULES,
];
pub(super) const BUNDLED_CONFUSION_GROUPS: &str =
    include_str!("../../../medical-data/regex-fixes/confusion_groups.jsonl");
pub(super) const BUNDLED_PHRASE_LIST: &str =
    include_str!("../../../medical-data/phrase-boosting/french_medical.txt");
pub(super) const BUNDLED_DCI: &str = include_str!("../../../medical-data/drug-names/dci.txt");
pub(super) const BUNDLED_BRANDS: &str = include_str!("../../../medical-data/drug-names/brands.tsv");
/// Parsed once and shared, since the bundled set is rebuilt on every read
/// before [`init`].
static BUNDLED_DRUG_NAMES: LazyLock<Arc<DrugNames>> =
    LazyLock::new(|| Arc::new(DrugNames::parse(BUNDLED_DCI, BUNDLED_BRANDS)));

pub(super) fn bundled_drug_names() -> Arc<DrugNames> {
    BUNDLED_DRUG_NAMES.clone()
}

/// Minisign public key of the `medical-data` release, set at build time
/// (base64 key line of `plumed-rules.pub`, the `PLUMED_RULES_PUBKEY`
/// repository secret, set on 2026-11-21). Unset means the feature is inert.
const PUBLIC_KEY: Option<&str> = option_env!("PLUMED_RULES_PUBKEY");

/// Highest share of unusable lines a downloaded rule set may have.
const MAX_UNUSABLE_SHARE: f64 = 0.05;

/// Correct French medical sentences (the labels of the 400 held-out UltiMed
/// v2 clips of the benchmark). A downloaded rule set that changes clearly
/// more of them than the bundled rules is a bad publication: refused.
const CANARY: &str = include_str!("../../../medical-data/canary/correct_sentences.txt");
/// Sentences a downloaded set may change beyond what the bundled rules change.
const CANARY_SLACK: usize = 8;
/// A downloaded phrase list or confusion file smaller than this share of the
/// bundled one is refused (a truncated publication).
const MIN_SIZE_SHARE: f64 = 0.5;

/// How many canary sentences `rules` rewrite.
fn canary_changes(rules: &Arc<Bundled>) -> usize {
    let rules = DrugRules::new(rules.clone(), &[]);
    CANARY
        .lines()
        .filter(|line| !line.trim().is_empty() && rules.apply(line) != *line)
        .count()
}

/// Refuses rules that rewrite clearly more correct sentences than the bundled ones.
fn check_canary(rules: &Arc<Bundled>) -> Result<(), String> {
    static BUNDLED_CHANGES: OnceLock<usize> = OnceLock::new();
    let baseline = *BUNDLED_CHANGES
        .get_or_init(|| canary_changes(&Arc::new(Bundled::from_jsonl(&BUNDLED_RULES))));
    match canary_changes(rules) {
        changed if changed > baseline + CANARY_SLACK => Err(format!(
            "the rules rewrite {changed} of the reference sentences (bundled rules: {baseline})"
        )),
        _ => Ok(()),
    }
}

/// Refuses a set where more than [`MAX_UNUSABLE_SHARE`] of the entries
/// cannot be used (or with none at all).
fn check_unusable(what: &str, unusable: usize, total: usize) -> Result<(), String> {
    match total == 0 || unusable as f64 > total as f64 * MAX_UNUSABLE_SHARE {
        true => Err(format!("{unusable} of {total} {what} unusable")),
        false => Ok(()),
    }
}

/// Refuses a list that lost more than half of the bundled one's entries.
fn check_size(what: &str, count: usize, bundled: usize) -> Result<(), String> {
    match (count as f64) < bundled as f64 * MIN_SIZE_SHARE {
        true => Err(format!("{what}: {count} entries, bundled {bundled}")),
        false => Ok(()),
    }
}

pub fn public_key() -> Option<&'static str> {
    PUBLIC_KEY.filter(|key| !key.trim().is_empty())
}

/// Whether this build can update its medical data (public key set at build
/// time). Without it nothing is downloaded, loaded or shown.
pub fn is_available() -> bool {
    public_key().is_some()
}

/// The data the medical post-processing and the engine use.
pub struct ActiveData {
    /// Downloaded version, `None` for the bundled data.
    pub downloaded: Option<String>,
    pub rules: Arc<Bundled>,
    pub phrase_list: Cow<'static, str>,
    pub confusion_groups: Cow<'static, str>,
    pub drug_names: Arc<DrugNames>,
}

/// The drug name lists of a downloaded set, each file falling back to the
/// bundled one when the set does not list it.
fn drug_names(dci: Option<String>, brands: Option<String>) -> Result<Arc<DrugNames>, String> {
    if dci.is_none() && brands.is_none() {
        return Ok(bundled_drug_names());
    }
    let names = DrugNames::parse(
        dci.as_deref().unwrap_or(BUNDLED_DCI),
        brands.as_deref().unwrap_or(BUNDLED_BRANDS),
    );
    let total = names.dci_count() + names.brand_count();
    check_unusable("drug names", names.unusable(), total)?;
    let bundled = bundled_drug_names();
    if dci.is_some() {
        check_size("DCI list", names.dci_count(), bundled.dci_count())?;
    }
    if brands.is_some() {
        check_size("Brand list", names.brand_count(), bundled.brand_count())?;
    }
    Ok(Arc::new(names))
}

static ACTIVE_MEDICAL: Mutex<Option<Arc<ActiveData>>> = Mutex::new(None);

impl Kind for ActiveData {
    const SPEC: &'static Spec = &MEDICAL_SPEC;

    fn bundled() -> Self {
        Self {
            downloaded: None,
            rules: Arc::new(Bundled::from_jsonl(&BUNDLED_RULES)),
            phrase_list: Cow::Borrowed(BUNDLED_PHRASE_LIST),
            confusion_groups: Cow::Borrowed(BUNDLED_CONFUSION_GROUPS),
            drug_names: bundled_drug_names(),
        }
    }

    fn from_files(version: &str, mut files: HashMap<String, String>) -> Result<Self, String> {
        let sources = RULE_FILES
            .iter()
            .map(|name| files.get(*name).map(String::as_str))
            .collect::<Option<Vec<&str>>>()
            .ok_or("Incomplete rule set")?;
        let rules = Bundled::from_jsonl(&sources);
        check_unusable("rules", rules.unusable(), rules.len())?;
        let rules = Arc::new(rules);
        check_canary(&rules)?;
        let phrase_list = match files.remove(PHRASE_FILE) {
            Some(text) => {
                check_size(
                    "Phrase list",
                    parse_boost_list(&text).phrases.len(),
                    parse_boost_list(BUNDLED_PHRASE_LIST).phrases.len(),
                )?;
                Cow::Owned(text)
            }
            None => Cow::Borrowed(BUNDLED_PHRASE_LIST),
        };
        let confusion_groups = match files.remove(CONFUSION_FILE) {
            Some(text) => {
                check_size(
                    "Confusion groups",
                    ConfusionGroups::parse(&text).len(),
                    ConfusionGroups::parse(BUNDLED_CONFUSION_GROUPS).len(),
                )?;
                Cow::Owned(text)
            }
            None => Cow::Borrowed(BUNDLED_CONFUSION_GROUPS),
        };
        let drug_names = drug_names(files.remove(DCI_FILE), files.remove(BRANDS_FILE))?;
        Ok(Self {
            downloaded: Some(version.to_string()),
            rules,
            phrase_list,
            confusion_groups,
            drug_names,
        })
    }

    fn bundled_files() -> HashMap<String, String> {
        RULE_FILES
            .iter()
            .zip(BUNDLED_RULES)
            .chain([
                (&PHRASE_FILE, BUNDLED_PHRASE_LIST),
                (&CONFUSION_FILE, BUNDLED_CONFUSION_GROUPS),
                (&DCI_FILE, BUNDLED_DCI),
                (&BRANDS_FILE, BUNDLED_BRANDS),
            ])
            .map(|(name, text)| (name.to_string(), text.to_string()))
            .collect()
    }

    fn downloaded(&self) -> Option<&str> {
        self.downloaded.as_deref()
    }

    fn slot() -> &'static Mutex<Option<Arc<Self>>> {
        &ACTIVE_MEDICAL
    }
}

/// Where downloaded sets live and what this app is, set once at startup.
struct Context {
    /// The app data folder, each kind in its [`Spec::name`] folder.
    data_dir: PathBuf,
    app_version: semver::Version,
}

impl Context {
    fn dir<K: Kind>(&self) -> PathBuf {
        self.data_dir.join(K::SPEC.name)
    }
}

static CONTEXT: OnceLock<Context> = OnceLock::new();

/// Records the app data folder. Call before anything reads [`active`]:
/// until then only the bundled sets are seen (and not kept). Calling it
/// again does nothing.
pub fn init(app: &AppHandle) {
    match app.path().app_data_dir() {
        Ok(data_dir) => {
            let _ = CONTEXT.set(Context {
                data_dir,
                app_version: app.package_info().version.clone(),
            });
        }
        Err(e) => warn!("No app data folder, using the bundled data: {e}"),
    }
}

fn set_active<K: Kind>(data: Arc<K>) {
    *K::slot().lock().unwrap_or_else(PoisonError::into_inner) = Some(data);
}

/// The data of kind `K` in use, loaded on first call (the downloaded set if
/// a valid one is installed, the bundled one otherwise). Before [`init`],
/// the bundled set, not kept, so the downloaded one is found later.
pub fn active<K: Kind>() -> Arc<K> {
    let mut active = K::slot().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(data) = active.as_ref() {
        return data.clone();
    }
    let Some(context) = CONTEXT.get() else {
        return Arc::new(K::bundled());
    };
    let data = Arc::new(match public_key() {
        Some(key) => load_or_bundled(&context.dir::<K>(), key, &context.app_version),
        None => K::bundled(),
    });
    *active = Some(data.clone());
    data
}

/// The medical data in use, see [`active`].
pub fn current() -> Arc<ActiveData> {
    active::<ActiveData>()
}

fn load_or_bundled<K: Kind>(dir: &Path, key: &str, app_version: &semver::Version) -> K {
    let name = K::SPEC.name;
    match load_downloaded(dir, key, app_version) {
        Ok(Some(data)) => {
            info!("Using downloaded {name} {}", K::version(&data));
            data
        }
        Ok(None) => K::bundled(),
        Err(e) => {
            warn!("Downloaded {name} unusable, using the bundled set: {e}");
            K::bundled()
        }
    }
}

fn bundled_version<K: Kind>() -> DataVersion {
    DataVersion::parse(K::SPEC.bundled_version).unwrap_or(DataVersion::MIN)
}

/// The active downloaded set in `dir`, `None` when there is none or when
/// the bundled set is as recent (after an app update).
fn load_downloaded<K: Kind>(
    dir: &Path,
    key: &str,
    app_version: &semver::Version,
) -> Result<Option<K>, String> {
    let Some(version) = disk::read_active(dir)? else {
        return Ok(None);
    };
    let parsed = DataVersion::parse(&version).ok_or("Invalid active version")?;
    if parsed <= bundled_version::<K>() {
        info!(
            "Bundled {} is as recent as the downloaded {version}",
            K::SPEC.name
        );
        return Ok(None);
    }
    load_set(dir, &version, key, app_version).map(Some)
}

fn load_set<K: Kind>(
    dir: &Path,
    version: &str,
    key: &str,
    app_version: &semver::Version,
) -> Result<K, String> {
    let files = disk::read_verified(K::SPEC, &dir.join(version), version, key, app_version)?;
    K::from_files(version, files)
}

fn context() -> Result<(&'static Context, &'static str), String> {
    let key = public_key().ok_or("Data updates are not available in this build")?;
    let context = CONTEXT.get().ok_or("No app data folder")?;
    Ok((context, key))
}

/// This app's version, which a manifest's `min_app_version` must not exceed.
pub fn app_version() -> Option<&'static semver::Version> {
    CONTEXT.get().map(|c| &c.app_version)
}

/// A fresh empty folder to download a set into, next to the installed ones
/// (same file system, so [`install`] can rename it).
pub fn new_staging<K: Kind>() -> Result<PathBuf, String> {
    let (context, _) = context()?;
    disk::new_staging(&context.dir::<K>())
}

/// The signed manifest of a set, found online or picked by the user,
/// verified against the compiled public key and checked for this app
/// (allowlist, hashes, sizes, model, `min_app_version`), with whether it is
/// newer than the `active` version.
pub fn checked_manifest(
    spec: &Spec,
    key: &str,
    manifest: &[u8],
    signature: &str,
    app_version: &semver::Version,
    active: &str,
) -> Result<(manifest::Manifest, bool), SetError> {
    let (parsed, version) = manifest::parse_signed(spec, key, manifest, signature, app_version)?;
    let newer = DataVersion::parse(active).is_none_or(|active| version > active);
    Ok((parsed, newer))
}

/// What installing the downloaded files in `staging` would change, file by
/// file, compared with the data in use. Verifies them first, against the
/// signed manifest saved into `staging` (so [`install`] still works on it).
pub fn preview<K: Kind>(
    staging: &Path,
    version: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<Vec<diff::FileDiff>, String> {
    let (context, key) = context()?;
    let spec = K::SPEC;
    disk::write_manifest(spec, staging, manifest, signature)?;
    let new = disk::read_verified(spec, staging, version, key, &context.app_version)?;
    let old = match active::<K>().downloaded() {
        Some(active) => disk::read_verified(
            spec,
            &context.dir::<K>().join(active),
            active,
            key,
            &context.app_version,
        )?,
        None => K::bundled_files(),
    };
    Ok(diff::diff_files(spec.allowed, &old, &new))
}

/// Installs the verified files in `staging`, with the signed manifest they
/// were checked against, as `version` and makes them the active data: the
/// one way a set is installed, downloaded or picked by hand. The previous
/// set stays active, and on disk, unless the new one loads fine; older sets
/// are deleted after the switch. `staging` is deleted on failure.
pub fn install<K: Kind>(
    staging: &Path,
    version: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<Arc<K>, String> {
    let (context, key) = context()?;
    let data = Arc::new(install_in::<K>(
        &context.dir::<K>(),
        key,
        &context.app_version,
        staging,
        version,
        manifest,
        signature,
    )?);
    set_active(data.clone());
    Ok(data)
}

fn install_in<K: Kind>(
    dir: &Path,
    key: &str,
    app_version: &semver::Version,
    staging: &Path,
    version: &str,
    manifest: &[u8],
    signature: &str,
) -> Result<K, String> {
    let committed = disk::write_manifest(K::SPEC, staging, manifest, signature)
        .and_then(|()| disk::commit_staging(dir, staging, version));
    if let Err(e) = committed {
        let _ = std::fs::remove_dir_all(staging);
        return Err(e);
    }
    let data = match load_set(dir, version, key, app_version) {
        Ok(data) => data,
        Err(e) => {
            disk::remove_set(dir, version);
            return Err(e);
        }
    };
    disk::write_active(dir, version)?;
    disk::remove_others(dir, version);
    Ok(data)
}

/// Installs a set from files the user downloaded by hand (the manifest, its
/// signature and the data files, found by content whatever their names, any
/// other file is ignored), with the same checks as an online update.
pub fn install_picked<K: Kind>(paths: &[PathBuf]) -> Result<Arc<K>, SetError> {
    let (context, key) = context()?;
    let active = active::<K>().version().to_string();
    let data = Arc::new(install_picked_in::<K>(
        &context.dir::<K>(),
        key,
        &context.app_version,
        &active,
        paths,
    )?);
    set_active(data.clone());
    Ok(data)
}

fn install_picked_in<K: Kind>(
    dir: &Path,
    key: &str,
    app_version: &semver::Version,
    active: &str,
    paths: &[PathBuf],
) -> Result<K, SetError> {
    let picked::SignedManifest {
        manifest,
        signature,
        parsed,
        newer,
    } = picked::signed_manifest(K::SPEC, key, app_version, active, paths)?;
    if !newer {
        return Err(SetError::NotNewer {
            version: parsed.version,
            active: active.to_string(),
        });
    }
    let staging = disk::new_staging(dir)?;
    if let Err(e) = disk::stage_picked(&staging, &parsed, paths) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(install_in::<K>(
        dir,
        key,
        app_version,
        &staging,
        &parsed.version,
        &manifest,
        &signature,
    )?)
}

/// Deletes every downloaded set of kind `K` and goes back to the bundled one.
pub fn reset<K: Kind>() -> Result<Arc<K>, String> {
    let (context, _) = context()?;
    let data = Arc::new(reset_in::<K>(&context.dir::<K>())?);
    set_active(data.clone());
    Ok(data)
}

fn reset_in<K: Kind>(dir: &Path) -> Result<K, String> {
    disk::remove_all(dir)?;
    Ok(K::bundled())
}
