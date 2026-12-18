//! App updates (Plumed fork, written with Claude Code): which releases the
//! user follows, and the Tauri updater pointed at them.
//!
//! - Channel ([`UpdateChannel`], setting `app_update_channel`): `stable`
//!   (default, also for settings saved before the setting existed) reads the
//!   latest release's `latest.json`; `beta` reads the GitHub listing of the 10
//!   newest releases and takes the newest one carrying `latest.json`,
//!   pre-release or not; `disabled` makes no check unless the user asks.
//! - The updater installs only a newer version (semver: `0.2.0-beta.2` is
//!   newer than `0.2.0-beta.1` and older than `0.2.0`), so beta users get the
//!   final release and going back to stable never downgrades.
//! - GitHub first; when that fails (blocked network, timeout, error answer)
//!   the same files through the Plumed relay (`plumed_relay_protocol::releases`),
//!   with the installer URL inside `latest.json` rewritten to the relay too. An
//!   installer download that fails on GitHub is retried through the relay.
//!   The updater checks the installer's signature against the public key in
//!   `tauri.conf.json`, so a relay cannot forge an update.
//! - A release whose `latest.json` lacks this platform (its build is late,
//!   see AGENTS.FORK.md "Releases") is "no update yet", not an error, and
//!   is not retried through the relay (it serves the same file).

use crate::model::download::{relay_bases, update_mirror};
use base64::Engine;
use plumed_relay_protocol::models::safe_segment;
use plumed_relay_protocol::releases::{
    ReleaseFile, GITHUB_API_URL, GITHUB_URL, LATEST_JSON, LISTING_API_PATH, RELAY_LISTING_PATH,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Url};
use tauri_plugin_updater::{Update, UpdaterBuilder, UpdaterExt};

mod offline;
pub mod quiet;
pub use offline::{install as install_offline, OfflineInstallError};

/// No version, no system: nothing tells users apart.
const USER_AGENT: &str = "Plumed";
/// For the listing and `latest.json` (not the installer download).
const TIMEOUT: Duration = Duration::from_secs(20);
/// Tells the frontend the channel changed (payload: the new channel).
const CHANNEL_EVENT: &str = "app-update-channel";
/// Tells the frontend (sidebar button) that a check found a newer version.
const AVAILABLE_EVENT: &str = "app-update-available";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
    Disabled,
}

impl UpdateChannel {
    /// The serialized name, also sent in the anonymous statistics.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Disabled => "disabled",
        }
    }
}

/// The update found by the last check, until it is installed.
static PENDING: Mutex<Option<Update>> = Mutex::new(None);

/// The channel a check follows: none for an automatic check when updates
/// are disabled, stable for the manual check offered then.
fn channel_to_check(channel: UpdateChannel, manual: bool) -> Option<UpdateChannel> {
    match (channel, manual) {
        (UpdateChannel::Disabled, false) => None,
        (UpdateChannel::Disabled, true) => Some(UpdateChannel::Stable),
        (channel, _) => Some(channel),
    }
}

/// Where the release files come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    GitHub,
    Relay,
}

impl Route {
    fn file_url(self, file: &ReleaseFile, relay: &str) -> String {
        match self {
            Route::GitHub => format!("{GITHUB_URL}{}", file.github_path()),
            Route::Relay => format!("{}{}", relay.trim_end_matches('/'), file.path()),
        }
    }

    fn listing_url(self, relay: &str) -> String {
        match self {
            Route::GitHub => format!("{GITHUB_API_URL}{LISTING_API_PATH}"),
            Route::Relay => format!("{}{RELAY_LISTING_PATH}", relay.trim_end_matches('/')),
        }
    }
}

/// The part of a GitHub release the beta channel reads.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// The `latest.json` of the newest non-draft release that has one (GitHub
/// lists newest first). The URL is built from the tag, never taken from the
/// listing.
fn newest_manifest(releases: &[Release]) -> Option<ReleaseFile> {
    releases
        .iter()
        .find(|r| {
            !r.draft && safe_segment(&r.tag_name) && r.assets.iter().any(|a| a.name == LATEST_JSON)
        })
        .map(|r| ReleaseFile::Asset {
            tag: r.tag_name.clone(),
            asset: LATEST_JSON.to_owned(),
        })
}

