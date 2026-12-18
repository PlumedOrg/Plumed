//! Offline app update (Plumed fork, written with Claude Code), for networks
//! where the app reaches no update source but the browser does: the user
//! picks the installer and its `.sig` file, both downloaded from the release
//! page. No check is needed first.
//!
//! - Signature: the picked `.sig` (base64 of the minisign text, like in
//!   `latest.json`, or that text itself), else the one the last check found.
//!   It must be made with the `pubkey` of `tauri.conf.json`, like an online
//!   update. The user may skip it ("not recommended"); a picked `.sig` is
//!   still checked then.
//! - Installer: must be the kind this install updates with (`.exe` for NSIS,
//!   `.deb` for a deb install...), for this processor. The name signed in the
//!   trusted comment (`file:Plumed_x64-setup.exe`) is used when there is one,
//!   so renaming a file does not fool the check.
//! - No downgrade: an installer signed before the commit this app was built
//!   from (`PLUMED_SOURCE_TIMESTAMP`, set by `build.rs`) is refused.
//!   Reinstalling the same version works (it was signed after its commit).
//!   Without a signature there is no timestamp, so no such guard.
//! - The updater only builds an `Update` from a check, so the check is run
//!   against a one-shot `latest.json` served on `127.0.0.1` with the current
//!   version (hence `dangerousInsecureTransportProtocol` in `tauri.conf.json`;
//!   online checks only use https sources, see `check_channel`).

use super::{updater_builder, updater_pubkey, PENDING, TIMEOUT};
use axum::{routing::get, Json, Router};
use base64::Engine;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::Update;

/// Platform key of the one-shot `latest.json`.
const TARGET: &str = "offline";
/// Never fetched: the installer bytes are given to `Update::install`.
const UNUSED_URL: &str = "https://plumed.invalid/offline";

/// Why an installer the user picked ("Offline update") was not installed.
#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OfflineInstallError {
    /// No `.sig` picked, check not skipped, and no check found an update to
    /// take the signature from.
    MissingSignature,
    /// The signature does not match the installer or was not made with our key.
    BadSignature,
    /// Not the installer this computer updates with (`expected` like
    /// ".exe, x86_64").
    WrongInstaller {
        expected: String,
    },
    /// Signed before this version was built: installing it would downgrade.
    OlderBuild,
    /// This install cannot update itself (development build, pacman package).
    Unsupported,
    /// A meeting is being transcribed (`quiet::MEETING_RUNNING`).
    MeetingRunning,
    Io {
        detail: String,
    },
    Install {
        detail: String,
    },
}

fn io_error(e: std::io::Error) -> OfflineInstallError {
    OfflineInstallError::Io {
        detail: e.to_string(),
    }
}

fn install_error(e: impl ToString) -> OfflineInstallError {
    OfflineInstallError::Install {
        detail: e.to_string(),
    }
}

/// Checks then installs `installer` (see the module notes). The app must be
/// relaunched afterwards.
pub async fn install(
    app: &AppHandle,
    installer: PathBuf,
    signature: Option<PathBuf>,
    skip_signature: bool,
) -> Result<(), OfflineInstallError> {
    let picked = match &signature {
        Some(path) => Some(signature_b64(
            &std::fs::read_to_string(path).map_err(io_error)?,
        )),
        None => None,
    };
    let pending = PENDING
        .lock()
        .ok()
        .and_then(|p| p.as_ref().map(|u| u.signature.clone()));
    let signature = signature_to_check(picked, pending, skip_signature)?;
    let bytes = std::fs::read(&installer).map_err(io_error)?;
    let signed = match &signature {
        Some(signature) => signed_fields(&super::verify_installer(
            &bytes,
            signature,
            &updater_pubkey(app),
        )?),
        None => Signed::default(),
    };
    check_installer(
        tauri::utils::platform::bundle_type(),
        crate::commands::platform::is_pacman_managed(),
        std::env::consts::ARCH,
        signed.file.as_deref(),
        &file_name(&installer),
    )?;
    if older_than_build(signed.timestamp, source_timestamp()) {
        return Err(OfflineInstallError::OlderBuild);
    }
    let update = offline_update(app, signature.as_deref().unwrap_or_default()).await?;
    let installing = super::quiet::wait_until_quiet(app)
        .await
        .map_err(|_| OfflineInstallError::MeetingRunning)?;
    // Writes the installer and runs it: blocking, tens of megabytes.
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(install_error)?
        .map_err(install_error)?;
    installing.keep();
    Ok(())
}

/// The signature to check: the picked one, else the last check's, else none
/// if the user skips the check.
fn signature_to_check(
    picked: Option<String>,
    pending: Option<String>,
    skip: bool,
) -> Result<Option<String>, OfflineInstallError> {
    match (picked, pending, skip) {
        (Some(picked), _, _) => Ok(Some(picked)),
        (None, _, true) => Ok(None),
        (None, Some(pending), false) => Ok(Some(pending)),
        (None, None, false) => Err(OfflineInstallError::MissingSignature),
    }
}

