use core_foundation::{
    base::TCFType,
    boolean::CFBoolean,
    dictionary::CFDictionary,
    string::CFString,
};

// ── Accessibility (AX) ────────────────────────────────────────────────────────

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(
        options: core_foundation::dictionary::CFDictionaryRef,
    ) -> bool;
}

/// Returns true if this process already has Accessibility permission.
pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrustedWithOptions(std::ptr::null()) }
}

/// If not granted, shows the standard system dialog (System Settings →
/// Accessibility). Returns whether access is currently granted.
pub fn request_access() -> bool {
    let key = CFString::from_static_string("AXTrustedCheckOptionPrompt");
    let dict = CFDictionary::from_CFType_pairs(&[(
        key.as_CFType(),
        CFBoolean::true_value().as_CFType(),
    )]);
    unsafe { AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef()) }
}

// ── Input Monitoring (rdev / CGEventTap listen-only) ─────────────────────────
//
// rdev uses kCGEventTapOptionListenOnly, which on macOS Sonoma+ requires the
// separate "Input Monitoring" TCC permission (kIOHIDRequestTypeListenEvent),
// not just Accessibility.  Without it the event tap starts silently but the
// callback is never called.

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    // Returns 0 = granted, 1 = denied, 2 = not determined.
    fn IOHIDCheckAccess(request_type: u32) -> u32;
    // Shows the system prompt if needed; returns true if already granted.
    fn IOHIDRequestAccess(request_type: u32) -> bool;
}

const IOHID_REQUEST_TYPE_LISTEN_EVENT: u32 = 1;

pub fn input_monitoring_granted() -> bool {
    unsafe { IOHIDCheckAccess(IOHID_REQUEST_TYPE_LISTEN_EVENT) == 0 }
}

/// If not granted, shows the Input Monitoring system prompt.
/// Returns whether access is currently granted.
pub fn request_input_monitoring() -> bool {
    unsafe { IOHIDRequestAccess(IOHID_REQUEST_TYPE_LISTEN_EVENT) }
}
