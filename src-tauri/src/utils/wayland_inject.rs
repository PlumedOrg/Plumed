//! Bypass Wayland's cross-client injection ban via a long-lived
//! /dev/uinput virtual keyboard. Needs the uinput kernel module and
//! write access via packaging/linux/60-plumed-uinput.rules (installed by
//! the command the app shows when this device cannot be opened).

use crate::utils::wayland_xkb::types::{CharStrokes, KeyMapping};
use input_linux::sys::{input_event, timeval, EV_MSC, MSC_SCAN};
use input_linux::{
    EventKind, EventTime, InputId, Key, KeyEvent, KeyState, LedKind, MiscKind, RelativeAxis,
    SynchronizeEvent, UInputHandle,
};
use log::{debug, warn};
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEVICE_NAME: &[u8] = b"Plumed virtual keyboard";
const DEVICE_BUS: u16 = 0x03;
const DEVICE_VENDOR: u16 = 0x2333;
const DEVICE_PRODUCT: u16 = 0x6666;
const DEVICE_VERSION: u16 = 0x5b25;

// Wait for the kernel to enumerate the device after UI_DEV_CREATE.
const ENUMERATION_DELAY: Duration = Duration::from_millis(500);

const INTER_KEY_DELAY: Duration = Duration::from_millis(16);

// Below this hold, repeated keys (notably space and doubled letters)
// are intermittently dropped on some Wayland compositors.
const CHORD_HOLD_DELAY: Duration = Duration::from_millis(16);

// Space needs a longer hold than CHORD_HOLD_DELAY to land reliably
// when typed frequently across word boundaries.
const SPACE_HOLD_DELAY: Duration = Duration::from_millis(24);

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WaylandInjectErrorKind {
    Init,
    Write,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct WaylandInjectState {
    pub available: bool,
    pub last_error: Option<String>,
    pub last_error_kind: Option<WaylandInjectErrorKind>,
}

#[derive(Default)]
struct DeviceSlot {
    handle: Option<UInputHandle<File>>,
    last_error: Option<String>,
    last_error_kind: Option<WaylandInjectErrorKind>,
}

impl DeviceSlot {
    fn state(&self) -> WaylandInjectState {
        WaylandInjectState {
            available: self.handle.is_some(),
            last_error: self.last_error.clone(),
            last_error_kind: self.last_error_kind,
        }
    }
}

static DEVICE: OnceLock<Mutex<DeviceSlot>> = OnceLock::new();
// Serializes device creation without holding the state lock during the
// 500 ms kernel enumeration delay. State queries and paste retries can
// therefore observe the last result while another attempt is running.
static INIT_LOCK: Mutex<()> = Mutex::new(());
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

fn device_slot() -> &'static Mutex<DeviceSlot> {
    DEVICE.get_or_init(|| Mutex::new(DeviceSlot::default()))
}

fn init_error(error: std::io::Error) -> String {
    format!(
        "failed to open /dev/uinput: {}, the `TAG+=\"uaccess\"` udev rule \
         (packaging/linux/60-plumed-uinput.rules) is probably not installed",
        error
    )
}

fn init_slot(
    slot: &Mutex<DeviceSlot>,
    init_lock: &Mutex<()>,
    shutting_down: &AtomicBool,
    build: impl FnOnce() -> std::io::Result<UInputHandle<File>>,
) -> Result<(), String> {
    let _initializing = init_lock
        .lock()
        .map_err(|e| format!("uinput init mutex poisoned: {}", e))?;
    if shutting_down.load(Ordering::SeqCst) {
        return Err("wayland_inject: shutting down".to_string());
    }
    {
        let guard = slot
            .lock()
            .map_err(|e| format!("uinput mutex poisoned: {}", e))?;
        if guard.handle.is_some() {
            debug!("wayland_inject: already initialised");
            return Ok(());
        }
    }

    // Do not hold the state lock while opening and enumerating the device.
    let result = build();
    let mut guard = slot
        .lock()
        .map_err(|e| format!("uinput mutex poisoned: {}", e))?;
    match result {
        Ok(handle) => {
            debug!("wayland_inject: /dev/uinput virtual keyboard ready");
            guard.handle = Some(handle);
            guard.last_error = None;
            guard.last_error_kind = None;
            Ok(())
        }
        Err(error) => {
            let message = init_error(error);
            guard.last_error = Some(message.clone());
            guard.last_error_kind = Some(WaylandInjectErrorKind::Init);
            Err(message)
        }
    }
}

