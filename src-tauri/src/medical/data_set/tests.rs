//! Tests of the downloaded medical data sets. Written with Claude Code.

use super::manifest::{parse_signed, sha256_hex, verify_signature, Manifest, ManifestFile};
use super::*;
use crate::medical::RuleEdit;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::fs;

const SPEC: &Spec = &MEDICAL_SPEC;

/// A throwaway minisign key pair made with `ring` (test only). Signs in
/// minisign's legacy mode (plain Ed25519 of the message); the prehashed
/// mode is checked with the fixture of the `minisign-verify` crate below.
struct TestKey {
    pair: Ed25519KeyPair,
    key_id: [u8; 8],
}

impl TestKey {
    fn new(key_id: u8) -> Self {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Self {
            pair: Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap(),
            key_id: [key_id; 8],
        }
    }

    /// The base64 line of a minisign `.pub` file.
    fn public(&self) -> String {
        let mut bytes = b"Ed".to_vec();
        bytes.extend(self.key_id);
        bytes.extend(self.pair.public_key().as_ref());
        B64.encode(bytes)
    }

    /// A `.minisig` file for `message`.
    fn sign(&self, message: &[u8]) -> String {
        let signature = self.pair.sign(message);
        let mut line = b"Ed".to_vec();
        line.extend(self.key_id);
        line.extend(signature.as_ref());
        let trusted = "timestamp:0\tfile:manifest.json";
        let mut global = signature.as_ref().to_vec();
        global.extend(trusted.as_bytes());
        format!(
            "untrusted comment: test\n{}\ntrusted comment: {trusted}\n{}\n",
            B64.encode(line),
            B64.encode(self.pair.sign(&global).as_ref())
        )
    }
}

fn app_version() -> semver::Version {
    semver::Version::new(0, 1, 4)
}

/// One usable rule per UltiMed file, an empty Plumed file.
fn rule_files() -> Vec<(String, String)> {
    let rule = BUNDLED_RULES[4].lines().next().unwrap().to_string();
    RULE_FILES
        .iter()
        .map(|name| match *name {
            "plumed_fix_rules.jsonl" => (name.to_string(), String::new()),
            _ => (name.to_string(), rule.clone()),
        })
        .collect()
}

fn manifest_for(version: &str, files: &[(String, String)]) -> Manifest {
    Manifest {
        version: version.to_string(),
        model: MODEL_ID.to_string(),
        min_app_version: "0.1.4".to_string(),
        notes: "Nouvelles règles".to_string(),
        files: files
            .iter()
            .map(|(name, content)| ManifestFile {
                name: name.clone(),
                sha256: sha256_hex(content.as_bytes()),
                size: content.len() as u64,
                gzip: None,
            })
            .collect(),
    }
}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plumed-medical-data-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a signed set as the active one in `dir`, like an install does.
fn write_active_set(dir: &Path, key: &TestKey, manifest: &Manifest, files: &[(String, String)]) {
    let set_dir = dir.join(&manifest.version);
    fs::create_dir_all(&set_dir).unwrap();
    let bytes = serde_json::to_vec(manifest).unwrap();
    disk::write_manifest(SPEC, &set_dir, &bytes, &key.sign(&bytes)).unwrap();
    for (name, content) in files {
        fs::write(set_dir.join(name), content).unwrap();
    }
    disk::write_active(dir, &manifest.version).unwrap();
}

#[test]
fn versions_are_validated_and_compared_numerically() {
    let v = |s| DataVersion::parse(s);
    assert!(v("2026.11.21").is_some());
    assert!(v("2026.11.21.3").is_some());
    for bad in [
        "2026.11.2",
        "2026.13.01",
        "2026.11.00",
        "26.11.21",
        "2026.11.21.",
        "2026.11.21.x",
        "../x",
        "2026-11-21",
        "2026.11.21.1.1",
    ] {
        assert_eq!(v(bad), None, "{bad}");
    }
    assert!(v("2026.11.22") > v("2026.11.21.9"));
    assert!(v("2026.11.21.10") > v("2026.11.21.9"));
    assert!(v("2026.11.21.1") > v("2026.11.21"));
    assert!(v(BUNDLED_VERSION).is_some());
}

