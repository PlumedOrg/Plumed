// The helpers are tested on every OS but only used by the Windows code.
#[cfg_attr(not(windows), allow(dead_code))]
mod helpers;
#[cfg(windows)]
mod winhttp;

#[cfg(windows)]
pub use helpers::*;
#[cfg(windows)]
pub use winhttp::*;