/// A `.sig` file holds base64 of the minisign text; accept that text too.
fn signature_b64(contents: &str) -> String {
    let contents = contents.trim();
    if contents.starts_with("untrusted comment:") {
        base64::engine::general_purpose::STANDARD.encode(contents)
    } else {
        contents.to_owned()
    }
}

/// What the trusted comment of a `tauri signer` signature says
/// (`timestamp:1796472462\tfile:Plumed_x64-setup.exe`).
#[derive(Default, Debug, PartialEq, Eq)]
struct Signed {
    timestamp: Option<u64>,
    file: Option<String>,
}

fn signed_fields(trusted_comment: &str) -> Signed {
    let mut signed = Signed::default();
    for field in trusted_comment.split('\t') {
        if let Some(timestamp) = field.strip_prefix("timestamp:") {
            signed.timestamp = timestamp.trim().parse().ok();
        } else if let Some(file) = field.strip_prefix("file:") {
            signed.file = Some(file.trim().to_owned());
        }
    }
    signed
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The installer extension of each kind of install the updater handles.
fn expected_extension(bundle: BundleType) -> Option<&'static str> {
    match bundle {
        BundleType::Nsis => Some(".exe"),
        BundleType::Msi => Some(".msi"),
        BundleType::Deb => Some(".deb"),
        BundleType::Rpm => Some(".rpm"),
        BundleType::AppImage => Some(".appimage"),
        BundleType::App => Some(".app.tar.gz"),
        _ => None,
    }
}

/// Words in release file names meaning another processor than `arch`.
fn other_arch_words(arch: &str) -> &'static [&'static str] {
    match arch {
        "aarch64" => &["x86_64", "x64", "amd64"],
        _ => &["aarch64", "arm64"],
    }
}

/// Refuses an installer of another kind or processor. The signed name wins
/// over the picked one (macOS signed names carry no processor, so that check
/// looks at the picked name).
fn check_installer(
    bundle: Option<BundleType>,
    pacman: bool,
    arch: &str,
    signed_name: Option<&str>,
    picked_name: &str,
) -> Result<(), OfflineInstallError> {
    let extension = match bundle.and_then(expected_extension) {
        Some(extension) if !pacman => extension,
        _ => return Err(OfflineInstallError::Unsupported),
    };
    let wrong = || OfflineInstallError::WrongInstaller {
        expected: format!("{extension}, {arch}"),
    };
    let name = signed_name.unwrap_or(picked_name).to_lowercase();
    if !name.ends_with(extension) {
        return Err(wrong());
    }
    let picked = picked_name.to_lowercase();
    let names = [name.as_str(), picked.as_str()];
    let other_arch = other_arch_words(arch)
        .iter()
        .any(|word| names.iter().any(|n| n.contains(word)));
    if other_arch {
        return Err(wrong());
    }
    Ok(())
}

/// Unix time of the commit this app was built from.
fn source_timestamp() -> Option<u64> {
    option_env!("PLUMED_SOURCE_TIMESTAMP").and_then(|t| t.parse().ok())
}

fn older_than_build(signed_at: Option<u64>, built_from: Option<u64>) -> bool {
    matches!((signed_at, built_from), (Some(signed), Some(built)) if signed < built)
}

