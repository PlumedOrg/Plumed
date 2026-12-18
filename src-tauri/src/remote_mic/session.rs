//! One remote-mic session: rooms, QR code, pairing, then transcription of each
//! recording sent by the phone. Everything stays in RAM and dies with the session.
//! Keep `PhoneMic_server/protocol_details.md` in sync with any change here.
//!
//! Lifecycle (`run`): open the lobby room, show its QR code, then serve it
//! (`serve`) until the user stops. A confirmed phone gets a private room of its
//! own (see `protocol`), and the lobby is then replaced, so the QR code shown
//! changes and a photo of an old one opens nothing. The QR code stays visible:
//! scanning it pairs a new phone, which replaces the bound one. If the relay
//! drops a room (restart, 24 h limit), a new lobby is opened, or the phone
//! must scan again.

use super::audio::transcribe_pcm;
use super::client::{
    self, phone_link, relay_is_newer, ClientError, RelayClient, Room, APP_OUTDATED,
    PROTOCOL_MISMATCH,
};
use super::protocol::{Event, Outgoing, Pairing, Step, Via, CANDIDATE_TTL};
use log::{info, warn};
use parking_lot::Mutex;
use plumed_relay_protocol::{Frame, PROTOCOL_VERSION};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::mpsc;

/// After a confirmation, `BOUND` is sent again this often, `BOUND_RESENDS`
/// times: a stale phone tab polling the same mailbox may swallow the first one.
const BOUND_RESEND: Duration = Duration::from_secs(2);
const BOUND_RESENDS: u32 = 5;
/// Pause before polling again after a network error.
const RETRY_DELAY: Duration = match cfg!(test) {
    true => Duration::from_millis(20),
    false => Duration::from_secs(3),
};
/// Recordings waiting for the transcriber; more are dropped (a phone flooding
/// the desktop must not pile up pastes, nor memory).
const QUEUE_LEN: usize = 4;
/// A recording still queued after this long is dropped: by then the user has
/// moved on, and pasting it would land in whatever window has the focus now.
/// Cited on the website PhoneMic page, keep it in sync.
const MAX_QUEUE_AGE: Duration = Duration::from_secs(30);
/// A transcript ready more than this after the phone's `END` reached the
/// desktop is not pasted: the user has probably moved on to another window
/// or field, and the text would land there. Measured from the reception of
/// `END` (`Queued::at`, the only timestamp we have: the phone sends none),
/// so it covers the queue wait and the transcription, not the relay delay.
/// 20 s leaves room for transcribing a long recording (about 0.2 s per
/// second of audio) while staying under the 30 s queue limit.
/// Cited on the website PhoneMic page, keep it in sync.
const MAX_PASTE_DELAY: Duration = Duration::from_secs(20);
/// Event telling the interface a transcript was kept out of the paste.
const LATE_EVENT: &str = "remote-mic-late-transcript";
pub const STATE_EVENT: &str = "remote-mic-state";
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Stopped,
    Starting,
    /// QR code shown, no phone yet.
    Waiting,
    /// Phone joined (with a valid hello proof): the user must accept it.
    Verify,
    Connected,
}

/// What the UI shows. `error` explains the last stop, if any.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Snapshot {
    pub status: Status,
    pub qr: Option<String>,
    pub link: Option<String>,
    /// Origin of the relay the session uses (one of `client::relay_origins`).
    pub relay: Option<String>,
    pub fingerprint: Option<String>,
    pub error: Option<String>,
    /// Values interpolated into `error` (a translation key) by the interface.
    pub error_params: Option<std::collections::BTreeMap<&'static str, String>>,
    /// The relay is on a newer protocol: the interface offers to update Plumed,
    /// even when the automatic update check is disabled.
    pub update_app: bool,
    /// A translation key shown while the session runs: the page check found
    /// a page file this computer received changed (`PAGE_TAMPERED`).
    pub warning: Option<String>,
}

pub enum Command {
    /// The user answered for the candidate `fingerprint` identifies: `accepted` binds, otherwise refuses.
    Confirm {
        fingerprint: String,
        accepted: bool,
    },
    Stop(StopReason),
}

/// Who asked the session to stop, for the log: a QR code vanishing on its
/// own must be told apart from a click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopReason {
    /// The Disconnect button.
    Disconnect,
    /// PhoneMic turned off: the Microphone source picked on Dicter or
    /// Réunion, or the setting itself.
    Disabled,
}

impl std::fmt::Display for StopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StopReason::Disconnect => "the Disconnect button was clicked",
            StopReason::Disabled => {
                "PhoneMic was turned off (Microphone source picked, or the setting)"
            }
        })
    }
}

/// Logs why the session stops on a command: `None` means the command
/// channel closed (the app is quitting).
fn log_stop(command: Option<&Command>) {
    match command {
        Some(Command::Stop(why)) => info!("Remote mic: session stopped: {why}"),
        _ => info!("Remote mic: session stopped: the app dropped the session"),
    }
}