fn now_timeval() -> timeval {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    timeval {
        tv_sec: since_epoch.as_secs() as i64,
        tv_usec: since_epoch.subsec_micros() as i64,
    }
}

// Scancode mirrors a real USB keyboard so apps relying on `MSC_SCAN`
// for remap logic keep working. The kernel itself does not require it.
fn key_frame(key: Key, pressed: bool) -> [input_event; 3] {
    let tv = now_timeval();
    let time = EventTime::from_timeval(tv);
    let scan = input_event {
        time: tv,
        type_: EV_MSC as u16,
        code: MSC_SCAN as u16,
        value: 0x70000 | (key as u16 as i32),
    };
    let ev = KeyEvent::new(
        time,
        key,
        if pressed {
            KeyState::PRESSED
        } else {
            KeyState::RELEASED
        },
    );
    let sync = SynchronizeEvent::report(time);
    [scan, *ev.as_ref(), *sync.as_ref()]
}

fn build_device() -> std::io::Result<UInputHandle<File>> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/uinput")?;
    let handle = UInputHandle::new(file);

    handle.set_evbit(EventKind::Key)?;
    handle.set_evbit(EventKind::Synchronize)?;
    handle.set_evbit(EventKind::Relative)?;
    for axis in [
        RelativeAxis::X,
        RelativeAxis::Y,
        RelativeAxis::Wheel,
        RelativeAxis::HorizontalWheel,
    ] {
        handle.set_relbit(axis)?;
    }
    handle.set_evbit(EventKind::Misc)?;
    handle.set_mscbit(MiscKind::Scancode)?;
    handle.set_evbit(EventKind::Led)?;
    for led in [LedKind::NumLock, LedKind::CapsLock, LedKind::ScrollLock] {
        handle.set_ledbit(led)?;
    }
    for code in 1u16..=0x2ff {
        if let Ok(key) = Key::from_code(code) {
            let _ = handle.set_keybit(key);
        }
    }

    let id = InputId {
        bustype: DEVICE_BUS,
        vendor: DEVICE_VENDOR,
        product: DEVICE_PRODUCT,
        version: DEVICE_VERSION,
    };
    handle.create(&id, DEVICE_NAME, 0, &[])?;

    std::thread::sleep(ENUMERATION_DELAY);

    Ok(handle)
}

pub fn init() -> Result<(), String> {
    init_slot(device_slot(), &INIT_LOCK, &SHUTTING_DOWN, build_device)
}

// Rehydrates a failure that happened before the frontend listener mounted.
// `None` means initialization has not started, or this is not a Wayland session
// (the command adds the session check). A pending first attempt has no error yet.
pub fn current_state() -> Option<WaylandInjectState> {
    let guard = DEVICE.get()?.lock().ok()?;
    Some(guard.state())
}

fn with_device<F>(op: &str, f: F) -> Result<(), String>
where
    F: FnOnce(&UInputHandle<File>) -> std::io::Result<()>,
{
    // A missing device is retried on every paste: installing the udev rule or
    // loading the kernel module must not require restarting Plumed.
    init()?;
    let guard = device_slot()
        .lock()
        .map_err(|e| format!("uinput mutex poisoned: {}", e))?;
    let handle = guard
        .handle
        .as_ref()
        .ok_or_else(|| "wayland_inject: no uinput device (init failed)".to_string())?;

    f(handle).map_err(|e| format!("{}: {}", op, e))
}