/// The same file through the relay, when `url` is one of our GitHub release files.
fn through_relay(url: &Url, relay: &str) -> Option<Url> {
    let file = ReleaseFile::from_github_url(url.as_str())?;
    Route::Relay.file_url(&file, relay).parse().ok()
}

/// Most of a release listing read (10 releases take about 100 KB).
const MAX_LISTING_SIZE: u64 = 4 * 1024 * 1024;

async fn fetch_listing(url: &str) -> Result<Vec<Release>, String> {
    let client = crate::utils::http::client(url, TIMEOUT, USER_AGENT, 5)?;
    let accept = [("accept", "application/vnd.github+json".to_owned())];
    let response = client.get(url, &accept).await?;
    if !response.is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let body = response.bytes(MAX_LISTING_SIZE).await?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

/// The `latest.json` the channel follows.
async fn manifest(
    channel: UpdateChannel,
    route: Route,
    relay: &str,
) -> Result<ReleaseFile, String> {
    match channel {
        UpdateChannel::Beta => {
            let releases = fetch_listing(&route.listing_url(relay)).await?;
            newest_manifest(&releases).ok_or_else(|| "no release carries latest.json".to_owned())
        }
        UpdateChannel::Stable | UpdateChannel::Disabled => Ok(ReleaseFile::LatestJson),
    }
}

/// The updater's builder, with Plumed's TLS provider installed first: the
/// updater installs ring's (no post-quantum key exchange) when none is set.
fn updater_builder<R: tauri::Runtime>(app: &AppHandle<R>) -> UpdaterBuilder {
    crate::utils::http::install_tls_provider();
    app.updater_builder()
}

async fn check_on<R: tauri::Runtime>(
    app: &AppHandle<R>,
    channel: UpdateChannel,
    route: Route,
    relay: &str,
) -> Result<Option<Update>, String> {
    let file = manifest(channel, route, relay).await?;
    let endpoint = Url::parse(&route.file_url(&file, relay)).map_err(|e| e.to_string())?;
    let update = updater_builder(app)
        .endpoints(vec![endpoint])
        .and_then(|b| b.timeout(TIMEOUT).build())
        .map_err(|e| e.to_string())?
        .check()
        .await;
    let mut update = no_build_yet_is_no_update(update)?;
    if let (Route::Relay, Some(found)) = (route, update.as_mut()) {
        if let Some(url) = through_relay(&found.download_url, relay) {
            found.download_url = url;
        }
    }
    Ok(update)
}

/// A newer version released without this platform's build (yet) is no update.
fn no_build_yet_is_no_update<T>(
    checked: Result<Option<T>, tauri_plugin_updater::Error>,
) -> Result<Option<T>, String> {
    match checked {
        Err(tauri_plugin_updater::Error::TargetNotFound(target)) => {
            log::info!("A newer version exists, but not for {target} yet");
            Ok(None)
        }
        other => other.map_err(|e| e.to_string()),
    }
}

/// Looks for an update on `channel`: GitHub, then each relay in order, or
/// only the administrator's update mirror when the policy sets one (its
/// installer URLs then point to the mirror too, so `install` stays on it).
async fn check_channel(app: &AppHandle, channel: UpdateChannel) -> Result<Option<Update>, String> {
    let relays = relay_bases();
    let mut errors = Vec::new();
    if update_mirror().is_none() {
        // The GitHub route ignores the relay argument.
        match check_on(app, channel, Route::GitHub, "").await {
            Ok(update) => return Ok(update),
            Err(github) => errors.push(format!("GitHub: {github}")),
        }
    }
    for relay in relays {
        // `dangerousInsecureTransportProtocol` (for the offline update's
        // loopback check) lets the updater take http: online sources must not.
        if !relay.starts_with("https://") {
            log::warn!("Skipping the update relay {relay}: not https");
            continue;
        }
        if !errors.is_empty() {
            log::warn!(
                "Update check failed ({}), trying {relay}",
                errors.join("; ")
            );
        }
        match check_on(app, channel, Route::Relay, relay).await {
            Ok(update) => return Ok(update),
            Err(e) => errors.push(format!("{relay}: {e}")),
        }
    }
    Err(errors.join("; "))
}

/// An update found by a check, as the frontend shows it: the sidebar button
/// and, unless `skipped`, the update popup with the release notes.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct UpdateOffer {
    /// For example "1.7.0-beta.3".
    pub version: String,
    /// The release notes from `latest.json`, empty when it has none.
    pub notes: String,
    /// The user chose "Skip this version" for it: no popup, the button stays.
    pub skipped: bool,
    /// The installer for this computer (GitHub or the relay that answered),
    /// opened in the browser when the app cannot download it.
    #[serde(rename = "installerUrl")]
    pub installer_url: String,
}