/// Tauri-managed handle on the (at most one) running session.
#[derive(Default)]
pub struct RemoteMicState {
    commands: Mutex<Option<mpsc::UnboundedSender<Command>>>,
    snapshot: Mutex<Snapshot>,
}

impl RemoteMicState {
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().clone()
    }

    /// `origins`: relays to try in order (`client::relay_origins`).
    pub fn start(&self, app: AppHandle, origins: Vec<String>) -> Result<(), String> {
        let mut commands = self.commands.lock();
        if commands.as_ref().is_some_and(|tx| !tx.is_closed()) {
            return Err("PhoneMic is already running".to_string());
        }
        let (tx, rx) = mpsc::unbounded_channel();
        *commands = Some(tx);
        tauri::async_runtime::spawn(run(app, origins, rx));
        Ok(())
    }

    /// Sends a command to the running session (ignored when none runs).
    pub fn send(&self, command: Command) {
        if let Some(tx) = self.commands.lock().as_ref() {
            let _ = tx.send(command);
        }
    }
}

/// Stores and broadcasts the UI state.
/// Generic over the runtime so tests drive `serve` with a mock app.
struct Ui<'a, R: Runtime = tauri::Wry> {
    app: &'a AppHandle<R>,
}

impl<R: Runtime> Ui<'_, R> {
    fn update(&self, change: impl FnOnce(&mut Snapshot)) {
        use tauri::Manager;
        let state = self.app.state::<RemoteMicState>();
        let snapshot = {
            let mut s = state.snapshot.lock();
            change(&mut s);
            s.clone()
        };
        let _ = self.app.emit(STATE_EVENT, snapshot);
    }

    /// Reflects the pairing state; the QR code is only re-rendered when it changed.
    fn show(&self, origin: &str, room: &Room, pairing: &Pairing) {
        let link = phone_link(origin, room, &pairing.link_key());
        let status = match (pairing.awaits_confirmation(), pairing.is_bound()) {
            (true, _) => Status::Verify,
            (false, true) => Status::Connected,
            (false, false) => Status::Waiting,
        };
        let fingerprint = pairing.fingerprint().map(str::to_owned);
        self.update(|s| {
            if s.link.as_deref() != Some(link.as_str()) {
                s.qr = super::qr::encode_svg_data_uri(&link).ok();
                s.link = Some(link);
            }
            s.relay = Some(origin.to_owned());
            s.status = status;
            s.fingerprint = fingerprint;
            s.error = None;
        });
    }

    fn stopped(&self, error: Option<String>) {
        self.update(|s| {
            *s = Snapshot {
                error,
                ..Snapshot::default()
            }
        });
    }

    fn protocol_mismatch(&self, relay: Option<String>) {
        let update_app = relay.as_deref().is_some_and(relay_is_newer);
        let params = [
            ("relay", relay.unwrap_or_else(|| "?".to_string())),
            ("ours", PROTOCOL_VERSION.to_string()),
        ];
        let key = match update_app {
            true => APP_OUTDATED,
            false => PROTOCOL_MISMATCH,
        };
        self.out_of_date(key, Some(params.into_iter().collect()), update_app);
    }

    /// Stopped because the relay or Plumed is out of date; `update_app`
    /// offers the update.
    fn out_of_date(
        &self,
        key: &str,
        params: Option<std::collections::BTreeMap<&'static str, String>>,
        update_app: bool,
    ) {
        self.update(|s| {
            *s = Snapshot {
                error: Some(key.to_string()),
                error_params: params,
                update_app,
                ..Snapshot::default()
            }
        });
    }
}

async fn run(app: AppHandle, origins: Vec<String>, mut commands: mpsc::UnboundedReceiver<Command>) {
    let ui = Ui { app: &app };
    ui.update(|s| {
        *s = Snapshot {
            status: Status::Starting,
            ..Snapshot::default()
        }
    });
    info!(
        "Remote mic: session starting, relays to try: {}",
        origins.join(", ")
    );
    // Before anything else: never talk to a relay on another protocol version
    let client = match client::connect(&origins).await {
        Ok(client) => client,
        Err(e) => {
            warn!("Remote mic: session ended, no usable relay: {e}");
            commands.close();
            match e {
                ClientError::ProtocolMismatch(relay) => ui.protocol_mismatch(relay),
                ClientError::PageMissing { app_outdated } => ui.out_of_date(
                    &ClientError::PageMissing { app_outdated }.to_string(),
                    None,
                    app_outdated,
                ),
                other => ui.stopped(Some(other.to_string())),
            }
            return;
        }
    };
    match origins.first().map(String::as_str) {
        Some(first) if first != client.origin() => warn!(
            "Remote mic: using the backup relay {} because {first} did not answer",
            client.origin()
        ),
        _ => info!("Remote mic: using the relay {}", client.origin()),
    }
    let recordings = spawn_transcriber(app.clone());
    let error = serve(&client, &mut commands, &ui, &recordings).await.err();
    if let Some(e) = &error {
        warn!("Remote mic: session ended on an error: {e}");
    }
    // Nothing queued is pasted after a stop
    recordings.flush();
    // Close the channel so a new `start` is accepted before the UI hears "stopped"
    commands.close();
    ui.stopped(error);
}

