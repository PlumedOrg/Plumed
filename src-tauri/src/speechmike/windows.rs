// Windows HID access to the Philips SpeechMike Premium Air (SMP3700).
// Ported from the Centre Hospitalier de Vauclaire fork of Murmure
// (https://github.com/dev-vauclaire/murmure-hospital, AGPL-3.0), without its
// diagnostic mode. Only read-only queries are sent to the device: its device
// code and its event mode, never a command that changes its configuration.

use std::ffi::{CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};

use super::protocol::{self, ButtonTracker, ButtonUpdate};

const SCAN_INTERVAL: Duration = Duration::from_secs(1);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
const READ_POLL: Duration = Duration::from_millis(100);
const QUERY_TIMEOUT: Duration = Duration::from_secs(1);
const REPORT_BUFFER_SIZE: usize = 256;
/// Device code answered by the SpeechMike Premium Air.
const SUPPORTED_DEVICE_CODE: u16 = 3700;
/// Event mode 0 is the HID mode whose button reports we decode. Dragon or
/// SpeechExec may switch the device to another mode.
const SUPPORTED_EVENT_MODE: u8 = 0;

struct Connection {
    path: CString,
    device: HidDevice,
    buttons: ButtonTracker,
    pending_baseline: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Waiting,
    MultipleCandidates,
    EnumerationFailed,
    OpenFailed,
    IdentificationFailed,
    DifferentModel(u16),
    ModeReadFailed,
    DifferentMode(u8),
    Connected,
    Disconnected,
}

pub(super) enum Event {
    Status(Status),
    Buttons(ButtonUpdate),
    Tick,
}

/// Watches for the device until `stop` is set, reporting through `on_event`.
pub(super) fn run_service(
    stop: &AtomicBool,
    mut on_event: impl FnMut(Event),
) -> Result<(), String> {
    let mut api =
        HidApi::new().map_err(|e| format!("cannot initialize Windows HID access: {e}"))?;
    let mut next_scan = Instant::now();
    let mut retry_at = Instant::now();
    let mut connection: Option<Connection> = None;
    let mut status = None;

    while !stopped(stop) {
        on_event(Event::Tick);
        let now = Instant::now();
        if now >= next_scan {
            next_scan = now + SCAN_INTERVAL;
            match api.refresh_devices() {
                Ok(()) => {
                    let paths = candidate_paths(&api);
                    let disconnected = connection
                        .as_ref()
                        .is_some_and(|active| !paths.contains(&active.path));
                    if disconnected {
                        connection = None;
                        retry_at = now;
                        notify(&mut status, Status::Disconnected, &mut on_event);
                    }
                    match paths.as_slice() {
                        [] => {
                            connection = None;
                            notify(&mut status, Status::Waiting, &mut on_event);
                        }
                        [path] if connection.is_none() && now >= retry_at => {
                            retry_at = now + RETRY_INTERVAL;
                            match connect(&api, path, stop) {
                                Ok(active) => {
                                    connection = Some(active);
                                    notify(&mut status, Status::Connected, &mut on_event);
                                }
                                Err(problem) => notify(&mut status, problem, &mut on_event),
                            }
                        }
                        [_] if connection.is_some() => {
                            let recovering = status != Some(Status::Connected);
                            notify(&mut status, Status::Connected, &mut on_event);
                            if recovering {
                                // A transient enumeration failure suspends control:
                                // re-establish the current baseline before new edges.
                                if let Some(snapshot) = connection
                                    .as_ref()
                                    .and_then(|active| active.buttons.snapshot())
                                {
                                    on_event(Event::Buttons(snapshot));
                                }
                            }
                        }
                        [_] => {}
                        _ => {
                            // Picking one of several devices at random would be confusing.
                            connection = None;
                            notify(&mut status, Status::MultipleCandidates, &mut on_event);
                        }
                    }
                }
                Err(_) => notify(&mut status, Status::EnumerationFailed, &mut on_event),
            }
        }
        if stopped(stop) {
            break;
        }

        let read_failed = match connection.as_mut() {
            Some(active) => match read_buttons(active) {
                Ok(Some(update)) => {
                    on_event(Event::Buttons(update));
                    false
                }
                Ok(None) => false,
                Err(()) => true,
            },
            None => {
                thread::sleep(READ_POLL);
                false
            }
        };
        if read_failed {
            connection = None;
            retry_at = Instant::now() + RETRY_INTERVAL;
            next_scan = Instant::now();
            notify(&mut status, Status::Disconnected, &mut on_event);
        }
    }
    if connection.is_some() {
        notify(&mut status, Status::Disconnected, &mut on_event);
    }
    Ok(())
}