#[test]
fn a_complete_manifest_passes() {
    let manifest = manifest_for("2026.12.01", &rule_files());
    assert_eq!(
        manifest.check(SPEC, &app_version()).ok(),
        DataVersion::parse("2026.12.01")
    );
}

#[test]
fn unknown_files_and_incomplete_rule_sets_are_refused() {
    let mut files = rule_files();
    files.push(("evil.sh".to_string(), String::new()));
    assert!(manifest_for("2026.12.01", &files)
        .check(SPEC, &app_version())
        .is_err());

    let mut traversal = rule_files();
    traversal.push(("../french_medical.txt".to_string(), String::new()));
    assert!(manifest_for("2026.12.01", &traversal)
        .check(SPEC, &app_version())
        .is_err());

    let incomplete: Vec<_> = rule_files().into_iter().skip(1).collect();
    assert!(manifest_for("2026.12.01", &incomplete)
        .check(SPEC, &app_version())
        .is_err());

    let mut optional = rule_files();
    optional.push((PHRASE_FILE.to_string(), "aspirine\n".to_string()));
    optional.push((CONFUSION_FILE.to_string(), String::new()));
    assert!(manifest_for("2026.12.01", &optional)
        .check(SPEC, &app_version())
        .is_ok());

    let mut twice = rule_files();
    twice.push(rule_files().remove(0));
    assert!(manifest_for("2026.12.01", &twice)
        .check(SPEC, &app_version())
        .is_err());
}

#[test]
fn other_models_newer_apps_and_bad_hashes_are_refused() {
    let base = manifest_for("2026.12.01", &rule_files());
    let other_model = Manifest {
        model: "ultimed-v3".to_string(),
        ..base.clone()
    };
    assert!(other_model.check(SPEC, &app_version()).is_err());
    let newer_app = Manifest {
        min_app_version: "0.2.0".to_string(),
        ..base.clone()
    };
    assert!(newer_app.check(SPEC, &app_version()).is_err());
    assert!(newer_app
        .check(SPEC, &semver::Version::new(0, 2, 0))
        .is_ok());
    let mut bad_hash = base.clone();
    bad_hash.files[0].sha256 = "ABC".to_string();
    assert!(bad_hash.check(SPEC, &app_version()).is_err());
    let mut huge = base.clone();
    huge.files[0].size = manifest::MAX_FILE_SIZE + 1;
    assert!(huge.check(SPEC, &app_version()).is_err());
    // The gzip stream is held to the same rules as the file itself.
    let mut gzipped = gzipped_manifest(&base, &gzip_files(&rule_files()));
    assert!(gzipped.check(SPEC, &app_version()).is_ok());
    gzipped.files[0].gzip.as_mut().unwrap().sha256 = "ABC".to_string();
    assert!(gzipped.check(SPEC, &app_version()).is_err());
    let mut huge_stream = gzipped_manifest(&base, &gzip_files(&rule_files()));
    huge_stream.files[0].gzip.as_mut().unwrap().size = manifest::MAX_FILE_SIZE + 1;
    assert!(huge_stream.check(SPEC, &app_version()).is_err());
}

