//! macOS Accessibility permission handling
//!
//! Global keyboard shortcuts on macOS require Accessibility permissions.
//! This module provides utilities to check and request these permissions.

use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation_sys::dictionary::CFDictionaryRef;
use log::{debug, warn};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
}

/// Check if the application has Accessibility permission
pub fn is_accessibility_enabled() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Plumed fork: shows macOS's own Accessibility dialog, which also adds
/// Plumed to the list in System Settings. Called once at startup when the
/// permission is missing: enigo no longer asks (`utils::enigo_session`), it
/// reopened the dialog at every paste.
pub fn prompt_for_permission() {
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) };
}

/// Open System Settings > Privacy & Security > Accessibility panel
pub fn open_accessibility_settings() {
    debug!("Opening Accessibility settings panel");
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn();
}

/// Check permission and log the status
pub fn check_and_log_permission() -> bool {
    let trusted = is_accessibility_enabled();
    if trusted {
        debug!("Accessibility permission: GRANTED");
    } else {
        warn!("Accessibility permission: DENIED - shortcuts will not work");
    }
    trusted
}