fn candidate_paths(api: &HidApi) -> Vec<CString> {
    let mut paths: Vec<_> = api
        .device_list()
        .filter(|device| {
            device.vendor_id() == protocol::VENDOR_ID
                && device.product_id() == protocol::PRODUCT_ID
                && device.usage_page() == protocol::USAGE_PAGE
                && device.usage() == protocol::USAGE
        })
        .map(|device| device.path().to_owned())
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

fn connect(api: &HidApi, path: &CStr, stop: &AtomicBool) -> Result<Connection, Status> {
    let device = api.open_path(path).map_err(|_| Status::OpenFailed)?;
    let mut baseline = None;

    let identity = query(&device, protocol::DEVICE_CODE_COMMAND, stop, &mut baseline)
        .map_err(|()| Status::IdentificationFailed)?;
    let code = protocol::device_code(&identity).map_err(|_| Status::IdentificationFailed)?;
    if code != SUPPORTED_DEVICE_CODE {
        return Err(Status::DifferentModel(code));
    }

    let reply = query(&device, protocol::EVENT_MODE_COMMAND, stop, &mut baseline)
        .map_err(|()| Status::ModeReadFailed)?;
    let mode = protocol::event_mode(&reply).map_err(|_| Status::ModeReadFailed)?;
    if mode != SUPPORTED_EVENT_MODE {
        return Err(Status::DifferentMode(mode));
    }

    Ok(Connection {
        path: path.to_owned(),
        device,
        buttons: ButtonTracker::default(),
        pending_baseline: baseline,
    })
}

/// Sends a read-only query and waits for its answer. Button reports seen
/// meanwhile only update `baseline`: presses made before the device is ready
/// are never replayed.
fn query(
    device: &HidDevice,
    command: u8,
    stop: &AtomicBool,
    baseline: &mut Option<u16>,
) -> Result<Vec<u8>, ()> {
    let until = Instant::now() + QUERY_TIMEOUT;
    // HIDAPI needs the zero report id for writes but strips it from reads.
    device.write(&[0, command]).map_err(|_| ())?;
    let mut buffer = [0; REPORT_BUFFER_SIZE];
    while !stopped(stop) && Instant::now() < until {
        let wait = until
            .saturating_duration_since(Instant::now())
            .min(READ_POLL);
        let size = device
            .read_timeout(&mut buffer, timeout_ms(wait))
            .map_err(|_| ())?;
        if size == 0 {
            continue;
        }
        let report = &buffer[..size];
        if report[0] == command {
            return Ok(report.to_vec());
        }
        if report[0] == protocol::BUTTONS_COMMAND {
            // A malformed update may hide a press or a release, so an older
            // state is no longer a safe baseline then.
            *baseline = protocol::button_mask(report).ok();
        }
    }
    Err(())
}

fn read_buttons(active: &mut Connection) -> Result<Option<ButtonUpdate>, ()> {
    if let Some(mask) = active.pending_baseline.take() {
        // Publish only the last state seen during the handshake, as a baseline.
        return Ok(Some(active.buttons.update(mask)));
    }
    let mut buffer = [0; REPORT_BUFFER_SIZE];
    let size = active
        .device
        .read_timeout(&mut buffer, timeout_ms(READ_POLL))
        .map_err(|_| ())?;
    if size == 0 {
        return Ok(None);
    }
    let report = &buffer[..size];
    match protocol::button_mask(report) {
        Ok(mask) => match active.buttons.update(mask) {
            ButtonUpdate::Changes(changes) if changes.is_empty() => Ok(None),
            update => Ok(Some(update)),
        },
        // A malformed button report could hide a release: drop the connection
        // so the recording it may own is cancelled.
        Err(_) if report[0] == protocol::BUTTONS_COMMAND => Err(()),
        // Other reports are not ours to interpret.
        Err(_) => Ok(None),
    }
}

fn stopped(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Acquire)
}

fn timeout_ms(wait: Duration) -> i32 {
    i32::try_from(wait.as_millis()).unwrap_or(i32::MAX).max(1)
}

fn notify(previous: &mut Option<Status>, next: Status, on_event: &mut impl FnMut(Event)) {
    if *previous == Some(next) {
        return;
    }
    *previous = Some(next);
    on_event(Event::Status(next));
}
