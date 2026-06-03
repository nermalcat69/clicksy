/// Reboot detection (sysctl kern.boottime) and sleep/wake detection.
///
/// Sleep detection: Instant (monotonic) doesn't advance during sleep, but
/// SystemTime does.  When the gap between elapsed wall-clock and elapsed
/// monotonic exceeds 30 s we treat it as a wake event.
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tokio::time::{interval, Duration};
use tracing::info;

use macstats_core::Database;

use crate::state::SharedState;

pub async fn run(state: Arc<SharedState>, db: Arc<Database>) {
    // Detect and record reboots on startup
    detect_reboot(&state, &db).await;

    let mut tick = interval(Duration::from_secs(10));
    let mut last_instant   = Instant::now();
    let mut last_wall: u64 = unix_now();

    loop {
        tick.tick().await;

        let wall_elapsed   = unix_now().saturating_sub(last_wall);
        let mono_elapsed   = last_instant.elapsed().as_secs();
        let sleep_gap      = wall_elapsed.saturating_sub(mono_elapsed);

        if sleep_gap > 30 {
            // System just woke from sleep
            info!("sleep/wake detected (gap={sleep_gap}s)");
            let _ = db.record_sleep();
            let _ = db.record_wake();
        }

        last_instant = Instant::now();
        last_wall    = unix_now();
    }
}

async fn detect_reboot(state: &SharedState, db: &Database) {
    let current_boot = get_boot_time();
    state.boot_time.store(current_boot, std::sync::atomic::Ordering::Relaxed);

    match db.get_lifetime() {
        Ok(lifetime) => {
            if lifetime.last_boot_time != 0 && lifetime.last_boot_time != current_boot {
                info!("reboot detected (prev={}, now={})", lifetime.last_boot_time, current_boot);
                let _ = db.increment_reboots();
            }
            let _ = db.update_last_boot(current_boot);
        }
        Err(e) => tracing::error!("could not read lifetime for reboot check: {e}"),
    }
}

/// Returns the current Unix timestamp.
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Reads kern.boottime via sysctl and returns it as a Unix timestamp (seconds).
pub fn get_boot_time() -> i64 {
    #[cfg(target_os = "macos")]
    {
        use libc::{c_void, size_t, sysctlbyname, timeval};
        use std::mem;

        unsafe {
            let mut tv: timeval = mem::zeroed();
            let mut size: size_t = mem::size_of::<timeval>();
            let name = b"kern.boottime\0";
            let ret = sysctlbyname(
                name.as_ptr() as *const _,
                &mut tv as *mut _ as *mut c_void,
                &mut size,
                std::ptr::null_mut(),
                0,
            );
            if ret == 0 { tv.tv_sec as i64 } else { 0 }
        }
    }
    #[cfg(not(target_os = "macos"))]
    { 0 }
}

pub fn uptime_seconds() -> i64 {
    let boot = get_boot_time();
    if boot == 0 { return 0; }
    unix_now() as i64 - boot
}
