use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Instant;

use parking_lot::Mutex;

use macstats_core::models::BatteryStat;

const TYPING_IDLE_SECS: u64 = 5;

pub struct SharedState {
    // ── Per-minute counters (reset after each flush) ─────────────────────────
    pub keys_this_minute: AtomicU64,
    pub left_clicks_this_minute: AtomicU64,
    pub right_clicks_this_minute: AtomicU64,
    pub scroll_this_minute: Mutex<f64>,
    pub active_seconds_this_minute: AtomicU64,
    // Seconds spent inside a typing burst (key gap < 5 s). Used for avg WPM.
    pub typing_seconds_this_minute: AtomicU64,

    // ── Session accumulators ─────────────────────────────────────────────────
    pub session_keys: AtomicU64,
    pub session_left_clicks: AtomicU64,
    pub session_right_clicks: AtomicU64,
    pub session_start: Mutex<Option<(i64, i64)>>,

    // ── WPM tracking ─────────────────────────────────────────────────────────
    // 60-second sliding window — used for current WPM and 1-min peak.
    wpm_window_60s: Mutex<VecDeque<Instant>>,
    pub current_wpm: Mutex<f64>,
    pub max_wpm_this_minute: Mutex<f64>,
    // Per-session peak WPM over any 10-second burst (reset at flush).
    pub peak_wpm_10s: Mutex<f64>,

    // ── Typing burst state ────────────────────────────────────────────────────
    pub last_keypress: Mutex<Option<Instant>>,

    // ── Control-key state (MacBook right-click = Ctrl+Left) ──────────────────
    pub ctrl_held: AtomicBool,

    // ── Activity ─────────────────────────────────────────────────────────────
    pub last_activity: Mutex<Instant>,
    pub is_active: AtomicBool,

    // ── Battery cache ─────────────────────────────────────────────────────────
    pub battery_cache: Mutex<Option<BatteryStat>>,

    // ── Uptime / system ──────────────────────────────────────────────────────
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
            typing_seconds_this_minute: AtomicU64::new(0),

            session_keys: AtomicU64::new(0),
            session_left_clicks: AtomicU64::new(0),
            session_right_clicks: AtomicU64::new(0),
            session_start: Mutex::new(None),

            wpm_window_60s: Mutex::new(VecDeque::new()),
            current_wpm: Mutex::new(0.0),
            max_wpm_this_minute: Mutex::new(0.0),
            peak_wpm_10s: Mutex::new(0.0),

            last_keypress: Mutex::new(None),

            ctrl_held: AtomicBool::new(false),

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

    pub fn seconds_since_last_key(&self) -> u64 {
        self.last_keypress.lock()
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(u64::MAX)
    }

    /// Called on typing key presses. Updates WPM windows and last_keypress.
    pub fn record_keypress(&self) {
        let now = Instant::now();

        // Ignore OS key-repeat events: no human types faster than ~200 WPM
        // (≈ 60 ms/key). Anything under 30 ms is the OS repeating a held key.
        let prev = *self.last_keypress.lock();
        if prev.map(|t| now.duration_since(t).as_millis() < 30).unwrap_or(false) {
            return;
        }
        *self.last_keypress.lock() = Some(now);

        let (wpm_60s, wpm_10s) = {
            let mut win = self.wpm_window_60s.lock();
            // Evict entries older than 60 s
            while win.front().map(|t| now.duration_since(*t).as_secs() > 60).unwrap_or(false) {
                win.pop_front();
            }
            win.push_back(now);

            // 60 s WPM: keys_in_window / 5 (chars per word), window is 1 minute
            let wpm_60s = win.len() as f64 / 5.0;

            // 10 s WPM: (keys_in_10s / 5) / (10 / 60) = keys_in_10s * 1.2
            let keys_10s = win.iter()
                .filter(|t| now.duration_since(**t).as_secs() <= 10)
                .count();
            let wpm_10s = keys_10s as f64 * 1.2;

            (wpm_60s, wpm_10s)
        };

        *self.current_wpm.lock() = wpm_60s;
        {
            let mut max1m = self.max_wpm_this_minute.lock();
            if wpm_60s > *max1m { *max1m = wpm_60s; }
        }
        {
            let mut p10 = self.peak_wpm_10s.lock();
            if wpm_10s > *p10 { *p10 = wpm_10s; }
        }
    }

    /// Called every second by the aggregator to count typing-burst seconds.
    pub fn tick_typing_second(&self) {
        if self.seconds_since_last_key() < TYPING_IDLE_SECS {
            self.typing_seconds_this_minute.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn get_current_wpm(&self) -> f64 { *self.current_wpm.lock() }
    pub fn get_peak_wpm_10s(&self) -> f64 { *self.peak_wpm_10s.lock() }

    /// Snapshot and reset all per-minute counters.
    /// Returns (keys, left, right, scroll, active_secs, avg_typing_wpm, max_wpm_1m, peak_wpm_10s).
    pub fn flush_minute(&self) -> (u64, u64, u64, f64, u64, f64, f64, f64) {
        let keys    = self.keys_this_minute.swap(0, Ordering::Relaxed);
        let left    = self.left_clicks_this_minute.swap(0, Ordering::Relaxed);
        let right   = self.right_clicks_this_minute.swap(0, Ordering::Relaxed);
        let scroll  = std::mem::replace(&mut *self.scroll_this_minute.lock(), 0.0);
        let active  = self.active_seconds_this_minute.swap(0, Ordering::Relaxed);
        let typing  = self.typing_seconds_this_minute.swap(0, Ordering::Relaxed);

        // avg_typing_wpm = (keys / 5 words) / (typing_secs / 60 min)
        // Only meaningful when the user was actually typing.
        let avg_wpm = if typing > 0 {
            (keys as f64 * 12.0) / typing as f64
        } else {
            0.0
        };

        let max_wpm  = std::mem::replace(&mut *self.max_wpm_this_minute.lock(), 0.0);
        let peak_10s = std::mem::replace(&mut *self.peak_wpm_10s.lock(), 0.0);

        (keys, left, right, scroll, active, avg_wpm, max_wpm, peak_10s)
    }
}

impl Default for SharedState {
    fn default() -> Self { Self::new() }
}