impl UpdateOffer {
    fn new(version: &str, notes: Option<&str>, skipped_version: &str, installer_url: &str) -> Self {
        Self {
            version: version.to_owned(),
            notes: notes.unwrap_or_default().trim().to_owned(),
            skipped: version == skipped_version,
            installer_url: installer_url.to_owned(),
        }
    }
}

/// The update found by the last check, if any, with the user's skip choice.
fn offer_of(app: &AppHandle, update: &Update) -> UpdateOffer {
    let skipped = crate::settings::load_settings(app).app_update_skipped_version;
    UpdateOffer::new(
        &update.version,
        update.body.as_deref(),
        &skipped,
        update.download_url.as_str(),
    )
}

/// The newer version, if any, on the user's channel, announced to the
/// frontend so the sidebar offers it whoever asked (daily check, Settings >
/// Online). An automatic check (`manual` false) does nothing when updates
/// are disabled.
pub async fn check(app: &AppHandle, manual: bool) -> Result<Option<UpdateOffer>, String> {
    let settings = crate::settings::load_settings(app);
    let Some(channel) = channel_to_check(settings.app_update_channel, manual) else {
        return Ok(None);
    };
    let update = check_channel(app, channel).await?;
    let offer = update.as_ref().map(|u| offer_of(app, u));
    *PENDING.lock().map_err(|e| e.to_string())? = update;
    if let Some(offer) = &offer {
        if let Err(e) = app.emit(AVAILABLE_EVENT, offer) {
            log::warn!("Could not announce the app update: {e}");
        }
    }
    Ok(offer)
}

/// The update the last check found, for a frontend that missed the event.
pub fn pending_offer(app: &AppHandle) -> Option<UpdateOffer> {
    let pending = PENDING.lock().ok()?;
    pending.as_ref().map(|u| offer_of(app, u))
}

/// "Skip this version": the popup no longer opens for `version`.
pub fn skip_version(app: &AppHandle, version: &str) -> Result<(), String> {
    let mut settings = crate::settings::load_settings(app);
    settings.app_update_skipped_version = version.to_owned();
    crate::settings::save_settings(app, &settings)
}

/// Downloads and installs the update found by the last check, reporting the
/// download in percent (each value once). Installs only once no dictation
/// runs ([`quiet`]).
pub async fn install(app: &AppHandle, on_progress: impl Fn(u8)) -> Result<(), String> {
    let update = PENDING
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or_else(|| "no update to install".to_owned())?;
    let bytes = download_from_any_source(&update, &on_progress).await?;
    let installing = quiet::wait_until_quiet(app).await?;
    update.install(bytes).map_err(|e| e.to_string())?;
    installing.keep();
    Ok(())
}

/// The installer, from GitHub, else through each relay.
async fn download_from_any_source(
    update: &Update,
    on_progress: &impl Fn(u8),
) -> Result<Vec<u8>, String> {
    let mut last_error = match download(update, on_progress).await {
        Ok(bytes) => return Ok(bytes),
        Err(e) => e.to_string(),
    };
    for relay in relay_bases() {
        let Some(url) = through_relay(&update.download_url, relay) else {
            break;
        };
        log::warn!("Update download failed ({last_error}), trying {relay}");
        let mut relayed = update.clone();
        relayed.download_url = url;
        match download(&relayed, on_progress).await {
            Ok(bytes) => return Ok(bytes),
            Err(e) => last_error = e.to_string(),
        }
    }
    Err(last_error)
}

/// `plugins.updater.pubkey` of `tauri.conf.json`, the key every installer is
/// checked against.
pub(super) fn updater_pubkey<R: tauri::Runtime>(app: &AppHandle<R>) -> String {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str())
        .unwrap_or_default()
        .to_owned()
}