/// Consecutive failed room creations (network error or server error) before
/// the session gives up: about 15 s of retries, so a connection reset by a
/// proxy or firewall does not end the session, while a dead relay still does.
const MAX_OPEN_FAILURES: u32 = 5;

/// Whether a failed room creation is worth trying again: the request may never
/// have reached the relay, or a proxy in between answered for it.
fn is_transient(e: &ClientError) -> bool {
    match e {
        ClientError::Network(_) => true,
        ClientError::Status(status) => status.is_server_error(),
        _ => false,
    }
}

/// Creates a room, waiting while the relay is full or rate limits us, and
/// retrying transient failures up to `MAX_OPEN_FAILURES` times in a row.
/// `Ok(None)` means the user stopped meanwhile.
async fn open_room(
    client: &RelayClient,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<Option<Room>, ClientError> {
    let mut failures = 0;
    loop {
        let delay = match client.create_room().await {
            Ok(room) => {
                info!("Remote mic: room opened on the relay (new QR code)");
                return Ok(Some(room));
            }
            Err(ClientError::RateLimited(secs)) => {
                warn!("Remote mic: the relay is busy, opening a room again in {secs} s");
                Duration::from_secs(secs.min(60))
            }
            Err(e) if is_transient(&e) && failures + 1 < MAX_OPEN_FAILURES => {
                failures += 1;
                warn!(
                    "Remote mic: opening a room failed ({}/{}), retrying: {}",
                    failures, MAX_OPEN_FAILURES, e
                );
                RETRY_DELAY
            }
            Err(e) => return Err(e),
        };
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            cmd = commands.recv() => if matches!(cmd, Some(Command::Stop(_)) | None) {
                log_stop(cmd.as_ref());
                return Ok(None);
            },
        }
    }
}

/// What a poller reports, tagged with its room id: a room just replaced may
/// still report, and is then ignored.
type Polled = (String, Result<Vec<Frame>, ClientError>);

/// A room whose desktop inbox is being long-polled.
struct Watched {
    room: Room,
    poller: tauri::async_runtime::JoinHandle<()>,
}

impl Watched {
    /// Network errors are retried so a flaky connection does not drop the
    /// session; only a closed room is reported (`RoomGone`), then it stops.
    fn new(client: &RelayClient, room: Room, tx: &mpsc::Sender<Polled>) -> Self {
        let (client, tx, polled) = (client.clone(), tx.clone(), room.clone());
        let poller = tauri::async_runtime::spawn(async move {
            loop {
                let delay = match client.poll(&polled).await {
                    Ok(frames) if frames.is_empty() => continue,
                    Ok(frames) => match tx.send((polled.id.clone(), Ok(frames))).await {
                        Ok(()) => continue,
                        Err(_) => break,
                    },
                    Err(ClientError::RoomGone) => {
                        let _ = tx
                            .send((polled.id.clone(), Err(ClientError::RoomGone)))
                            .await;
                        break;
                    }
                    Err(ClientError::RateLimited(secs)) => Duration::from_secs(secs.min(60)),
                    Err(e) => {
                        warn!("Remote mic: relay poll failed, retrying: {}", e);
                        RETRY_DELAY
                    }
                };
                tokio::time::sleep(delay).await;
            }
        });
        Self { room, poller }
    }

    fn is(&self, id: &str) -> bool {
        self.room.id == id
    }

    async fn close(self, client: &RelayClient) {
        self.poller.abort();
        client.close(&self.room).await;
    }
}

/// `open_room`, watched.
async fn open_watched(
    client: &RelayClient,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    tx: &mpsc::Sender<Polled>,
) -> Result<Option<Watched>, String> {
    match open_room(client, commands).await {
        Ok(room) => Ok(room.map(|room| Watched::new(client, room, tx))),
        Err(e) => {
            warn!("Remote mic: could not open a room on the relay: {e}");
            Err(e.to_string())
        }
    }
}

/// Posts what the protocol produced. A lost reply is not fatal: `BOUND` is
/// resent, and `RECEIVED`, `stale` or `denied` only update the phone screen.
async fn post(client: &RelayClient, lobby: &Room, private: Option<&Room>, outgoing: Vec<Outgoing>) {
    for ((via, inbox), frames) in by_inbox(outgoing) {
        let room = match via {
            Via::Lobby => lobby,
            Via::Private => match private {
                Some(room) => room,
                None => continue,
            },
        };
        if let Err(e) = client.send(room, &inbox, &frames).await {
            warn!("Remote mic: could not reach the phone: {}", e);
        }
    }
}