// Holds the DEVICE mutex during ~80 ms of sleeps. Safe because every
// paste site runs on the single audio thread; revisit if paste ever
// becomes concurrent.
fn press_chord(handle: &UInputHandle<File>, keys: &[Key]) -> std::io::Result<()> {
    for key in keys {
        handle.write(&key_frame(*key, true))?;
        std::thread::sleep(INTER_KEY_DELAY);
    }
    std::thread::sleep(CHORD_HOLD_DELAY);
    for key in keys.iter().rev() {
        handle.write(&key_frame(*key, false))?;
        std::thread::sleep(INTER_KEY_DELAY);
    }
    Ok(())
}

pub fn paste(shift: bool) -> Result<(), String> {
    let keys: &[Key] = if shift {
        &[Key::LeftCtrl, Key::LeftShift, Key::V]
    } else {
        &[Key::LeftCtrl, Key::V]
    };
    with_device("paste", |h| press_chord(h, keys))
}

#[derive(Debug)]
pub enum TypeTextError {
    DeviceUnavailable,
    IoError(String),
}

impl std::fmt::Display for TypeTextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypeTextError::DeviceUnavailable => write!(f, "uinput device unavailable"),
            TypeTextError::IoError(msg) => write!(f, "uinput IO error: {}", msg),
        }
    }
}

// A single write plus the pause that has to follow it.
type KeyStep = (Key, bool, Duration);

// Chars the layout cannot produce, and mappings whose keycode is not a
// valid evdev key, are skipped instead of aborting the whole text:
// Direct mode has no clipboard fallback to catch an error.
pub fn type_text(text: &str) -> Result<(), TypeTextError> {
    if text.is_empty() {
        return Ok(());
    }

    // Direct typing gets the same retry as Ctrl+V after a udev fix.
    init().map_err(TypeTextError::IoError)?;
    let guard = device_slot()
        .lock()
        .map_err(|_| TypeTextError::DeviceUnavailable)?;
    let handle = guard
        .handle
        .as_ref()
        .ok_or(TypeTextError::DeviceUnavailable)?;

    let mut skipped = 0usize;
    for c in text.chars() {
        match crate::utils::wayland_xkb::lookup(c).and_then(stroke_steps) {
            Some(steps) => {
                if let Err(e) = write_steps(handle, &steps) {
                    release_modifiers(handle);
                    return Err(e);
                }
            }
            None => skipped += 1,
        }
    }
    if skipped > 0 {
        debug!(
            "wayland_inject: {} char(s) skipped (not typable in the active layout or invalid evdev keycode)",
            skipped
        );
    }
    Ok(())
}

// A write dying mid-sequence would otherwise leave Shift or AltGr held
// down on the virtual device, shifting everything the user types next.
fn release_modifiers(handle: &UInputHandle<File>) {
    for key in [Key::LeftShift, Key::RightAlt] {
        let _ = handle.write(&key_frame(key, false));
    }
}

fn stroke_steps(strokes: CharStrokes) -> Option<Vec<KeyStep>> {
    match strokes {
        CharStrokes::Direct(mapping) => key_steps(mapping),
        CharStrokes::DeadKey { dead, base } => {
            let mut steps = key_steps(dead)?;
            steps.extend(key_steps(base)?);
            Some(steps)
        }
    }
}

// `None` when the keycode is outside the evdev key range, the caller
// then skips the char.
fn key_steps(mapping: KeyMapping) -> Option<Vec<KeyStep>> {
    let key = Key::from_code(mapping.evdev_keycode).ok()?;
    let hold = if key == Key::Space {
        SPACE_HOLD_DELAY
    } else {
        CHORD_HOLD_DELAY
    };

    let mut steps: Vec<KeyStep> = Vec::with_capacity(6);
    if mapping.needs_shift {
        steps.push((Key::LeftShift, true, INTER_KEY_DELAY));
    }
    if mapping.needs_altgr {
        steps.push((Key::RightAlt, true, INTER_KEY_DELAY));
    }
    steps.push((key, true, hold));
    steps.push((key, false, INTER_KEY_DELAY));
    if mapping.needs_altgr {
        steps.push((Key::RightAlt, false, INTER_KEY_DELAY));
    }
    if mapping.needs_shift {
        steps.push((Key::LeftShift, false, INTER_KEY_DELAY));
    }
    Some(steps)
}

