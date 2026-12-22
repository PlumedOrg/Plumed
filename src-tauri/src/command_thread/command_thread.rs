//! Plumed fork: every Tauri command runs off the main thread.
//!
//! Tauri runs a command written without `async` on the main thread, the one
//! drawing every window on every OS, so a slow one (a `pactl` or WASAPI device
//! listing, a file read, a lock held by a dictation) froze the whole interface
//! until it returned. `off_main_thread` wraps the generated invoke handler so
//! each call runs on one dedicated thread instead, in arrival order, one at a
//! time: commands keep the ordering and mutual exclusion they had on the main
//! thread (a settings setter still reads and writes the file without another
//! setter in between), while windows, tabs and dialogs stay responsive.
//!
//! A command needing the main thread (AppKit, GTK) must go through
//! `AppHandle::run_on_main_thread`, as the overlay code already does.

use log::{error, warn};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::ipc::Invoke;
use tauri::Runtime;

/// Name of the thread running the commands (visible in debuggers and tests).
pub(crate) const THREAD_NAME: &str = "plumed-commands";

/// A call slower than this, waiting included, is logged with its name.
const SLOW: Duration = Duration::from_millis(300);

type Job = Box<dyn FnOnce() + Send>;

/// Runs jobs one after another on a dedicated thread, a panicking job
/// leaving the thread alive for the next ones.
struct SerialThread {
    sender: mpsc::Sender<Job>,
}

impl SerialThread {
    fn spawn(name: &str) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                for job in receiver {
                    // The job reports its own failure (see `run_command`).
                    let _ = catch_unwind(AssertUnwindSafe(job));
                }
            })?;
        Ok(Self { sender })
    }

    /// Queues `job`, handing it back if the thread is gone.
    fn submit(&self, job: Job) -> Result<(), Job> {
        self.sender.send(job).map_err(|e| e.0)
    }
}

/// Wraps a handler made by `tauri::generate_handler!` so its commands run on
/// the commands thread. Every invoke counts as handled: an unknown command is
/// rejected from that thread, as Tauri would have.
pub fn off_main_thread<R, H>(handler: H) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static
where
    R: Runtime,
    H: Fn(Invoke<R>) -> bool + Send + Sync + 'static,
{
    let handler = Arc::new(handler);
    let commands = SerialThread::spawn(THREAD_NAME);
    if let Err(e) = &commands {
        error!("Could not start the commands thread, commands stay on the main thread: {e}");
    }
    let commands = commands.ok();
    move |invoke: Invoke<R>| {
        let Some(commands) = &commands else {
            return handler(invoke);
        };
        let resolver = invoke.resolver.clone();
        let handler = Arc::clone(&handler);
        let queued = Instant::now();
        let job: Job = Box::new(move || run_command(&*handler, invoke, queued));
        if commands.submit(job).is_err() {
            resolver.reject("Plumed's commands thread stopped");
        }
        true
    }
}

fn run_command<R: Runtime>(
    handler: &(dyn Fn(Invoke<R>) -> bool + Send + Sync),
    invoke: Invoke<R>,
    queued: Instant,
) {
    let command = invoke.message.command().to_string();
    let resolver = invoke.resolver.clone();
    let started = Instant::now();
    match catch_unwind(AssertUnwindSafe(|| handler(invoke))) {
        Ok(true) => {}
        Ok(false) => resolver.reject(format!("Command {command} not found")),
        Err(_) => {
            error!("Command {command} panicked");
            resolver.reject(format!("Command {command} failed"));
        }
    }
    if let Some(line) = slow_call_line(&command, started - queued, started.elapsed()) {
        warn!("{line}");
    }
}

/// The log line for a call that took `waited` in the queue and `ran` to run,
/// or `None` when it was fast enough. Command names are not user data.
fn slow_call_line(command: &str, waited: Duration, ran: Duration) -> Option<String> {
    if waited + ran < SLOW {
        return None;
    }
    Some(format!(
        "Slow command {command}: ran {} ms after waiting {} ms behind other commands",
        ran.as_millis(),
        waited.as_millis()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::webview::InvokeRequest;
    use tauri::WebviewWindowBuilder;

    #[tauri::command]
    fn current_thread_name() -> String {
        thread::current().name().unwrap_or_default().to_string()
    }

    #[tauri::command]
    fn explode() -> String {
        panic!("test panic")
    }

    /// A request from the app's own page (other origins hit Tauri's ACL first).
    fn request(cmd: &str) -> InvokeRequest {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: url.parse().unwrap(),
            body: tauri::ipc::InvokeBody::default(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        }
    }

    fn webview() -> tauri::WebviewWindow<tauri::test::MockRuntime> {
        let app = mock_builder()
            .invoke_handler(off_main_thread(tauri::generate_handler![
                current_thread_name,
                explode
            ]))
            .build(mock_context(noop_assets()))
            .unwrap();
        WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap()
    }

    #[test]
    fn a_command_runs_on_the_commands_thread() {
        let response = get_ipc_response(&webview(), request("current_thread_name")).unwrap();
        assert_eq!(response.deserialize::<String>().unwrap(), THREAD_NAME);
    }

    #[test]
    fn an_unknown_command_is_rejected_instead_of_hanging() {
        let error = get_ipc_response(&webview(), request("no_such_command")).unwrap_err();
        assert_eq!(error.to_string(), "\"Command no_such_command not found\"");
    }

    #[test]
    fn a_panicking_command_is_rejected_and_the_next_one_still_runs() {
        let webview = webview();
        let error = get_ipc_response(&webview, request("explode")).unwrap_err();
        assert_eq!(error.to_string(), "\"Command explode failed\"");
        let response = get_ipc_response(&webview, request("current_thread_name")).unwrap();
        assert_eq!(response.deserialize::<String>().unwrap(), THREAD_NAME);
    }

    #[test]
    fn jobs_run_one_at_a_time_in_arrival_order() {
        let serial = SerialThread::spawn("test-serial").unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (done, finished) = mpsc::channel();
        for i in 0..20 {
            let seen = Arc::clone(&seen);
            let done = done.clone();
            let job: Job = Box::new(move || {
                seen.lock().unwrap().push(i);
                done.send(()).unwrap();
            });
            assert!(serial.submit(job).is_ok());
        }
        for _ in 0..20 {
            finished.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert_eq!(*seen.lock().unwrap(), (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn only_slow_calls_are_logged() {
        let ms = Duration::from_millis;
        assert_eq!(slow_call_line("get_mic_list", ms(10), ms(100)), None);
        assert_eq!(
            slow_call_line("get_mic_list", ms(50), ms(2400)).as_deref(),
            Some(
                "Slow command get_mic_list: ran 2400 ms after waiting 50 ms behind other commands"
            )
        );
    }
}