/// An `Update` for `signature` (empty when skipped), from a check against a
/// one-shot `latest.json` on `127.0.0.1` announcing the current version.
async fn offline_update<R: Runtime>(
    app: &AppHandle<R>,
    signature: &str,
) -> Result<Update, OfflineInstallError> {
    let manifest = serde_json::json!({
        "version": app.package_info().version.to_string(),
        "platforms": { TARGET: { "url": UNUSED_URL, "signature": signature } },
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(io_error)?;
    let endpoint = format!(
        "http://{}/latest.json",
        listener.local_addr().map_err(io_error)?
    );
    let router = Router::new().route("/latest.json", get(move || async move { Json(manifest) }));
    let server = tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
    let endpoint = Url::parse(&endpoint).map_err(install_error);
    let checked = match endpoint {
        Ok(endpoint) => updater_builder(app)
            .endpoints(vec![endpoint])
            .and_then(|b| {
                b.target(TARGET)
                    .version_comparator(|_, _| true)
                    .no_proxy()
                    .timeout(TIMEOUT)
                    .build()
            })
            .map_err(install_error),
        Err(e) => Err(e),
    };
    let update = match checked {
        Ok(updater) => updater.check().await.map_err(install_error),
        Err(e) => Err(e),
    };
    server.abort();
    update?.ok_or_else(|| install_error("the updater found nothing to install"))
}

#[cfg(test)]
mod tests {
    use super::super::tests::signature::{fixture, installer, mock_app};
    use super::*;

    #[test]
    fn a_picked_signature_wins_and_skipping_needs_none() {
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(
            signature_to_check(some("picked"), some("pending"), true),
            Ok(some("picked")),
            "a picked signature is checked even when skipping"
        );
        assert_eq!(
            signature_to_check(None, some("pending"), false),
            Ok(some("pending"))
        );
        assert_eq!(signature_to_check(None, some("pending"), true), Ok(None));
        assert_eq!(
            signature_to_check(None, None, false),
            Err(OfflineInstallError::MissingSignature)
        );
    }

    #[test]
    fn a_sig_file_is_read_as_base64_or_as_minisign_text() {
        let b64 = fixture("installer.sig.b64");
        assert_eq!(signature_b64(&format!("{b64}\n")), b64);
        let text = String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(&b64)
                .unwrap(),
        )
        .unwrap();
        let key = fixture("key.pub.b64");
        let normalized = signature_b64(&text);
        assert!(super::super::verify_installer(&installer(), &normalized, &key).is_ok());
    }

    #[test]
    fn the_trusted_comment_gives_the_signing_time_and_file() {
        assert_eq!(
            signed_fields("timestamp:1796472462\tfile:Plumed_x64-setup.exe"),
            Signed {
                timestamp: Some(1796472462),
                file: Some("Plumed_x64-setup.exe".to_owned()),
            }
        );
        assert_eq!(signed_fields("throwaway test key"), Signed::default());
    }

    #[test]
    fn only_this_installs_kind_and_processor_is_accepted() {
        let ok = check_installer(
            Some(BundleType::Nsis),
            false,
            "x86_64",
            Some("Plumed_x64-setup.exe"),
            "Plumed_x64-setup (1).exe",
        );
        assert_eq!(ok, Ok(()));
        let wrong = Err(OfflineInstallError::WrongInstaller {
            expected: ".deb, x86_64".to_owned(),
        });
        assert_eq!(
            check_installer(
                Some(BundleType::Deb),
                false,
                "x86_64",
                None,
                "Plumed_amd64.rpm"
            ),
            wrong
        );
        // The signed name wins over a renamed file.
        assert_eq!(
            check_installer(
                Some(BundleType::Deb),
                false,
                "x86_64",
                Some("Plumed-1.9.3-1.x86_64.rpm"),
                "a.deb"
            ),
            wrong
        );
        assert_eq!(
            check_installer(
                Some(BundleType::Deb),
                false,
                "x86_64",
                None,
                "Plumed_amd64.deb"
            ),
            Ok(())
        );
        // macOS signed names have no processor: the picked name tells it.
        assert!(check_installer(
            Some(BundleType::App),
            false,
            "aarch64",
            Some("Plumed.app.tar.gz"),
            "Plumed_x86_64_darwin.app.tar.gz"
        )
        .is_err());
        assert_eq!(
            check_installer(
                Some(BundleType::App),
                false,
                "aarch64",
                Some("Plumed.app.tar.gz"),
                "Plumed_aarch64_darwin.app.tar.gz"
            ),
            Ok(())
        );
        assert_eq!(
            check_installer(
                Some(BundleType::AppImage),
                false,
                "x86_64",
                None,
                "Plumed_amd64.AppImage"
            ),
            Ok(())
        );
    }

    #[test]
    fn development_and_pacman_installs_do_not_update_themselves() {
        let unsupported = Err(OfflineInstallError::Unsupported);
        assert_eq!(
            check_installer(None, false, "x86_64", None, "a.deb"),
            unsupported
        );
        assert_eq!(
            check_installer(Some(BundleType::Deb), true, "x86_64", None, "a.deb"),
            unsupported
        );
        assert_eq!(
            check_installer(Some(BundleType::Dmg), false, "aarch64", None, "a.dmg"),
            unsupported
        );
    }

    #[test]
    fn an_installer_signed_before_this_build_is_a_downgrade() {
        assert!(older_than_build(Some(100), Some(200)));
        assert!(!older_than_build(Some(300), Some(200)));
        assert!(!older_than_build(None, Some(200)));
        assert!(!older_than_build(Some(100), None));
    }

    #[test]
    fn the_build_knows_its_commit_time() {
        assert!(source_timestamp().is_some_and(|t| t > 1_700_000_000));
    }

    #[tokio::test]
    async fn the_updater_builds_an_update_offline() {
        let app = mock_app(&fixture("key.pub.b64"));
        let signature = fixture("installer.sig.b64");
        let update = offline_update(app.handle(), &signature).await.unwrap();
        assert_eq!(update.version, app.package_info().version.to_string());
        assert_eq!(update.signature, signature);
        assert!(offline_update(app.handle(), "").await.is_ok());
    }
}
