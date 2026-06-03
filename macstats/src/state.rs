use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Instant;

use parking_lot::Mutex;

use macstats_core::models::BatteryStat;

pub struct SharedState {
    // ── Per-minute counters (reset after each flush) ─────────────────────────
    pub keys_this_minute: AtomicU64,
    pub left_clicks_this_minute: AtomicU64,
    pub right_clicks_this_minute: AtomicU64,
    pub scroll_this_minute: Mutex<f64>,
    pub active_seconds_this_minute: AtomicU64,

    // ── Session accumulators ─────────────────────────────────────────────────
    pub session_keys: AtomicU64,
    pub session_left_clicks: AtomicU64,
    pub session_right_clicks: AtomicU64,
    pub session_start: Mutex<Option<(i64, i64)>>, // (unix_ts, db_row_id)

    // ── WPM tracking — sliding 60s window ───────────────────────────────────
    pub wpm_window: Mutex<VecDeque<Instant>>,  // one entry per keypress
    pub current_wpm: Mutex<f64>,
    pub max_wpm_this_minute: Mutex<f64>,

    // ── Activity ─────────────────────────────────────────────────────────────
    pub last_activity: Mutex<Instant>,
    pub is_active: AtomicBool,

    // ── Battery cache ─────────────────────────────────────────────────────────
    pub battery_cache: Mutex<Option<BatteryStat>>,

    // ── Uptime / system ──────────────────────────────────────────────────────
    /// Boot time as Unix timestamp, detected on startup.
    pub boot_time: AtomicI64,
}

impl SharedState {
    pub fn new() -> Self {
        Self {
            keys_this_minute: AtomicU64::new(0),
            left_clicks_this_minute: AtomicU64::new(0),
            right_clicks_this_minute: AtomicU64::new(0),
            scroll_this_minute: Mutex::new(0.0),
            active_seconds_this_minute: AtomicU64::new(0),

            session_keys: AtomicU64::new(0),
            session_left_clicks: AtomicU64::new(0),
            session_right_clicks: AtomicU64::new(0),
            session_start: Mutex::new(None),

            wpm_window: Mutex::new(VecDeque::new()),
            current_wpm: Mutex::new(0.0),
            max_wpm_this_minute: Mutex::new(0.0),

            last_activity: Mutex::new(Instant::now()),
            is_active: AtomicBool::new(false),

            battery_cache: Mutex::new(None),

            boot_time: AtomicI64::new(0),
        }
    }

    pub fn record_activity(&self) {
        *self.last_activity.lock() = Instant::now();
        self.is_active.store(true, Ordering::Relaxed);
    }

    pub fn seconds_since_activity(&self) -> u64 {
        self.last_activity.lock().elapsed().as_secs()
    }

    /// Update WPM sliding window and return (current_wpm, max_wpm_this_minute).
    pub fn update_wpm(&self) -> (f64, f64) {
        let now = Instant::now();
        let mut win = self.wpm_window.lock();

        // Drop entries older than 60s
        while win.front().map(|t| now.duration_since(*t).as_secs() > 60).unwrap_or(false) {
            win.pop_front();
        }
        win.push_back(now);

        let wpm = win.len() as f64 / 5.0; // WPM = keys_per_minute / 5
        drop(win);

        *self.current_wpm.lock() = wpm;
        let mut max = self.max_wpm_this_minute.lock();
        if wpm > *max { *max = wpm; }
        (wpm, *max)
    }

    pub fn get_current_wpm(&self) -> f64 {
        *self.current_wpm.lock()
    }

    /// Snapshot and reset per-minute counters.  Returns (keys, left, right, scroll, active_secs, avg_wpm, max_wpm).
    pub fn flush_minute(&self) -> (u64, u64, u64, f64, u64, f64, f64) {
        let keys   = self.keys_this_minute.swap(0, Ordering::Relaxed);
        let left   = self.left_clicks_this_minute.swap(0, Ordering::Relaxed);
        let right  = self.right_clicks_this_minute.swap(0, Ordering::Relaxed);
        let scroll = std::mem::replace(&mut *self.scroll_this_minute.lock(), 0.0);
        let active = self.active_seconds_this_minute.swap(0, Ordering::Relaxed);
        let avg_wpm = *self.current_wpm.lock();
        let max_wpm = std::mem::replace(&mut *self.max_wpm_this_minute.lock(), 0.0);
        (keys, left, right, scroll, active, avg_wpm, max_wpm)
    }
}

impl Default for SharedState {
    fn default() -> Self { Self::new() }
}
