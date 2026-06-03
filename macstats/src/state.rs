use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use parking_lot::Mutex;
use rdev::Key;

use macstats_core::models::BatteryStat;

const TYPING_IDLE_SECS: u64 = 5;
const SAME_KEY_MAX: u32 = 5; // more than this many consecutive presses = spam

pub struct SharedState {
    // ── Per-minute counters ───────────────────────────────────────────────────
    pub keys_this_minute: AtomicU64,
    pub left_clicks_this_minute: AtomicU64,
    pub right_clicks_this_minute: AtomicU64,
    pub scroll_this_minute: Mutex<f64>,
    pub active_seconds_this_minute: AtomicU64,
    pub typing_seconds_this_minute: AtomicU64,

    // ── Session accumulators ─────────────────────────────────────────────────
    pub session_keys: AtomicU64,
    pub session_left_clicks: AtomicU64,
    pub session_right_clicks: AtomicU64,
    pub session_start: Mutex<Option<(i64, i64)>>,

    // ── WPM tracking ─────────────────────────────────────────────────────────
    wpm_window_60s: Mutex<VecDeque<Instant>>,
    pub current_wpm: Mutex<f64>,
    pub max_wpm_this_minute: Mutex<f64>,

    // ── Typing burst / repeat detection ──────────────────────────────────────
    pub last_keypress: Mutex<Option<Instant>>,
    last_wpm_key: Mutex<Option<String>>,   // Debug repr of last key counted for WPM
    same_key_streak: AtomicU32,            // consecutive presses of the same key

    // ── Control-key state ────────────────────────────────────────────────────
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

            last_keypress: Mutex::new(None),
            last_wpm_key: Mutex::new(None),
            same_key_streak: AtomicU32::new(0),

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

    /// Called on typing key presses (non-modifier, non-nav keys).
    /// Filters OS key-repeats (< 30 ms) and same-key spam (> 5 consecutive).
    pub fn record_keypress(&self, key: &Key) {
        let now = Instant::now();

        // ── OS key-repeat filter ─────────────────────────────────────────────
        // No human types faster than ~200 WPM (≈ 60 ms/key).
        // Anything under 30 ms is the OS repeating a held key.
        let prev_time = *self.last_keypress.lock();
        if prev_time.map(|t| now.duration_since(t).as_millis() < 30).unwrap_or(false) {
            return;
        }
        *self.last_keypress.lock() = Some(now);

        // ── Same-key spam filter ──────────────────────────────────────────────
        // Pressing the same key more than 5 times in a row doesn't count as
        // typed words — each unique character counts at most once per 5 presses.
        let key_id = format!("{key:?}");
        {
            let mut last_key = self.last_wpm_key.lock();
            if last_key.as_deref() == Some(&key_id) {
                let streak = self.same_key_streak.fetch_add(1, Ordering::Relaxed) + 1;
                if streak > SAME_KEY_MAX {
                    return; // spam — skip WPM update
                }
            } else {
                *last_key = Some(key_id);
                self.same_key_streak.store(1, Ordering::Relaxed);
            }
        }

        // ── 60 s sliding window → current WPM ───────────────────────────────
        let wpm = {
            let mut win = self.wpm_window_60s.lock();
            while win.front().map(|t| now.duration_since(*t).as_secs() > 60).unwrap_or(false) {
                win.pop_front();
            }
            win.push_back(now);
            win.len() as f64 / 5.0
        };

        *self.current_wpm.lock() = wpm;
        let mut max = self.max_wpm_this_minute.lock();
        if wpm > *max { *max = wpm; }
    }

    pub fn tick_typing_second(&self) {
        if self.seconds_since_last_key() < TYPING_IDLE_SECS {
            self.typing_seconds_this_minute.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn get_current_wpm(&self) -> f64 { *self.current_wpm.lock() }

    /// Snapshot and reset per-minute counters.
    /// Returns (keys, left, right, scroll, active_secs, avg_typing_wpm, max_wpm_1m).
    pub fn flush_minute(&self) -> (u64, u64, u64, f64, u64, f64, f64) {
        let keys   = self.keys_this_minute.swap(0, Ordering::Relaxed);
        let left   = self.left_clicks_this_minute.swap(0, Ordering::Relaxed);
        let right  = self.right_clicks_this_minute.swap(0, Ordering::Relaxed);
        let scroll = std::mem::replace(&mut *self.scroll_this_minute.lock(), 0.0);
        let active = self.active_seconds_this_minute.swap(0, Ordering::Relaxed);
        let typing = self.typing_seconds_this_minute.swap(0, Ordering::Relaxed);

        let avg_wpm = if typing > 0 {
            (keys as f64 * 12.0) / typing as f64
        } else {
            0.0
        };
        let max_wpm = std::mem::replace(&mut *self.max_wpm_this_minute.lock(), 0.0);

        (keys, left, right, scroll, active, avg_wpm, max_wpm)
    }
}

impl Default for SharedState {
    fn default() -> Self { Self::new() }
}