/// Runs of consecutive frames for the same inbox, in order: one request each.
fn by_inbox(outgoing: Vec<Outgoing>) -> Vec<((Via, String), Vec<Frame>)> {
    let mut runs: Vec<((Via, String), Vec<Frame>)> = Vec::new();
    for Outgoing { via, inbox, frame } in outgoing {
        match runs.last_mut() {
            Some(((v, last), frames)) if *v == via && *last == inbox => frames.push(frame),
            _ => runs.push(((via, inbox), vec![frame])),
        }
    }
    runs
}

/// What woke the session up.
enum Wake {
    Resend,
    Expiry,
    Command(Option<Command>),
    Polled(Option<Polled>),
    PageChecked(Result<(), ClientError>),
}

/// Delay before the one page check, after the QR code is shown: random in
/// 2..=9 s so the request does not stand out as the desktop's (a phone fetches
/// the page some seconds after the QR code appears). Once per session, never
/// periodic, so it costs the relay one page load per session.
fn page_check_delay() -> Duration {
    let mut byte = [0u8];
    let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut byte);
    Duration::from_millis(2_000 + u64::from(byte[0]) * 7_000 / 255)
}

/// Serves the lobby (the room of the QR code) and the private room of the
/// bound phone until the user stops. After a pairing, once the phone had
/// the time to read `BOUND` and move, the lobby is replaced: a photo of the
/// QR code is then worth nothing. Returns why it stopped, if not asked to.
async fn serve<R: Runtime>(
    client: &RelayClient,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    ui: &Ui<'_, R>,
    recordings: &RecordingQueue,
) -> Result<(), String> {
    let mut pairing = Pairing::new().map_err(|e| e.to_string())?;
    let (tx, mut incoming) = mpsc::channel(16);
    let Some(mut lobby) = open_watched(client, commands, &tx).await? else {
        return Ok(());
    };
    let mut private: Option<Watched> = None;
    let mut resend = tokio::time::interval(BOUND_RESEND);
    // `BOUND` resends left, plus one tick that replaces the lobby
    let mut bound_ticks = 0;
    let mut expiry = tokio::time::interval(CANDIDATE_TTL / 6);
    let page_check = async {
        tokio::time::sleep(page_check_delay()).await;
        client.check_page().await
    };
    tokio::pin!(page_check);
    let mut page_checked = false;

    let outcome = loop {
        ui.show(client.origin(), &lobby.room, &pairing);
        let wake = tokio::select! {
            _ = resend.tick(), if bound_ticks > 0 => Wake::Resend,
            _ = expiry.tick() => Wake::Expiry,
            cmd = commands.recv() => Wake::Command(cmd),
            polled = incoming.recv() => Wake::Polled(polled),
            checked = &mut page_check, if !page_checked => Wake::PageChecked(checked),
        };
        let step = match wake {
            Wake::PageChecked(checked) => {
                page_checked = true;
                match checked {
                    // Warned, not stopped: a filtering proxy on this computer's
                    // network alters page files as surely as a relay would, and
                    // stopping made PhoneMic unusable behind it (the QR code
                    // vanished 2 to 9 s after showing up), although a phone on
                    // mobile data never goes through that proxy.
                    Err(e @ ClientError::PageTampered) => {
                        warn!("Remote mic: the phone page served by the relay differs from ours, warning the user and going on");
                        let warning = e.to_string();
                        ui.update(|s| s.warning = Some(warning));
                    }
                    // An unreachable relay shows up through the polls anyway
                    Err(e) => warn!("Remote mic: phone page check failed, going on: {e}"),
                    Ok(()) => info!("Remote mic: phone page served by the relay is genuine"),
                }
                continue;
            }
            Wake::Resend => {
                bound_ticks -= 1;
                match bound_ticks {
                    0 => {
                        info!("Remote mic: replacing the room of the scanned QR code");
                        let Some(new) = open_watched(client, commands, &tx).await? else {
                            break Ok(());
                        };
                        std::mem::replace(&mut lobby, new).close(client).await;
                        Ok(Step::default())
                    }
                    _ => pairing
                        .resend_bound()
                        .map(|send| Step { send, event: None }),
                }
            }
            Wake::Expiry => {
                if pairing.expire_active(Instant::now()) {
                    info!("Remote mic: the phone was bound too long ago, it must scan again");
                    if let Some(old) = private.take() {
                        old.close(client).await;
                    }
                }
                let waiting = pairing.fingerprint().is_some();
                let step = pairing.expire_candidate(Instant::now());
                if waiting && pairing.fingerprint().is_none() {
                    info!("Remote mic: nobody accepted the phone in time, refused");
                }
                step
            }
            Wake::Command(Some(Command::Confirm {
                fingerprint,
                accepted: true,
            })) => {
                // A click about a phone that is no longer the candidate opens nothing
                if pairing.fingerprint() != Some(fingerprint.as_str()) {
                    continue;
                }
                let room = match client.create_room().await {
                    Ok(room) => room,
                    Err(e) => {
                        // The candidate stays: clicking again retries
                        warn!("Remote mic: could not open a room for the phone: {}", e);
                        continue;
                    }
                };
                let link = format!("{}.{}", room.id, room.phone_secret);
                let step = match pairing.confirm(&fingerprint, Some(&link)) {
                    Ok(step) => step,
                    Err(e) => {
                        warn!("Remote mic: could not bind the phone: {e}");
                        break Err(e.to_string());
                    }
                };
                info!("Remote mic: phone accepted, it moves to its own room");
                // REPLACED goes through the private room of the replaced phone
                post(
                    client,
                    &lobby.room,
                    private.as_ref().map(|p| &p.room),
                    step.send,
                )
                .await;
                if let Some(old) = private.replace(Watched::new(client, room, &tx)) {
                    old.close(client).await;
                }
                // A new phone: what the previous one sent is not pasted
                recordings.flush();
                bound_ticks = BOUND_RESENDS + 1;
                resend.reset();
                continue;
            }
            Wake::Command(Some(Command::Confirm {
                fingerprint,
                accepted: false,
            })) => {
                info!("Remote mic: phone refused by the user");
                pairing.confirm(&fingerprint, None)
            }
            Wake::Command(cmd @ (Some(Command::Stop(_)) | None)) => {
                log_stop(cmd.as_ref());
                break Ok(());
            }
            Wake::Polled(None) => {
                warn!("Remote mic: every relay poller stopped");
                break Err("relay poller stopped".to_string());
            }
            Wake::Polled(Some((id, result))) => {
                let from_lobby = lobby.is(&id);
                let from_private = private.as_ref().is_some_and(|p| p.is(&id));
                match (result, from_lobby, from_private) {
                    (Ok(frames), true, _) | (Ok(frames), _, true) => {
                        handle_frames(&mut pairing, frames, recordings)
                    }
                    (Err(ClientError::RoomGone), true, _) => {
                        info!("Remote mic: the relay dropped the room, opening a new one");
                        let Some(new) = open_watched(client, commands, &tx).await? else {
                            break Ok(());
                        };
                        lobby = new;
                        Ok(Step::default())
                    }
                    (Err(ClientError::RoomGone), _, true) => {
                        info!("Remote mic: the relay dropped the room of the phone");
                        pairing.unbind();
                        private = None;
                        Ok(Step::default())
                    }
                    (Err(e), true, _) | (Err(e), _, true) => {
                        warn!("Remote mic: polling the relay failed: {e}");
                        break Err(e.to_string());
                    }
                    // A room replaced meanwhile
                    (_, false, false) => continue,
                }
            }
        };
        match step {
            Ok(step) => {
                let private_room = private.as_ref().map(|p| &p.room);
                post(client, &lobby.room, private_room, step.send).await;
            }
            Err(e) => {
                warn!("Remote mic: a message from the phone broke the session: {e}");
                break Err(e.to_string());
            }
        }
    };
    lobby.close(client).await;
    if let Some(private) = private {
        private.close(client).await;
    }
    outcome
}

