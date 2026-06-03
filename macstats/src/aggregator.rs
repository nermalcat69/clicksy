/// Per-minute flush + hourly/daily/monthly rollup scheduler.
use std::sync::Arc;
use std::sync::atomic::Ordering;

use chrono::Utc;
use tokio::time::{interval, Duration};
use tracing::{error, info};

use macstats_core::{Database, MinuteStat};

use crate::state::SharedState;

const IDLE_THRESHOLD_SECS: u64 = 300; // 5 minutes

pub async fn run(state: Arc<SharedState>, db: Arc<Database>) {
    let mut minute_tick  = interval(Duration::from_secs(60));
    let mut hourly_tick  = interval(Duration::from_secs(3600));
    let mut daily_tick   = interval(Duration::from_secs(86400));
    let mut monthly_tick = interval(Duration::from_secs(86400 * 28)); // approx
    let mut vacuum_tick  = interval(Duration::from_secs(86400 * 7));
    let mut active_tick  = interval(Duration::from_secs(1));

    // skip the first (immediate) tick for the longer intervals
    hourly_tick.tick().await;
    daily_tick.tick().await;
    monthly_tick.tick().await;
    vacuum_tick.tick().await;

    loop {
        tokio::select! {
            _ = active_tick.tick() => {
                tick_active_seconds(&state);
                state.tick_typing_second();
                check_idle(&state, &db).await;
            }
            _ = minute_tick.tick() => {
                flush_minute(&state, &db).await;
            }
            _ = hourly_tick.tick() => {
                if let Err(e) = db.rollup_hourly() {
                    error!("hourly rollup failed: {e}");
                }
                info!("hourly rollup complete");
            }
            _ = daily_tick.tick() => {
                if let Err(e) = db.rollup_daily() {
                    error!("daily rollup failed: {e}");
                }
                // update fastest day
                if let Ok(today) = db.get_today() {
                    let _ = db.update_fastest_day(today.keys);
                }
                if let Ok(lifetime) = db.get_lifetime() {
                    let _ = db.check_and_unlock_achievements(&lifetime);
                }
                info!("daily rollup complete");
            }
            _ = monthly_tick.tick() => {
                if let Err(e) = db.rollup_monthly() {
                    error!("monthly rollup failed: {e}");
                }
                info!("monthly rollup complete");
            }
            _ = vacuum_tick.tick() => {
                if let Err(e) = db.vacuum() {
                    error!("vacuum failed: {e}");
                }
                info!("vacuum complete");
            }
        }
    }
}

fn tick_active_seconds(state: &SharedState) {
    if state.seconds_since_activity() < IDLE_THRESHOLD_SECS {
        state.active_seconds_this_minute.fetch_add(1, Ordering::Relaxed);
    } else if state.is_active.load(Ordering::Relaxed) {
        // Transition to idle
        state.is_active.store(false, Ordering::Relaxed);
    }
}

async fn check_idle(state: &SharedState, db: &Arc<Database>) {
    let idle = state.seconds_since_activity() >= IDLE_THRESHOLD_SECS;

    if idle {
        // Close current session if open
        let mut session_guard = state.session_start.lock();
        if let Some((_start_ts, row_id)) = session_guard.take() {
            let end_ts = Utc::now().timestamp();
            let keys   = state.session_keys.swap(0, Ordering::Relaxed) as i64;
            let left   = state.session_left_clicks.swap(0, Ordering::Relaxed) as i64;
            let right  = state.session_right_clicks.swap(0, Ordering::Relaxed) as i64;
            if let Err(e) = db.end_session(row_id, end_ts, keys, left, right) {
                error!("failed to end session: {e}");
            }
            let _ = db.increment_lifetime_sessions();
        }
    } else {
        // Open a new session if none is active
        let mut session_guard = state.session_start.lock();
        if session_guard.is_none() {
            let now = Utc::now().timestamp();
            match db.start_session(now) {
                Ok(id) => { *session_guard = Some((now, id)); }
                Err(e) => error!("failed to start session: {e}"),
            }
        }
    }
}

async fn flush_minute(state: &SharedState, db: &Arc<Database>) {
    let ts = (Utc::now().timestamp() / 60) * 60;
    let (keys, left, right, scroll, active, avg_wpm, max_wpm, _peak_10s) = state.flush_minute();

    if keys == 0 && left == 0 && right == 0 && scroll == 0.0 { return; }

    let stat = MinuteStat {
        timestamp: ts,
        keys: keys as i64,
        left_clicks: left as i64,
        right_clicks: right as i64,
        scroll_delta: scroll,
        active_seconds: active as i64,
        average_wpm: avg_wpm,
        max_wpm,
    };

    if let Err(e) = db.upsert_minute(&stat) {
        error!("minute flush failed: {e}");
        return;
    }
    if let Err(e) = db.update_lifetime(&stat) {
        error!("lifetime update failed: {e}");
    }
}
