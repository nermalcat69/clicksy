use core_foundation::{
    base::TCFType,
    boolean::CFBoolean,
    dictionary::CFDictionary,
    string::CFString,
};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(
        options: core_foundation::dictionary::CFDictionaryRef,
    ) -> bool;
}

pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrustedWithOptions(std::ptr::null()) }
}

/// Shows the Accessibility system dialog if not yet granted. Returns current status.
pub fn request_access() -> bool {
    let key = CFString::from_static_string("AXTrustedCheckOptionPrompt");
    let dict = CFDictionary::from_CFType_pairs(&[(
        key.as_CFType(),
        CFBoolean::true_value().as_CFType(),
    )]);
    unsafe { AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef()) }
}

// rdev uses kCGEventTapOptionListenOnly, which on macOS Sonoma+ requires the
// "Input Monitoring" TCC permission (kIOHIDRequestTypeListenEvent) separately
// from Accessibility. Without it the event tap starts but the callback is never called.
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

/// Shows the Input Monitoring system prompt if not yet granted. Returns current status.
pub fn request_input_monitoring() -> bool {
    unsafe { IOHIDRequestAccess(IOHID_REQUEST_TYPE_LISTEN_EVENT) }
}