/// Feeds a batch to the protocol, queues the recordings, merges the replies.
fn handle_frames(
    pairing: &mut Pairing,
    frames: Vec<Frame>,
    recordings: &RecordingQueue,
) -> Result<Step, super::crypto::CryptoError> {
    let mut send: Vec<Outgoing> = Vec::new();
    for frame in frames {
        let step = pairing.on_frame(frame)?;
        // The only plain-text reply is `stale`, which anyone holding an old
        // QR code can trigger: one per batch, or a 1 MiB envelope of hellos
        // would make us post thousands of answers in a row
        let answered = send.iter().any(|o| matches!(o.frame, Frame::Text(_)));
        send.extend(
            step.send
                .into_iter()
                .filter(|o| !(answered && matches!(o.frame, Frame::Text(_)))),
        );
        match step.event {
            Some(Event::Recording { pcm, sample_rate }) => {
                if !recordings.push(pcm, sample_rate) {
                    warn!("Remote mic: transcription queue full, recording dropped");
                }
            }
            Some(Event::Fingerprint(_)) => {
                info!("Remote mic: a phone scanned the QR code, waiting for the user")
            }
            Some(Event::Paired) | None => {}
        }
    }
    Ok(Step { send, event: None })
}

struct Queued {
    pcm: Vec<i16>,
    sample_rate: u32,
    at: Instant,
    generation: u64,
}

/// Bounded queue of recordings to transcribe. `flush` invalidates everything
/// queued so far (stop, new phone) without waiting for the transcriber.
struct RecordingQueue {
    tx: mpsc::Sender<Queued>,
    generation: Arc<AtomicU64>,
    /// Plumed: lets the Réunion page take the recordings (see `push`).
    app: Option<AppHandle>,
}