/// The updater's own check (`tauri_plugin_updater`'s `verify_signature`, not
/// public): key and signature are base64 of the minisign text files. Gives
/// the trusted comment (`timestamp:...\tfile:...`).
fn verify_installer(
    bytes: &[u8],
    signature: &str,
    pubkey: &str,
) -> Result<String, OfflineInstallError> {
    let text = |b64: &str| {
        let decoded = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
        String::from_utf8(decoded).ok()
    };
    let key = text(pubkey).and_then(|k| minisign_verify::PublicKey::decode(&k).ok());
    let signature = text(signature).and_then(|s| minisign_verify::Signature::decode(&s).ok());
    match (key, signature) {
        (Some(key), Some(signature)) if key.verify(bytes, &signature, true).is_ok() => {
            Ok(signature.trusted_comment().to_owned())
        }
        _ => Err(OfflineInstallError::BadSignature),
    }
}

async fn download(
    update: &Update,
    on_progress: &impl Fn(u8),
) -> Result<Vec<u8>, tauri_plugin_updater::Error> {
    let mut downloaded = 0u64;
    let mut last = None;
    update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                if let Some(percent) = total.filter(|t| *t > 0).map(|t| percent(downloaded, t)) {
                    if last != Some(percent) {
                        last = Some(percent);
                        on_progress(percent);
                    }
                }
            },
            || {},
        )
        .await
}

fn percent(done: u64, total: u64) -> u8 {
    (done.saturating_mul(100) / total).min(100) as u8
}

/// The user's choice, from the startup wizard or the settings: it also
/// counts as answering the wizard question.
fn apply_channel_choice(settings: &mut crate::settings::AppSettings, channel: UpdateChannel) {
    settings.app_update_channel = channel;
    settings.app_update_channel_asked = true;
}