fn write_steps(handle: &UInputHandle<File>, steps: &[KeyStep]) -> Result<(), TypeTextError> {
    for &(key, pressed, delay) in steps {
        handle.write(&key_frame(key, pressed)).map_err(io_err)?;
        std::thread::sleep(delay);
    }
    Ok(())
}

fn io_err(e: std::io::Error) -> TypeTextError {
    TypeTextError::IoError(e.to_string())
}

fn destroy_handle(guard: &mut DeviceSlot, context: &str) {
    if let Some(handle) = guard.handle.take() {
        if let Err(e) = handle.dev_destroy() {
            warn!("wayland_inject {}: dev_destroy failed: {}", context, e);
        } else {
            debug!("wayland_inject: virtual keyboard destroyed ({})", context);
        }
    }
}

fn mark_slot_unavailable(slot: &Mutex<DeviceSlot>, message: String) -> WaylandInjectState {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    let kind = if guard.handle.is_some() {
        WaylandInjectErrorKind::Write
    } else {
        WaylandInjectErrorKind::Init
    };
    guard.last_error = Some(message);
    guard.last_error_kind = Some(kind);
    destroy_handle(&mut guard, "after inject failure");
    guard.state()
}

/// Records an actual injection failure and destroys the current handle so the
/// next paste builds a fresh device instead of reusing a dead one.
pub fn mark_unavailable(message: String) -> WaylandInjectState {
    mark_slot_unavailable(device_slot(), message)
}

fn shutdown_slot(
    slot: Option<&Mutex<DeviceSlot>>,
    init_lock: &Mutex<()>,
    shutting_down: &AtomicBool,
) {
    // Set the flag before waiting for INIT_LOCK. An init that acquires the lock
    // afterwards sees it and returns without building; one already building
    // finishes before this function destroys the handle.
    shutting_down.store(true, Ordering::SeqCst);
    let Ok(_initializing) = init_lock.lock() else {
        return;
    };
    let Some(cell) = slot else {
        return;
    };
    let Ok(mut guard) = cell.lock() else {
        return;
    };
    destroy_handle(&mut guard, "shutdown");
}

// Called from Tauri's `RunEvent::Exit` so `UI_DEV_DESTROY` fires
// promptly instead of waiting for the OS to reap the fds. Idempotent.
pub fn shutdown() {
    shutdown_slot(DEVICE.get(), &INIT_LOCK, &SHUTTING_DOWN);
}

#[cfg(test)]
mod tests {
    /// Only the active local session user may inject keys: no group grant.
    #[test]
    fn uinput_rule_grants_the_active_session_user_only() {
        let rules: Vec<&str> = include_str!("../../../packaging/linux/60-plumed-uinput.rules")
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
            .collect();
        assert_eq!(rules.len(), 1);
        assert!(rules[0].contains("TAG+=\"uaccess\""));
        assert!(rules[0].contains("MODE=\"0660\""));
        assert!(!rules[0].contains("GROUP="));
    }

    use super::*;
    use std::cell::Cell;

    fn fake_handle() -> UInputHandle<File> {
        // Store a handle without requiring access to /dev/uinput. Tests that
        // destroy it accept the expected ioctl error from /dev/null.
        UInputHandle::new(File::open("/dev/null").expect("open /dev/null"))
    }