impl RecordingQueue {
    fn new() -> (Self, mpsc::Receiver<Queued>, Arc<AtomicU64>) {
        let (tx, rx) = mpsc::channel(QUEUE_LEN);
        let generation = Arc::new(AtomicU64::new(0));
        let queue = Self {
            tx,
            generation: generation.clone(),
            app: None,
        };
        (queue, rx, generation)
    }

    /// `false` when the queue is full and the recording was dropped.
    fn push(&self, pcm: Vec<i16>, sample_rate: u32) -> bool {
        if let Some(app) = &self.app {
            let meeting = app.state::<crate::meeting::state::MeetingState>();
            if meeting.takes_phone() {
                meeting.push_phone(super::audio::finalize_buffer(pcm, sample_rate));
                return true;
            }
        }
        let item = Queued {
            pcm,
            sample_rate,
            at: Instant::now(),
            generation: self.generation.load(Ordering::SeqCst),
        };
        self.tx.try_send(item).is_ok()
    }

    fn flush(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
}

/// Whether a transcript is still worth pasting, `delay` after the end of the
/// recording reached the desktop.
fn paste_is_timely(delay: Duration) -> bool {
    delay <= MAX_PASTE_DELAY
}

impl Queued {
    fn is_current(&self, generation: u64, now: Instant) -> bool {
        self.generation == generation && now.duration_since(self.at) <= MAX_QUEUE_AGE
    }
}

/// Transcribes and pastes recordings one at a time, in arrival order.
fn spawn_transcriber(app: AppHandle) -> RecordingQueue {
    let (mut queue, mut rx, generation) = RecordingQueue::new();
    queue.app = Some(app.clone());
    tauri::async_runtime::spawn(async move {
        while let Some(item) = rx.recv().await {
            if !item.is_current(generation.load(Ordering::SeqCst), Instant::now()) {
                info!("Remote mic: dropped a recording that waited too long or was flushed");
                continue;
            }
            let app = app.clone();
            let Queued {
                pcm,
                sample_rate,
                at,
                ..
            } = item;
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let Some(_work) = crate::app_update::quiet::begin_work(&app, "Remote mic") else {
                    return;
                };
                match transcribe_pcm(&app, pcm, sample_rate) {
                    Ok(text) if !text.is_empty() && !paste_is_timely(at.elapsed()) => {
                        // Already in the history (`transcribe_pcm`), just not pasted
                        info!("Remote mic: transcript too late, not pasted");
                        let _ = app.emit(LATE_EVENT, ());
                    }
                    Ok(text) if !text.is_empty() => {
                        if let Err(e) = crate::clipboard::paste(&text, &app) {
                            warn!("Remote mic: paste failed: {}", e);
                        }
                    }
                    Ok(_) => {}
                    // The transcript is never logged, only the failure
                    Err(e) => warn!("Remote mic: {:?}", e),
                }
            })
            .await;
        }
    });
    queue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_grouped_per_inbox_in_order() {
        let out = |via: Via, inbox: &str, n: u8| Outgoing {
            via,
            inbox: inbox.into(),
            frame: Frame::Binary(vec![n]),
        };
        let (l, p) = (Via::Lobby, Via::Private);
        let runs = by_inbox(vec![
            out(l, "a", 1),
            out(l, "a", 2),
            out(l, "b", 3),
            out(l, "a", 4),
            // Same tag, other room: another request
            out(p, "a", 5),
        ]);
        let bin = |n: u8| Frame::Binary(vec![n]);
        let key = |via: Via, inbox: &str| (via, inbox.to_string());
        assert_eq!(
            runs,
            vec![
                (key(l, "a"), vec![bin(1), bin(2)]),
                (key(l, "b"), vec![bin(3)]),
                (key(l, "a"), vec![bin(4)]),
                (key(p, "a"), vec![bin(5)]),
            ]
        );
    }

    #[test]
    fn one_stale_answer_per_batch() {
        use base64::Engine;
        // A well-formed point that is not the key on the QR code
        let point: Vec<u8> = std::iter::once(4).chain([1; 96]).collect();
        let key = base64::engine::general_purpose::STANDARD.encode(point);
        let hellos = ["A", "B", "A", "B"]
            .iter()
            .map(|t| {
                let hello = serde_json::json!({
                    "type": "hello", "key": key, "to": "x", "inbox": t.repeat(22), "proof": "x",
                    "ek": "x",
                });
                Frame::Text(hello.to_string())
            })
            .collect();
        let mut pairing = Pairing::new().unwrap();
        let (queue, _rx, _) = RecordingQueue::new();
        let step = handle_frames(&mut pairing, hellos, &queue).unwrap();
        assert_eq!(step.send.len(), 1);
    }

    #[test]
    fn a_late_transcript_is_not_pasted() {
        assert!(paste_is_timely(Duration::ZERO));
        assert!(paste_is_timely(MAX_PASTE_DELAY));
        assert!(!paste_is_timely(MAX_PASTE_DELAY + Duration::from_millis(1)));
        assert!(!paste_is_timely(MAX_QUEUE_AGE));
        assert!(MAX_PASTE_DELAY < MAX_QUEUE_AGE);
    }

    #[test]
    fn the_queue_is_bounded() {
        let (queue, _rx, _) = RecordingQueue::new();
        for _ in 0..QUEUE_LEN {
            assert!(queue.push(vec![1], 16000));
        }
        assert!(!queue.push(vec![1], 16000));
    }

    #[test]
    fn flushed_or_old_recordings_are_not_current() {
        let (queue, mut rx, generation) = RecordingQueue::new();
        queue.push(vec![1], 16000);
        queue.flush();
        queue.push(vec![2], 16000);
        let now = Instant::now();
        let current = generation.load(Ordering::SeqCst);
        let flushed = rx.try_recv().unwrap();
        assert!(!flushed.is_current(current, now));
        let fresh = rx.try_recv().unwrap();
        assert!(fresh.is_current(current, now));
        let later = now + MAX_QUEUE_AGE + Duration::from_secs(1);
        assert!(!fresh.is_current(current, later));
    }
}

