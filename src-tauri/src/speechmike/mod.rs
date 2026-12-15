#[cfg(any(target_os = "windows", test))]
mod control;
#[cfg(any(target_os = "windows", test))]
mod protocol;
pub mod speechmike;
#[cfg(any(target_os = "windows", test))]
mod types;
#[cfg(target_os = "windows")]
mod windows;

pub use speechmike::{init, set_enabled};