    #[test]
    fn failed_init_is_recorded_and_retried_without_rebuilding_a_ready_device() {
        let slot = Mutex::new(DeviceSlot::default());
        let init_lock = Mutex::new(());
        let shutting_down = AtomicBool::new(false);
        let attempts = Cell::new(0);

        let first = init_slot(&slot, &init_lock, &shutting_down, || {
            attempts.set(attempts.get() + 1);
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "denied",
            ))
        });
        assert!(first.unwrap_err().contains("denied"));
        let failed = slot.lock().unwrap().state();
        assert!(!failed.available);
        assert!(failed
            .last_error
            .as_deref()
            .unwrap()
            .contains("TAG+=\"uaccess\""));
        assert_eq!(failed.last_error_kind, Some(WaylandInjectErrorKind::Init));

        let second = init_slot(&slot, &init_lock, &shutting_down, || {
            attempts.set(attempts.get() + 1);
            Ok(fake_handle())
        });
        assert!(second.is_ok());
        let ready = slot.lock().unwrap().state();
        assert!(ready.available);
        assert_eq!(ready.last_error, None);
        assert_eq!(ready.last_error_kind, None);
        assert_eq!(attempts.get(), 2);

        let third = init_slot(
            &slot,
            &init_lock,
            &shutting_down,
            || -> std::io::Result<UInputHandle<File>> {
                panic!("a ready device must not be rebuilt")
            },
        );
        assert!(third.is_ok());
        assert_eq!(attempts.get(), 2);
    }

    #[test]
    fn inject_failure_destroys_the_handle_and_the_next_init_rebuilds_it() {
        let slot = Mutex::new(DeviceSlot {
            handle: Some(fake_handle()),
            last_error: None,
            last_error_kind: None,
        });
        let failed = mark_slot_unavailable(&slot, "write failed".to_string());

        assert!(!failed.available);
        assert_eq!(failed.last_error.as_deref(), Some("write failed"));
        assert_eq!(failed.last_error_kind, Some(WaylandInjectErrorKind::Write));
        let wire = serde_json::to_value(&failed).unwrap();
        assert_eq!(wire["last_error_kind"], "write");

        let init_lock = Mutex::new(());
        let shutting_down = AtomicBool::new(false);
        let attempts = Cell::new(0);
        let retry = init_slot(&slot, &init_lock, &shutting_down, || {
            attempts.set(attempts.get() + 1);
            Ok(fake_handle())
        });
        assert!(retry.is_ok());
        assert_eq!(attempts.get(), 1);
        let ready = slot.lock().unwrap().state();
        assert!(ready.available);
        assert_eq!(ready.last_error, None);
        assert_eq!(ready.last_error_kind, None);
    }

    #[test]
    fn shutdown_flag_stops_an_init_waiting_for_the_lock() {
        let slot = Mutex::new(DeviceSlot::default());
        let init_lock = Mutex::new(());
        let shutting_down = AtomicBool::new(false);
        let attempts = std::sync::atomic::AtomicUsize::new(0);
        let guard = init_lock.lock().unwrap();

        std::thread::scope(|scope| {
            let init_thread = scope.spawn(|| {
                init_slot(&slot, &init_lock, &shutting_down, || {
                    attempts.fetch_add(1, Ordering::SeqCst);
                    Ok(fake_handle())
                })
            });
            let shutdown_thread = scope.spawn(|| {
                shutdown_slot(Some(&slot), &init_lock, &shutting_down);
            });

            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !shutting_down.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
            let flag_set = shutting_down.load(Ordering::SeqCst);
            drop(guard);
            assert!(flag_set, "shutdown did not set its flag before locking");

            let result = init_thread.join().unwrap();
            shutdown_thread.join().unwrap();
            assert!(result.unwrap_err().contains("shutting down"));
        });

        assert_eq!(attempts.load(Ordering::SeqCst), 0);
        assert!(!slot.lock().unwrap().state().available);
    }

    #[test]
    fn key_frame_carries_scancode_key_and_sync() {
        let frame = key_frame(Key::V, true);
        assert_eq!(frame.len(), 3);

        // [0] MSC_SCAN scancode, value = 0x70000 | keycode
        assert_eq!(frame[0].type_, EV_MSC as u16);
        assert_eq!(frame[0].code, MSC_SCAN as u16);
        assert_eq!(frame[0].value, 0x70000 | Key::V as u16 as i32);

        // [1] EV_KEY press for V. `input_linux::KeyEvent` serialises
        // as type=EV_KEY, code=<keycode>, value=1 for pressed.
        assert_eq!(frame[1].type_, EventKind::Key as u16);
        assert_eq!(frame[1].code, Key::V as u16);
        assert_eq!(frame[1].value, 1);

        // [2] SYN_REPORT terminator so the kernel flushes the batch.
        assert_eq!(frame[2].type_, EventKind::Synchronize as u16);
    }

    #[test]
    fn key_frame_release_has_value_zero() {
        let frame = key_frame(Key::V, false);
        assert_eq!(frame[1].value, 0);
    }

    fn mapping(evdev_keycode: u16, needs_shift: bool, needs_altgr: bool) -> KeyMapping {
        KeyMapping {
            evdev_keycode,
            needs_shift,
            needs_altgr,
        }
    }

    fn keys(steps: &[KeyStep]) -> Vec<(Key, bool)> {
        steps.iter().map(|&(k, pressed, _)| (k, pressed)).collect()
    }

    #[test]
    fn plain_char_presses_and_releases_a_single_key() {
        let steps = key_steps(mapping(Key::A as u16, false, false)).unwrap();
        assert_eq!(keys(&steps), vec![(Key::A, true), (Key::A, false)]);
    }

    #[test]
    fn shift_wraps_the_key_press() {
        let steps = key_steps(mapping(Key::A as u16, true, false)).unwrap();
        assert_eq!(
            keys(&steps),
            vec![
                (Key::LeftShift, true),
                (Key::A, true),
                (Key::A, false),
                (Key::LeftShift, false),
            ]
        );
    }

    #[test]
    fn altgr_chord_wraps_the_key_press_with_right_alt() {
        let steps = key_steps(mapping(Key::E as u16, false, true)).unwrap();
        assert_eq!(
            keys(&steps),
            vec![
                (Key::RightAlt, true),
                (Key::E, true),
                (Key::E, false),
                (Key::RightAlt, false),
            ]
        );
    }

    #[test]
    fn shift_altgr_chord_releases_modifiers_in_reverse_order() {
        let steps = key_steps(mapping(Key::E as u16, true, true)).unwrap();
        assert_eq!(
            keys(&steps),
            vec![
                (Key::LeftShift, true),
                (Key::RightAlt, true),
                (Key::E, true),
                (Key::E, false),
                (Key::RightAlt, false),
                (Key::LeftShift, false),
            ]
        );
    }

    #[test]
    fn dead_key_sequence_is_two_key_presses() {
        let strokes = CharStrokes::DeadKey {
            dead: mapping(Key::LeftBrace as u16, false, false),
            base: mapping(Key::E as u16, false, false),
        };
        let steps = stroke_steps(strokes).unwrap();
        assert_eq!(
            keys(&steps),
            vec![
                (Key::LeftBrace, true),
                (Key::LeftBrace, false),
                (Key::E, true),
                (Key::E, false),
            ]
        );
    }

    #[test]
    fn dead_key_sequence_keeps_each_half_own_modifiers() {
        let strokes = CharStrokes::DeadKey {
            dead: mapping(Key::LeftBrace as u16, false, true),
            base: mapping(Key::E as u16, true, false),
        };
        let steps = stroke_steps(strokes).unwrap();
        assert_eq!(
            keys(&steps),
            vec![
                (Key::RightAlt, true),
                (Key::LeftBrace, true),
                (Key::LeftBrace, false),
                (Key::RightAlt, false),
                (Key::LeftShift, true),
                (Key::E, true),
                (Key::E, false),
                (Key::LeftShift, false),
            ]
        );
    }

    #[test]
    fn space_gets_the_longer_hold() {
        let steps = key_steps(mapping(Key::Space as u16, false, false)).unwrap();
        assert_eq!(steps[0].2, SPACE_HOLD_DELAY);
        let steps = key_steps(mapping(Key::A as u16, false, false)).unwrap();
        assert_eq!(steps[0].2, CHORD_HOLD_DELAY);
    }

    #[test]
    fn invalid_keycode_yields_no_steps_so_the_char_is_skipped() {
        assert!(key_steps(mapping(u16::MAX, false, false)).is_none());
        assert!(stroke_steps(CharStrokes::Direct(mapping(u16::MAX, false, false))).is_none());
    }

    #[test]
    fn dead_key_sequence_is_skipped_whole_when_one_half_is_invalid() {
        let strokes = CharStrokes::DeadKey {
            dead: mapping(Key::LeftBrace as u16, false, false),
            base: mapping(u16::MAX, false, false),
        };
        assert!(stroke_steps(strokes).is_none());
    }
}