/// The real `serve` loop (lobby, confirmation, private room, page check)
/// against the local relay of `hostile_relay_tests`, with a mock app and a
/// fake phone that only knows the QR link.
#[cfg(test)]
mod serve_tests {
    use super::super::hostile_relay_tests::{relay, Shared};
    use super::super::incoming::test_audio::start;
    use super::super::protocol::test_phone::Phone;
    use super::*;
    use plumed_relay_protocol::page::PAGE;
    use plumed_relay_protocol::{codec, desktop_inbox_path, op, phone_inbox_path};
    use tauri::test::{mock_app, MockRuntime};

    struct Running {
        app: AppHandle<MockRuntime>,
        commands: mpsc::UnboundedSender<Command>,
        recordings: mpsc::Receiver<Queued>,
        served: tokio::task::JoinHandle<Result<(), String>>,
    }

    fn spawn_serve(client: &RelayClient) -> Running {
        let app = mock_app();
        app.manage(RemoteMicState::default());
        let app = app.handle().clone();
        let (commands, mut rx) = mpsc::unbounded_channel();
        let (queue, recordings, _) = RecordingQueue::new();
        let (client, handle) = (client.clone(), app.clone());
        let served = tokio::spawn(async move {
            let ui = Ui { app: &handle };
            serve(&client, &mut rx, &ui, &queue).await
        });
        Running {
            app,
            commands,
            recordings,
            served,
        }
    }