/// The gzip stream of each file, under its release asset name
/// (`dci.txt.gz`), as `scripts/publish-medical-data.sh` publishes it.
fn gzip_files(files: &[(String, String)]) -> Vec<(String, Vec<u8>)> {
    files
        .iter()
        .map(|(name, content)| (manifest::gzip_asset_name(name), gzip(content.as_bytes())))
        .collect()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

/// `manifest` with the `gzip` field of every file set from `streams`
/// (from [`gzip_files`], same order as the manifest files).
fn gzipped_manifest(manifest: &Manifest, streams: &[(String, Vec<u8>)]) -> Manifest {
    let mut manifest = manifest.clone();
    for (file, (_, stream)) in manifest.files.iter_mut().zip(streams) {
        file.gzip = Some(manifest::Compressed {
            sha256: sha256_hex(stream),
            size: stream.len() as u64,
        });
    }
    manifest
}

#[test]
fn signatures_are_checked() {
    let key = TestKey::new(1);
    let manifest = serde_json::to_vec(&manifest_for("2026.12.01", &rule_files())).unwrap();
    let signature = key.sign(&manifest);
    assert!(parse_signed(SPEC, &key.public(), &manifest, &signature, &app_version()).is_ok());
    // A whole `.pub` file works too.
    let pub_file = format!("untrusted comment: minisign public key\n{}\n", key.public());
    assert!(verify_signature(&pub_file, &manifest, &signature).is_ok());

    let mut tampered = manifest.clone();
    tampered[10] ^= 1;
    assert!(verify_signature(&key.public(), &tampered, &signature).is_err());
    let other = TestKey::new(1);
    assert!(verify_signature(&other.public(), &manifest, &signature).is_err());
    assert!(verify_signature(&key.public(), &manifest, "garbage").is_err());
}

#[test]
fn prehashed_signatures_from_minisign_are_accepted() {
    // Fixture of the minisign-verify crate: what `minisign -S` writes.
    let signature = "untrusted comment: signature from minisign secret key
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=
trusted comment: timestamp:1556193335\tfile:test
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";
    let key = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    assert!(verify_signature(key, b"test", signature).is_ok());
    assert!(verify_signature(key, b"Test", signature).is_err());
}

#[test]
fn a_valid_downloaded_set_is_used() {
    let dir = temp_dir();
    let key = TestKey::new(2);
    let mut files = rule_files();
    files.push((
        CONFUSION_FILE.to_string(),
        BUNDLED_CONFUSION_GROUPS.to_string(),
    ));
    write_active_set(&dir, &key, &manifest_for("2099.01.01", &files), &files);
    let data = load_or_bundled::<ActiveData>(&dir, &key.public(), &app_version());
    assert_eq!(data.downloaded.as_deref(), Some("2099.01.01"));
    assert_eq!(data.rules.len(), 6);
    assert_eq!(data.phrase_list, BUNDLED_PHRASE_LIST);
    fs::remove_dir_all(dir).unwrap();
}

/// What a test breaks in an installed set folder.
type Corruption = (&'static str, fn(&Path));

/// Every way a downloaded set can be bad falls back to the bundled data.
#[test]
fn a_bad_downloaded_set_falls_back_to_the_bundled_data() {
    let key = TestKey::new(3);
    let files = rule_files();
    let manifest = manifest_for("2099.01.01", &files);
    let corruptions: [Corruption; 5] = [
        ("file changed", |set| {
            fs::write(set.join("drug_fix_rules.jsonl"), "{}").unwrap()
        }),
        ("file missing", |set| {
            fs::remove_file(set.join("manual_fix_rules.jsonl")).unwrap()
        }),
        ("manifest changed", |set| {
            let text = fs::read_to_string(set.join("manifest.json")).unwrap();
            fs::write(set.join("manifest.json"), text.replace("2099", "2098")).unwrap()
        }),
        ("signature missing", |set| {
            fs::remove_file(set.join("manifest.json.minisig")).unwrap()
        }),
        ("active.json broken", |set| {
            fs::write(set.parent().unwrap().join("active.json"), "{").unwrap()
        }),
    ];
    for (what, corrupt) in corruptions {
        let dir = temp_dir();
        write_active_set(&dir, &key, &manifest, &files);
        corrupt(&dir.join("2099.01.01"));
        let data = load_or_bundled::<ActiveData>(&dir, &key.public(), &app_version());
        assert_eq!(data.downloaded, None, "{what}");
        assert!(data.rules.len() > 20_000, "{what}");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn unparsable_rules_or_another_key_fall_back_too() {
    let key = TestKey::new(4);
    let mut files = rule_files();
    files[0].1 = "not json\nnot json either".to_string();
    let dir = temp_dir();
    write_active_set(&dir, &key, &manifest_for("2099.01.01", &files), &files);
    assert!(load_downloaded::<ActiveData>(&dir, &key.public(), &app_version()).is_err());
    fs::remove_dir_all(dir).unwrap();

    let files = rule_files();
    let dir = temp_dir();
    write_active_set(&dir, &key, &manifest_for("2099.01.01", &files), &files);
    assert!(
        load_downloaded::<ActiveData>(&dir, &TestKey::new(4).public(), &app_version()).is_err()
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bundled_data_wins_when_as_recent_or_nothing_is_installed() {
    let key = TestKey::new(5);
    let dir = temp_dir();
    assert!(matches!(
        load_downloaded::<ActiveData>(&dir, &key.public(), &app_version()),
        Ok(None)
    ));
    let files = rule_files();
    write_active_set(&dir, &key, &manifest_for(BUNDLED_VERSION, &files), &files);
    assert!(matches!(
        load_downloaded::<ActiveData>(&dir, &key.public(), &app_version()),
        Ok(None)
    ));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn older_sets_are_removed_but_the_kept_one() {
    let dir = temp_dir();
    for version in ["2099.01.01", "2099.02.01"] {
        fs::create_dir_all(dir.join(version)).unwrap();
    }
    let staging = disk::new_staging(&dir).unwrap();
    disk::commit_staging(&dir, &staging, "2099.03.01").unwrap();
    disk::write_active(&dir, "2099.03.01").unwrap();
    disk::remove_others(&dir, "2099.03.01");
    let mut left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["2099.03.01", "active.json"]);
    disk::remove_all(&dir).unwrap();
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(dir).unwrap();
}

/// The release assets as a browser downloads them, in a folder of their
/// own next to an unrelated file. Returns the paths the user would pick.
fn write_downloads(
    downloads: &Path,
    key: &TestKey,
    manifest: &Manifest,
    files: &[(String, String)],
) -> Vec<PathBuf> {
    write_downloads_of(SPEC, downloads, key, manifest, files)
}

/// [`write_downloads`] for the set described by `spec` (its manifest names).
fn write_downloads_of(
    spec: &Spec,
    downloads: &Path,
    key: &TestKey,
    manifest: &Manifest,
    files: &[(String, String)],
) -> Vec<PathBuf> {
    let bytes = serde_json::to_vec(manifest).unwrap();
    let mut written = vec![
        (spec.manifest_file.to_string(), bytes.clone()),
        (
            spec.signature_file.to_string(),
            key.sign(&bytes).into_bytes(),
        ),
        ("holiday.jpg".to_string(), b"not a data file".to_vec()),
    ];
    written.extend(
        files
            .iter()
            .map(|(name, content)| (name.clone(), content.clone().into_bytes())),
    );
    written
        .into_iter()
        .map(|(name, content)| {
            let path = downloads.join(name);
            fs::write(&path, content).unwrap();
            path
        })
        .collect()
}

fn install_picked_test(dir: &Path, key: &TestKey, paths: &[PathBuf]) -> Result<String, SetError> {
    install_picked_in::<ActiveData>(dir, &key.public(), &app_version(), BUNDLED_VERSION, paths)
        .map(|data| data.version().to_string())
}

#[test]
fn a_manually_downloaded_set_is_installed() {
    let (dir, downloads) = (temp_dir(), temp_dir());
    let key = TestKey::new(6);
    let files = rule_files();
    let paths = write_downloads(
        &downloads,
        &key,
        &manifest_for("2099.01.01", &files),
        &files,
    );
    assert_eq!(
        install_picked_test(&dir, &key, &paths).as_deref(),
        Ok("2099.01.01")
    );
    // Installed like an online update: active, and loaded again at start.
    assert_eq!(
        disk::read_active(&dir).unwrap().as_deref(),
        Some("2099.01.01")
    );
    let data = load_or_bundled::<ActiveData>(&dir, &key.public(), &app_version());
    assert_eq!(data.downloaded.as_deref(), Some("2099.01.01"));
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(downloads).unwrap();
}

/// What a test does to the downloaded files before picking them.
type Tampering = (
    &'static str,
    fn(&Path, &mut Vec<PathBuf>),
    fn(&SetError) -> bool,
);

#[test]
fn tampered_or_incomplete_downloads_are_refused() {
    let key = TestKey::new(7);
    let files = rule_files();
    let tamperings: [Tampering; 5] = [
        (
            // The one file whose content no other file shares: picked files
            // are matched by hash, so a twin would stand in for it.
            "data file changed",
            |d, _| fs::write(d.join("plumed_fix_rules.jsonl"), "{}").unwrap(),
            |e| matches!(e, SetError::FileMismatch { name } if name == "plumed_fix_rules.jsonl"),
        ),
        (
            "manifest changed",
            |d, _| {
                let text = fs::read_to_string(d.join(SPEC.manifest_file)).unwrap();
                fs::write(d.join(SPEC.manifest_file), text.replace("2099", "2098")).unwrap()
            },
            |e| matches!(e, SetError::BadSignature { .. }),
        ),
        (
            "signed by another key",
            |d, _| {
                let bytes = fs::read(d.join(SPEC.manifest_file)).unwrap();
                fs::write(d.join(SPEC.signature_file), TestKey::new(7).sign(&bytes)).unwrap()
            },
            |e| matches!(e, SetError::BadSignature { .. }),
        ),
        (
            "data file not picked",
            |_, paths| paths.retain(|p| !p.ends_with("plumed_fix_rules.jsonl")),
            |e| matches!(e, SetError::MissingFile { name } if name == "plumed_fix_rules.jsonl"),
        ),
        (
            "signature not picked",
            |_, paths| paths.retain(|p| !p.ends_with(SPEC.signature_file)),
            |e| matches!(e, SetError::MissingFile { name } if name == SPEC.signature_file),
        ),
    ];
    for (what, tamper, expected) in tamperings {
        let (dir, downloads) = (temp_dir(), temp_dir());
        let mut paths = write_downloads(
            &downloads,
            &key,
            &manifest_for("2099.01.01", &files),
            &files,
        );
        tamper(&downloads, &mut paths);
        let result = install_picked_test(&dir, &key, &paths);
        assert!(result.as_ref().is_err_and(expected), "{what}: {result:?}");
        // Nothing installed, no staging folder left behind.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0, "{what}");
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(downloads).unwrap();
    }
}

/// Browsers rename a download that already exists ("manifest (1).json"):
/// picked files are found by content, so renamed ones still install, and a
/// stale manifest under the published name does not hide the right one.
#[test]
fn browser_renamed_downloads_are_installed() {
    let (dir, downloads) = (temp_dir(), temp_dir());
    let key = TestKey::new(9);
    let files = rule_files();
    let mut paths = write_downloads(
        &downloads,
        &key,
        &manifest_for("2099.01.01", &files),
        &files,
    );
    for path in &mut paths {
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        let renamed = path.with_file_name(name.replacen('.', " (1).", 1));
        fs::rename(&path, &renamed).unwrap();
        *path = renamed;
    }
    // An older download left under the published name, signed by another key.
    let stale = serde_json::to_vec(&manifest_for("2098.01.01", &files)).unwrap();
    fs::write(downloads.join(SPEC.manifest_file), &stale).unwrap();
    fs::write(
        downloads.join(SPEC.signature_file),
        TestKey::new(10).sign(&stale),
    )
    .unwrap();
    paths.push(downloads.join(SPEC.manifest_file));
    paths.push(downloads.join(SPEC.signature_file));
    assert_eq!(
        install_picked_test(&dir, &key, &paths).as_deref(),
        Ok("2099.01.01")
    );
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(downloads).unwrap();
}

/// Release assets are gzip streams since 1.12.0: picked `.gz` files (even
/// renamed by the browser) install the decompressed files, checked against
/// both signed hashes.
#[test]
fn picked_gzip_streams_are_installed() {
    let (dir, downloads) = (temp_dir(), temp_dir());
    let key = TestKey::new(11);
    let files = rule_files();
    let streams = gzip_files(&files);
    let manifest = gzipped_manifest(&manifest_for("2099.01.01", &files), &streams);
    let mut paths = write_downloads(&downloads, &key, &manifest, &[]);
    for (name, stream) in &streams {
        let path = downloads.join(name.replacen('.', " (1).", 1));
        fs::write(&path, stream).unwrap();
        paths.push(path);
    }
    assert_eq!(
        install_picked_test(&dir, &key, &paths).as_deref(),
        Ok("2099.01.01")
    );
    for (name, content) in &files {
        let installed = fs::read_to_string(dir.join("2099.01.01").join(name)).unwrap();
        assert_eq!(&installed, content, "{name}");
    }
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(downloads).unwrap();
}

/// A signed manifest whose stream inflates past the signed file size (a
/// gzip bomb) installs nothing: decompression stops at the signed size.
#[test]
fn a_gzip_bomb_is_refused() {
    let (dir, downloads) = (temp_dir(), temp_dir());
    let key = TestKey::new(12);
    let files = rule_files();
    let mut streams = gzip_files(&files);
    let bomb_index = files
        .iter()
        .position(|(name, _)| name == "plumed_fix_rules.jsonl")
        .unwrap();
    // 64 MiB of zeros, about 64 KiB compressed.
    streams[bomb_index].1 = gzip(&vec![0u8; 64 * 1024 * 1024]);
    let manifest = gzipped_manifest(&manifest_for("2099.01.01", &files), &streams);
    let mut paths = write_downloads(&downloads, &key, &manifest, &[]);
    for (name, stream) in &streams {
        let path = downloads.join(name);
        fs::write(&path, stream).unwrap();
        paths.push(path);
    }
    let result = install_picked_test(&dir, &key, &paths);
    assert!(
        matches!(&result, Err(SetError::FileMismatch { name }) if name == "plumed_fix_rules.jsonl"),
        "{result:?}"
    );
    // Nothing installed, no staging folder left behind.
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(downloads).unwrap();
}

#[test]
fn manual_installs_check_the_version_and_the_model() {
    let key = TestKey::new(8);
    let files = rule_files();
    let cases = [
        (
            manifest_for(BUNDLED_VERSION, &files),
            SetError::NotNewer {
                version: BUNDLED_VERSION.to_string(),
                active: BUNDLED_VERSION.to_string(),
            },
        ),
        (
            Manifest {
                model: "ultimed-v3".to_string(),
                ..manifest_for("2099.01.01", &files)
            },
            SetError::WrongModel {
                model: "ultimed-v3".to_string(),
                expected: MODEL_ID.to_string(),
            },
        ),
        (
            Manifest {
                min_app_version: "9.0.0".to_string(),
                ..manifest_for("2099.01.01", &files)
            },
            SetError::AppTooOld {
                min_app_version: "9.0.0".to_string(),
            },
        ),
    ];
    for (manifest, expected) in cases {
        let (dir, downloads) = (temp_dir(), temp_dir());
        let paths = write_downloads(&downloads, &key, &manifest, &files);
        assert_eq!(install_picked_test(&dir, &key, &paths), Err(expected));
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(downloads).unwrap();
    }
}

#[test]
fn edits_of_rules_that_no_longer_exist_are_counted() {
    let rules = Bundled::from_jsonl(&[BUNDLED_RULES[4]]);
    let line: serde_json::Value =
        serde_json::from_str(BUNDLED_RULES[4].lines().next().unwrap()).unwrap();
    let edit = |original: Option<&str>| RuleEdit {
        original: original.map(str::to_string),
        core: "abc".to_string(),
        replacement: "ABC".to_string(),
        enabled: true,
    };
    let edits = [
        edit(line["pattern"].as_str()),
        edit(Some("a pattern from an older rule set")),
        edit(None),
    ];
    let orphaned = rules.orphaned(&edits);
    assert_eq!(orphaned, [&edits[1]]);
}

/// A bundled rule whose core is replaced by the common word `core`, so it
/// rewrites that word everywhere (same prefix and suffix as real rules).
fn broad_rule(core: &str) -> String {
    let line = BUNDLED_RULES[4].lines().next().unwrap();
    let rule: serde_json::Value = serde_json::from_str(line).unwrap();
    let pattern = rule["pattern"].as_str().unwrap();
    let marker = "qu['’]))";
    let prefix_end = pattern.find(marker).unwrap() + marker.len();
    let suffix_start = pattern.rfind("(?![").unwrap();
    let pattern = format!(
        "{}{core}{}",
        &pattern[..prefix_end],
        &pattern[suffix_start..]
    );
    serde_json::json!({"pattern": pattern, "replacement": "XXX", "variant": core}).to_string()
}

fn files_map(files: Vec<(String, String)>) -> HashMap<String, String> {
    files.into_iter().collect()
}

#[test]
fn a_signed_set_that_mangles_correct_sentences_is_refused() {
    let ok = files_map(rule_files());
    assert!(ActiveData::from_files("2099.01.01", ok).is_ok());
    let mut bad = files_map(rule_files());
    bad.insert("plumed_fix_rules.jsonl".to_string(), broad_rule("de"));
    let err = ActiveData::from_files("2099.01.01", bad).err().unwrap();
    assert!(err.contains("reference sentences"), "{err}");
}

#[test]
fn truncated_phrase_lists_and_confusion_files_are_refused() {
    let mut files = files_map(rule_files());
    files.insert(
        PHRASE_FILE.to_string(),
        "amlodipine\nvenlafaxine\n".to_string(),
    );
    let err = ActiveData::from_files("2099.01.01", files).err().unwrap();
    assert!(err.contains("Phrase list"), "{err}");
    let mut files = files_map(rule_files());
    let few: String = BUNDLED_CONFUSION_GROUPS
        .lines()
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    files.insert(CONFUSION_FILE.to_string(), few);
    let err = ActiveData::from_files("2099.01.01", files).err().unwrap();
    assert!(err.contains("Confusion groups"), "{err}");
}

/// The drug name lists are optional: a set without them keeps the bundled
/// lists, a set with them uses them, and the review diff sees both files.
#[test]
fn drug_name_lists_are_optional_and_used_when_present() {
    let without = ActiveData::from_files("2099.01.01", files_map(rule_files())).unwrap();
    assert!(Arc::ptr_eq(&without.drug_names, &bundled_drug_names()));

    let mut files = files_map(rule_files());
    files.insert(DCI_FILE.to_string(), format!("{BUNDLED_DCI}ZZZEXEMPLINE\n"));
    let with = ActiveData::from_files("2099.01.01", files).unwrap();
    assert_eq!(
        with.drug_names.apply("du zzzexempline", true, true),
        "du ZZZEXEMPLINE"
    );
    assert_eq!(
        with.drug_names.brand_count(),
        bundled_drug_names().brand_count()
    );

    let bundled = ActiveData::bundled_files();
    assert_eq!(bundled[DCI_FILE], BUNDLED_DCI);
    assert_eq!(bundled[BRANDS_FILE], BUNDLED_BRANDS);
}

#[test]
fn truncated_or_broken_drug_name_lists_are_refused() {
    let half = |text: &str| -> String {
        let lines: Vec<&str> = text.lines().collect();
        lines[..lines.len() / 3].join("\n")
    };
    let mut files = files_map(rule_files());
    files.insert(DCI_FILE.to_string(), half(BUNDLED_DCI));
    let err = ActiveData::from_files("2099.01.01", files).err().unwrap();
    assert!(err.contains("DCI list"), "{err}");

    let mut files = files_map(rule_files());
    files.insert(BRANDS_FILE.to_string(), half(BUNDLED_BRANDS));
    let err = ActiveData::from_files("2099.01.01", files).err().unwrap();
    assert!(err.contains("Brand list"), "{err}");

    // Brands without their substances cannot match.
    let broken: String = BUNDLED_BRANDS
        .lines()
        .map(|line| line.split('\t').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut files = files_map(rule_files());
    files.insert(BRANDS_FILE.to_string(), broken);
    let err = ActiveData::from_files("2099.01.01", files).err().unwrap();
    assert!(err.contains("drug names"), "{err}");
}

#[test]
fn the_bundled_rules_pass_their_own_canary() {
    let bundled = Arc::new(Bundled::from_jsonl(&BUNDLED_RULES));
    assert!(check_canary(&bundled).is_ok());
}

/// The online check: an older or equal set (than the bundled one or the
/// downloaded one in use) is ignored without an error, a newer one offered.
#[test]
fn the_online_check_offers_only_newer_sets() {
    let key = TestKey::new(9);
    let files = rule_files();
    let newer = |version: &str, active: &str| {
        let bytes = serde_json::to_vec(&manifest_for(version, &files)).unwrap();
        checked_manifest(
            SPEC,
            &key.public(),
            &bytes,
            &key.sign(&bytes),
            &app_version(),
            active,
        )
        .map(|(_, newer)| newer)
    };
    assert_eq!(newer("2020.01.01", BUNDLED_VERSION), Ok(false));
    assert_eq!(newer(BUNDLED_VERSION, BUNDLED_VERSION), Ok(false));
    assert_eq!(newer("2099.01.01", BUNDLED_VERSION), Ok(true));
    assert_eq!(newer("2099.01.01", "2099.01.01.1"), Ok(false));
    assert_eq!(newer("2099.01.01.2", "2099.01.01.1"), Ok(true));
}

/// The online check refuses a set for another model and a bad signature
/// (the signature one is retried once by `data_update`).
#[test]
fn the_online_check_refuses_other_models_and_bad_signatures() {
    let key = TestKey::new(10);
    let other_model = Manifest {
        model: "ultimed-v3".to_string(),
        ..manifest_for("2099.01.01", &rule_files())
    };
    let bytes = serde_json::to_vec(&other_model).unwrap();
    let check = |signature: &str| {
        checked_manifest(
            SPEC,
            &key.public(),
            &bytes,
            signature,
            &app_version(),
            BUNDLED_VERSION,
        )
        .map(|(_, newer)| newer)
    };
    assert_eq!(
        check(&key.sign(&bytes)),
        Err(SetError::WrongModel {
            model: "ultimed-v3".to_string(),
            expected: MODEL_ID.to_string(),
        })
    );
    let stranger = TestKey::new(13);
    assert!(matches!(
        check(&stranger.sign(&bytes)),
        Err(SetError::BadSignature { .. })
    ));
}

/// "Return to the bundled data" deletes every downloaded set, so the next
/// start uses the bundled one too.
#[test]
fn returning_to_the_bundled_data_deletes_every_set() {
    let dir = temp_dir();
    let key = TestKey::new(11);
    let files = rule_files();
    write_active_set(&dir, &key, &manifest_for("2098.01.01", &files), &files);
    write_active_set(&dir, &key, &manifest_for("2099.01.01", &files), &files);
    let data = reset_in::<ActiveData>(&dir).unwrap();
    assert_eq!(data.downloaded, None);
    assert_eq!(data.version(), BUNDLED_VERSION);
    assert_eq!(disk::read_active(&dir).unwrap(), None);
    assert!(!dir.join("2098.01.01").exists() && !dir.join("2099.01.01").exists());
    let loaded = load_or_bundled::<ActiveData>(&dir, &key.public(), &app_version());
    assert_eq!(loaded.downloaded, None);
    let _ = fs::remove_dir_all(dir);
}

/// The dictation rules go through the same code: a signed set installs, one
/// for another model or not newer is refused, medical files are not enough.
#[test]
fn dictation_sets_are_checked_like_medical_ones() {
    let key = TestKey::new(12);
    let spec = DictationData::SPEC;
    let files = vec![(
        dictation::DICTATION_FILE.to_string(),
        crate::medical::dictation_rules::BUNDLED_CSV.to_string(),
    )];
    let install = |manifest: &Manifest, files: &[(String, String)], picked_spec: &Spec| {
        let (dir, downloads) = (temp_dir(), temp_dir());
        let paths = write_downloads_of(picked_spec, &downloads, &key, manifest, files);
        let result = install_picked_in::<DictationData>(
            &dir,
            &key.public(),
            &app_version(),
            spec.bundled_version,
            &paths,
        )
        .map(|data| data.version().to_string());
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(downloads).unwrap();
        result
    };
    assert_eq!(
        install(&manifest_for("2099.01.01", &files), &files, spec).as_deref(),
        Ok("2099.01.01")
    );
    let other_model = Manifest {
        model: "ultimed-v3".to_string(),
        ..manifest_for("2099.01.01", &files)
    };
    assert!(matches!(
        install(&other_model, &files, spec),
        Err(SetError::WrongModel { .. })
    ));
    assert!(matches!(
        install(&manifest_for("2020.01.01", &files), &files, spec),
        Err(SetError::NotNewer { .. })
    ));
    // A medical set picked instead: its manifest has the other name
    let medical = rule_files();
    assert!(matches!(
        install(&manifest_for("2099.01.01", &medical), &medical, SPEC),
        Err(SetError::MissingFile { .. })
    ));
}

/// A signed update ships the same files as the bundled set, so each must fit
/// under the manifest's per-file cap. The 2026.12.10 dictionary rules (53.2 MB)
/// went past the old 50 MiB cap: an update carrying them would have been
/// refused as "too large".
#[test]
fn bundled_files_fit_a_manifest() {
    let bundled = BUNDLED_RULES
        .iter()
        .chain([BUNDLED_CONFUSION_GROUPS, BUNDLED_PHRASE_LIST, BUNDLED_DCI].iter());
    for (i, text) in bundled.enumerate() {
        assert!(
            text.len() as u64 <= manifest::MAX_FILE_SIZE,
            "bundled file #{i} is {} bytes, over MAX_FILE_SIZE",
            text.len()
        );
    }
}
