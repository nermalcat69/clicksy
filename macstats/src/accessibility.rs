/// Accessibility permission helper.
///
/// Calling AXIsProcessTrusted() from an unsigned binary on macOS Ventura+
/// triggers OS_REASON_CODESIGNING and the process is killed before main()
/// runs.  Instead we rely on rdev's own error to detect missing permission,
/// and guide the user via printed instructions + opening System Settings.
use tracing::warn;

/// Opens System Settings to the Accessibility pane and prints instructions.
/// Call this when rdev::listen returns an error (permission denied).
pub fn on_permission_denied(binary_path: &str) {
    warn!("event tap failed — accessibility permission likely not granted");

    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn();

    eprintln!();
    eprintln!("  ╔══════════════════════════════════════════════════════════════╗");
    eprintln!("  ║  MacStats needs Accessibility access to count keystrokes     ║");
    eprintln!("  ║                                                              ║");
    eprintln!("  ║  System Settings is opening automatically.                   ║");
    eprintln!("  ║  → Privacy & Security → Accessibility → click +             ║");
    eprintln!("  ║  → Press ⌘ Shift G and paste the path below:               ║");
    eprintln!("  ║                                                              ║");
    eprintln!("  ║    {:<58}║", binary_path);
    eprintln!("  ║                                                              ║");
    eprintln!("  ║  → Click Open, then toggle macstats ON                      ║");
    eprintln!("  ║                                                              ║");
    eprintln!("  ║  Tip: run  macstats accessibility  to re-open this pane.    ║");
    eprintln!("  ║  macstats restarts every 5 s via launchd until approved.    ║");
    eprintln!("  ╚══════════════════════════════════════════════════════════════╝");
    eprintln!();
}