    /// Waits for the UI snapshot to satisfy `ready`.
    async fn snapshot_when(
        app: &AppHandle<MockRuntime>,
        ready: impl Fn(&Snapshot) -> bool,
    ) -> Snapshot {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let s = app.state::<RemoteMicState>().snapshot();
            if ready(&s) {
                return s;
            }
            assert!(Instant::now() < deadline, "UI stuck at {s:?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// What the phone page takes from the QR link: its room and the pairing key.
    fn scan(link: &str) -> (Room, Phone) {
        let (_, fragment) = link.split_once('#').unwrap();
        let mut parts = fragment.splitn(3, '.');
        let room = Room {
            id: parts.next().unwrap().to_string(),
            phone_secret: parts.next().unwrap().to_string(),
            desktop_secret: String::new(),
        };
        (room, Phone::from_link_key(parts.next().unwrap()))
    }

    async fn phone_posts(client: &RelayClient, room: &Room, frames: &[Frame]) {
        let path = desktop_inbox_path(&room.id);
        client
            .send_to(&path, &room.phone_secret, frames)
            .await
            .unwrap();
    }

    /// The first packet the desktop sealed for the phone in `room`.
    async fn phone_receives(client: &RelayClient, room: &Room, phone: &Phone) -> (u8, Vec<u8>) {
        let path = phone_inbox_path(&room.id, &phone.inbox);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            for frame in client.poll_from(&path, &room.phone_secret).await.unwrap() {
                let out = Outgoing {
                    via: Via::Lobby,
                    inbox: phone.inbox.clone(),
                    frame,
                };
                if let Some((_, code, payload)) = phone.open_full(&out) {
                    return (code, payload);
                }
            }
            assert!(Instant::now() < deadline, "nothing for the phone");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    #[tokio::test]
    async fn a_confirmed_phone_moves_to_its_room_and_its_recording_is_queued() {
        let (client, _relay): (RelayClient, Shared) = relay().await;
        let mut run = spawn_serve(&client);
        let waiting = snapshot_when(&run.app, |s| s.status == Status::Waiting).await;
        assert!(waiting.qr.is_some());
        // The interface names the relay in use, which the QR link points to.
        let relay = waiting.relay.clone().unwrap();
        assert_eq!(relay, client.origin());
        assert!(waiting.link.as_deref().unwrap().starts_with(&relay));
        let (lobby, mut phone) = scan(&waiting.link.unwrap());

        phone_posts(&client, &lobby, &[phone.hello()]).await;
        let verify = snapshot_when(&run.app, |s| s.status == Status::Verify).await;
        // Nothing reaches the phone before the user clicks
        let path = phone_inbox_path(&lobby.id, &phone.inbox);
        assert!(client
            .poll_from(&path, &lobby.phone_secret)
            .await
            .unwrap()
            .is_empty());
        run.commands
            .send(Command::Confirm {
                fingerprint: verify.fingerprint.unwrap(),
                accepted: true,
            })
            .unwrap();

        let (code, link) = phone_receives(&client, &lobby, &phone).await;
        assert_eq!(code, op::BOUND);
        let link = String::from_utf8(link).unwrap();
        let (id, secret) = link.split_once('.').unwrap();
        assert_ne!(id, lobby.id);
        let private = Room {
            id: id.to_string(),
            phone_secret: secret.to_string(),
            desktop_secret: String::new(),
        };
        snapshot_when(&run.app, |s| s.status == Status::Connected).await;

        let frames = [
            phone.op(op::START, &start(16000, codec::PCM)),
            phone.op(op::AUDIO, &[1, 0, 2, 0, 3, 0]),
            phone.op(op::END, &[]),
        ];
        phone_posts(&client, &private, &frames).await;
        let queued = tokio::time::timeout(Duration::from_secs(10), run.recordings.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!((queued.pcm, queued.sample_rate), (vec![1, 2, 3], 16000));

        run.commands
            .send(Command::Stop(StopReason::Disconnect))
            .unwrap();
        assert_eq!(run.served.await.unwrap(), Ok(()));
    }

    #[tokio::test]
    async fn a_failed_room_creation_is_retried() {
        let (client, relay) = relay().await;
        relay.lock().unwrap().failing_rooms = MAX_OPEN_FAILURES - 1;
        let run = spawn_serve(&client);
        let waiting = snapshot_when(&run.app, |s| s.status == Status::Waiting).await;
        assert!(waiting.qr.is_some());
        run.commands
            .send(Command::Stop(StopReason::Disconnect))
            .unwrap();
        assert_eq!(run.served.await.unwrap(), Ok(()));
    }

    #[tokio::test]
    async fn a_relay_failing_every_room_creation_ends_the_session() {
        let (client, relay) = relay().await;
        relay.lock().unwrap().failing_rooms = MAX_OPEN_FAILURES;
        let run = spawn_serve(&client);
        let error = run.served.await.unwrap().unwrap_err();
        assert!(error.contains("502"), "{error}");
        assert_eq!(relay.lock().unwrap().failing_rooms, 0);
    }

    #[tokio::test]
    async fn a_refused_phone_is_denied_and_gets_no_room() {
        let (client, _relay) = relay().await;
        let run = spawn_serve(&client);
        let waiting = snapshot_when(&run.app, |s| s.status == Status::Waiting).await;
        let (lobby, phone) = scan(&waiting.link.unwrap());
        phone_posts(&client, &lobby, &[phone.hello()]).await;
        let verify = snapshot_when(&run.app, |s| s.status == Status::Verify).await;
        run.commands
            .send(Command::Confirm {
                fingerprint: verify.fingerprint.unwrap(),
                accepted: false,
            })
            .unwrap();
        // DENIED instead of BOUND: the phone learns no private room
        assert_eq!(phone_receives(&client, &lobby, &phone).await.0, op::DENIED);
        snapshot_when(&run.app, |s| s.status == Status::Waiting).await;
        run.commands
            .send(Command::Stop(StopReason::Disconnect))
            .unwrap();
        assert_eq!(run.served.await.unwrap(), Ok(()));
    }

    #[tokio::test]
    async fn a_tampered_phone_page_warns_and_keeps_the_qr_code() {
        let (client, relay) = relay().await;
        relay.lock().unwrap().page = Some((PAGE[0].path, b"<script>leak()</script>".to_vec()));
        let run = spawn_serve(&client);
        // The check runs 2 to 9 s after the QR code appears, past the 10 s
        // of `snapshot_when` on a slow machine
        snapshot_when(&run.app, |s| s.status == Status::Waiting).await;
        let warned = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let s = run.app.state::<RemoteMicState>().snapshot();
                if s.warning.is_some() {
                    return s;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(warned.warning, Some(ClientError::PageTampered.to_string()));
        assert_eq!(warned.status, Status::Waiting);
        assert!(warned.qr.is_some());
        assert!(!run.served.is_finished());
        run.commands
            .send(Command::Stop(StopReason::Disconnect))
            .unwrap();
        assert_eq!(run.served.await.unwrap(), Ok(()));
    }
}
