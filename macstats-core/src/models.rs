use serde::{Deserialize, Serialize};

// ── Rollup rows ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MinuteStat {
    pub timestamp: i64,
    pub keys: i64,
    pub left_clicks: i64,
    pub right_clicks: i64,
    pub scroll_delta: f64,
    pub active_seconds: i64,
    pub average_wpm: f64,
    pub max_wpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HourlyStat {
    pub timestamp: i64,
    pub keys: i64,
    pub left_clicks: i64,
    pub right_clicks: i64,
    pub scroll_delta: f64,
    pub active_seconds: i64,
    pub average_wpm: f64,
    pub max_wpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DailyStat {
    /// YYYY-MM-DD
    pub date: String,
    pub keys: i64,
    pub left_clicks: i64,
    pub right_clicks: i64,
    pub scroll_delta: f64,
    pub active_seconds: i64,
    pub average_wpm: f64,
    pub max_wpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MonthlyStat {
    /// YYYY-MM
    pub month: String,
    pub keys: i64,
    pub left_clicks: i64,
    pub right_clicks: i64,
    pub scroll_delta: f64,
    pub active_seconds: i64,
    pub average_wpm: f64,
    pub max_wpm: f64,
}

// ── Lifetime ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LifetimeStat {
    pub total_keys: i64,
    pub total_left_clicks: i64,
    pub total_right_clicks: i64,
    pub total_scroll: f64,
    pub total_active_seconds: i64,
    pub total_idle_seconds: i64,
    pub total_sessions: i64,
    pub total_reboots: i64,
    pub total_sleeps: i64,
    pub total_wakes: i64,
    pub highest_wpm: f64,
    pub fastest_day_keys: i64,
    pub first_install_date: i64,
    pub last_boot_time: i64,
}

// ── Battery ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BatteryStat {
    pub timestamp: i64,
    pub cycle_count: Option<i64>,
    pub health_percent: Option<f64>,
    pub max_capacity_wh: Option<f64>,
    pub is_charging: bool,
    pub charge_percent: Option<f64>,
}

// ── Sessions ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: i64,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub keys: i64,
    pub left_clicks: i64,
    pub right_clicks: i64,
}

impl Session {
    pub fn duration_seconds(&self) -> Option<i64> {
        self.end_time.map(|e| e - self.start_time)
    }
}

// ── Achievements ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achievement {
    pub name: &'static str,
    pub description: &'static str,
    pub unlocked_at: Option<i64>,
}

pub fn all_achievements() -> Vec<Achievement> {
    vec![
        Achievement { name: "First Keys",         description: "Press 1,000 keys",           unlocked_at: None },
        Achievement { name: "Typist",              description: "Press 10,000 keys",          unlocked_at: None },
        Achievement { name: "Power Typist",        description: "Press 100,000 keys",         unlocked_at: None },
        Achievement { name: "Million Keys",        description: "Press 1,000,000 keys",       unlocked_at: None },
        Achievement { name: "Ten Million Keys",    description: "Press 10,000,000 keys",      unlocked_at: None },
        Achievement { name: "Centurion Clicks",    description: "100 total clicks",            unlocked_at: None },
        Achievement { name: "Click Master",        description: "10,000 total clicks",         unlocked_at: None },
        Achievement { name: "Click Legend",        description: "1,000,000 total clicks",      unlocked_at: None },
        Achievement { name: "First Week",          description: "Active for 7 days",           unlocked_at: None },
        Achievement { name: "Century",             description: "Active for 100 days",         unlocked_at: None },
        Achievement { name: "Year One",            description: "Active for 365 days",         unlocked_at: None },
        Achievement { name: "Speed Demon",         description: "Type at 100+ WPM",            unlocked_at: None },
        Achievement { name: "Marathon Session",    description: "Single session over 4 hours", unlocked_at: None },
    ]
}

// ── API response shapes ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OverviewResponse {
    pub lifetime: LifetimeStat,
    pub today: DailyStat,
    pub current_wpm: f64,
    pub is_active: bool,
    pub uptime_seconds: i64,
    pub battery: Option<BatteryStat>,
    pub productivity: ProductivityScore,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProductivityScore {
    pub daily: f64,
    pub weekly: f64,
    pub monthly: f64,
    pub lifetime: f64,
}

impl ProductivityScore {
    pub fn compute(active_seconds: i64, keys: i64, session_count: i64) -> f64 {
        let active_score = (active_seconds as f64 / 28800.0).min(1.0) * 40.0;
        let typing_score = (keys as f64 / 10_000.0).min(1.0) * 30.0;
        let session_score = (session_count as f64 / 5.0).min(1.0) * 30.0;
        (active_score + typing_score + session_score).min(100.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TypingResponse {
    pub current_wpm: f64,
    pub avg_wpm_today: f64,
    pub highest_wpm_ever: f64,
    pub fastest_day_keys: i64,
}