/// Saves the channel and tells the frontend.
pub fn set_channel(app: &AppHandle, channel: UpdateChannel) -> Result<(), String> {
    crate::admin::policy::current().check_channel(channel)?;
    let mut settings = crate::settings::load_settings(app);
    apply_channel_choice(&mut settings, channel);
    crate::settings::save_settings(app, &settings)?;
    if let Err(e) = app.emit(CHANNEL_EVENT, channel) {
        log::warn!("Failed to announce the update channel: {e}");
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::settings::AppSettings;

    #[test]
    fn a_release_without_our_platform_is_no_update_yet() {
        use tauri_plugin_updater::Error;
        let missing =
            no_build_yet_is_no_update::<()>(Err(Error::TargetNotFound("darwin-aarch64".into())));
        assert_eq!(missing, Ok(None));
        let other = no_build_yet_is_no_update::<()>(Err(Error::EmptyEndpoints));
        assert!(other.is_err());
    }

    #[test]
    fn channel_name_matches_its_serialized_form() {
        for channel in [
            UpdateChannel::Stable,
            UpdateChannel::Beta,
            UpdateChannel::Disabled,
        ] {
            let json = serde_json::to_string(&channel).unwrap();
            assert_eq!(json, format!("\"{}\"", channel.as_str()));
        }
    }

    #[test]
    fn an_offer_is_skipped_only_for_the_skipped_version() {
        let offer = UpdateOffer::new("1.7.0", Some("  - fixes\n"), "1.7.0-beta.3", "");
        assert_eq!(offer.notes, "- fixes");
        assert!(!offer.skipped);
        assert!(UpdateOffer::new("1.7.0", None, "1.7.0", "").skipped);
        assert_eq!(UpdateOffer::new("1.7.0", None, "", "").notes, "");
        assert!(!UpdateOffer::new("1.7.0", None, "", "").skipped);
    }

    #[test]
    fn choosing_a_channel_marks_the_question_answered() {
        let mut settings = AppSettings::default();
        assert!(!settings.app_update_channel_asked);
        apply_channel_choice(&mut settings, UpdateChannel::Stable);
        assert!(settings.app_update_channel_asked);
        assert_eq!(settings.app_update_channel, UpdateChannel::Stable);
    }

    const RELAY: &str = "https://relay.test/";

    fn release(tag: &str, draft: bool, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.to_owned(),
            draft,
            assets: assets
                .iter()
                .map(|name| Asset {
                    name: (*name).to_owned(),
                })
                .collect(),
        }
    }

    #[test]
    fn the_channel_defaults_to_stable_and_saves_in_snake_case() {
        let old: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.app_update_channel, UpdateChannel::Stable);
        let beta: AppSettings = serde_json::from_str(r#"{"app_update_channel": "beta"}"#).unwrap();
        assert_eq!(beta.app_update_channel, UpdateChannel::Beta);
        assert_eq!(
            serde_json::to_string(&UpdateChannel::Disabled).unwrap(),
            "\"disabled\""
        );
    }

    #[test]
    fn disabled_only_checks_when_asked_and_then_on_stable() {
        assert_eq!(channel_to_check(UpdateChannel::Disabled, false), None);
        assert_eq!(
            channel_to_check(UpdateChannel::Disabled, true),
            Some(UpdateChannel::Stable)
        );
        assert_eq!(
            channel_to_check(UpdateChannel::Beta, false),
            Some(UpdateChannel::Beta)
        );
    }

    #[test]
    fn beta_takes_the_newest_published_release_with_a_manifest() {
        let releases = [
            release("0.3.0-beta.1", true, &[LATEST_JSON]),
            release("medical-data", false, &["manifest.json"]),
            release("bad/tag", false, &[LATEST_JSON]),
            release(
                "0.2.0-beta.2",
                false,
                &["Plumed_x64-setup.exe", LATEST_JSON],
            ),
            release("0.1.0", false, &[LATEST_JSON]),
        ];
        assert_eq!(
            newest_manifest(&releases),
            Some(ReleaseFile::Asset {
                tag: "0.2.0-beta.2".into(),
                asset: LATEST_JSON.into()
            })
        );
        assert_eq!(newest_manifest(&releases[..3]), None);
    }

    #[test]
    fn routes_point_at_github_or_the_relay() {
        let file = ReleaseFile::LatestJson;
        assert_eq!(
            Route::GitHub.file_url(&file, RELAY),
            "https://github.com/PlumedOrg/Plumed/releases/latest/download/latest.json"
        );
        assert_eq!(
            Route::Relay.file_url(&file, RELAY),
            "https://relay.test/releases/latest/download/latest.json"
        );
        assert_eq!(
            Route::GitHub.listing_url(RELAY),
            "https://api.github.com/repos/PlumedOrg/Plumed/releases?per_page=10"
        );
        assert_eq!(
            Route::Relay.listing_url(RELAY),
            "https://relay.test/releases/list"
        );
    }

    #[test]
    fn only_our_github_installers_are_rewritten_to_the_relay() {
        let ours: Url =
            "https://github.com/PlumedOrg/Plumed/releases/download/0.2.0/Plumed_amd64.deb"
                .parse()
                .unwrap();
        assert_eq!(
            through_relay(&ours, RELAY).map(String::from).as_deref(),
            Some("https://relay.test/releases/download/0.2.0/Plumed_amd64.deb")
        );
        let other: Url = "https://example.org/Plumed_amd64.deb".parse().unwrap();
        assert_eq!(through_relay(&other, RELAY), None);
    }

    /// `scripts/make-latest-json.py` reads the repository from this endpoint.
    #[test]
    fn the_configured_endpoint_is_the_stable_one() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(
            conf["plugins"]["updater"]["endpoints"][0],
            Route::GitHub.file_url(&ReleaseFile::LatestJson, RELAY)
        );
    }

    #[test]
    fn percent_is_capped_and_rounded_down() {
        assert_eq!(percent(0, 200), 0);
        assert_eq!(percent(199, 200), 99);
        assert_eq!(percent(300, 200), 100);
    }

    /// The real updater (mock app, `tauri::test`) against a local relay:
    /// the installer must carry a valid signature from the app's key.
    /// Fixtures: a throwaway minisign key pair (secret key discarded),
    /// base64 encoded as `tauri signer` and `latest.json` expect.
    #[test]
    fn every_online_update_source_is_https() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let endpoints = config["plugins"]["updater"]["endpoints"]
            .as_array()
            .unwrap();
        let sources = endpoints
            .iter()
            .map(|e| e.as_str().unwrap())
            .chain([GITHUB_URL, GITHUB_API_URL])
            .chain(relay_bases());
        for source in sources {
            assert!(source.starts_with("https://"), "{source}");
        }
    }

    pub(crate) mod signature {
        use super::*;
        use axum::{routing::get, Router};

        const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/updater/");
        const ASSET: &str = "Plumed_setup.bin";

        pub(crate) fn fixture(name: &str) -> String {
            std::fs::read_to_string(format!("{FIXTURES}{name}"))
                .unwrap()
                .trim()
                .to_owned()
        }

        pub(crate) fn installer() -> Vec<u8> {
            std::fs::read(format!("{FIXTURES}installer.bin")).unwrap()
        }

        pub(crate) fn mock_app(pubkey: &str) -> tauri::App<tauri::test::MockRuntime> {
            let mut context = tauri::test::mock_context(tauri::test::noop_assets());
            context
                .config_mut()
                .plugins
                .0
                .insert("updater".into(), serde_json::json!({ "pubkey": pubkey }));
            tauri::test::mock_builder()
                .plugin(tauri_plugin_updater::Builder::new().build())
                .build(context)
                .unwrap()
        }

        /// Serves `latest.json` announcing `version` (the mock app is 0.1.0)
        /// and `served` as its installer; returns the relay base URL.
        async fn relay(version: &str, served: Vec<u8>) -> String {
            let target = tauri_plugin_updater::target().unwrap();
            // the manifest names the GitHub URL: the check must rewrite it
            let manifest = serde_json::json!({
                "version": version,
                "platforms": { target: {
                    "url": format!("{GITHUB_URL}{}", ReleaseFile::Asset {
                        tag: version.to_owned(),
                        asset: ASSET.to_owned(),
                    }.github_path()),
                    "signature": fixture("installer.sig.b64"),
                }},
            })
            .to_string();
            let installer_path = ReleaseFile::Asset {
                tag: version.to_owned(),
                asset: ASSET.to_owned(),
            }
            .path();
            let app = Router::new()
                .route(
                    &ReleaseFile::LatestJson.path(),
                    get(move || async move { manifest }),
                )
                .route(&installer_path, get(move || async move { served }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            base
        }

        async fn check(pubkey: &str, version: &str, served: Vec<u8>) -> Option<Update> {
            let relay = relay(version, served).await;
            let app = mock_app(pubkey);
            let update = check_on(app.handle(), UpdateChannel::Stable, Route::Relay, &relay)
                .await
                .unwrap();
            if let Some(found) = &update {
                assert!(
                    found.download_url.as_str().starts_with(&relay),
                    "installer not fetched through the relay: {}",
                    found.download_url
                );
            }
            update
        }

        #[tokio::test]
        async fn an_installer_signed_with_our_key_downloads() {
            let update = check(&fixture("key.pub.b64"), "9.9.9", installer())
                .await
                .expect("a newer version is offered");
            assert_eq!(update.version, "9.9.9");
            let bytes = download(&update, &|_| {}).await.unwrap();
            assert_eq!(bytes, installer());
        }

        #[tokio::test]
        async fn a_tampered_installer_is_refused() {
            let mut tampered = installer();
            tampered[0] ^= 1;
            let update = check(&fixture("key.pub.b64"), "9.9.9", tampered)
                .await
                .unwrap();
            assert!(matches!(
                download(&update, &|_| {}).await,
                Err(tauri_plugin_updater::Error::Minisign(_))
            ));
        }

        #[tokio::test]
        async fn an_installer_signed_with_another_key_is_refused() {
            let update = check(&fixture("other-key.pub.b64"), "9.9.9", installer())
                .await
                .unwrap();
            assert!(matches!(
                download(&update, &|_| {}).await,
                Err(tauri_plugin_updater::Error::Minisign(_))
            ));
        }

        #[test]
        fn a_downloaded_installer_is_checked_like_a_download() {
            let key = fixture("key.pub.b64");
            let signature = fixture("installer.sig.b64");
            assert_eq!(
                verify_installer(&installer(), &signature, &key),
                Ok("throwaway test key".to_owned())
            );
            let mut tampered = installer();
            tampered[0] ^= 1;
            assert_eq!(
                verify_installer(&tampered, &signature, &key),
                Err(OfflineInstallError::BadSignature)
            );
            assert_eq!(
                verify_installer(&installer(), &signature, &fixture("other-key.pub.b64")),
                Err(OfflineInstallError::BadSignature)
            );
            assert_eq!(
                verify_installer(&installer(), "not base64", &key),
                Err(OfflineInstallError::BadSignature)
            );
        }

        #[test]
        fn the_offline_install_reads_the_configured_key() {
            let key = fixture("key.pub.b64");
            assert_eq!(updater_pubkey(mock_app(&key).handle()), key);
        }

        #[tokio::test]
        async fn an_older_or_equal_version_is_no_update() {
            for version in ["0.0.9", "0.1.0"] {
                assert!(check(&fixture("key.pub.b64"), version, installer())
                    .await
                    .is_none());
            }
        }
    }
}
