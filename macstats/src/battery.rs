use std::sync::Arc;

use chrono::Utc;
use tokio::time::{interval, Duration};
use tracing::{error, warn};

use macstats_core::{BatteryStat, Database};

use crate::state::SharedState;

pub async fn run(state: Arc<SharedState>, db: Arc<Database>) {
    let mut tick = interval(Duration::from_secs(300));

    loop {
        tick.tick().await;
        match sample_battery() {
            Some(stat) => {
                *state.battery_cache.lock() = Some(stat.clone());
                if let Err(e) = db.insert_battery(&stat) {
                    error!("battery insert failed: {e}");
                }
            }
            None => warn!("no battery found"),
        }
    }
}

fn sample_battery() -> Option<BatteryStat> {
    let output = std::process::Command::new("ioreg")
        .args(["-r", "-c", "AppleSmartBattery"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);

    let current_cap  = ioreg_int(&text, "CurrentCapacity")?;
    let max_cap      = ioreg_int(&text, "MaxCapacity")?;
    let design_cap   = ioreg_int(&text, "DesignCapacity")?;
    let cycle_count  = ioreg_int(&text, "CycleCount");

    // Apple Silicon: MaxCapacity and CurrentCapacity are in percent (0-100).
    // Intel Macs:    they are in mAh (typically > 1000).
    // Detect by comparing MaxCapacity to a threshold.
    let (charge_pct, health_pct) = if max_cap <= 100 {
        // Percent-based (Apple Silicon)
        (current_cap as f64, max_cap as f64)
    } else {
        // mAh-based (Intel) — compute percentages
        let charge = if max_cap > 0 {
            (current_cap as f64 / max_cap as f64 * 100.0).min(100.0)
        } else {
            0.0
        };
        let health = if design_cap > 0 {
            (max_cap as f64 / design_cap as f64 * 100.0).min(100.0)
        } else {
            0.0
        };
        (charge, health)
    };

    let is_charging = text.lines().any(|l| {
        let t = l.trim();
        t.starts_with("\"IsCharging\"") && t.contains("Yes")
    });

    let is_plugged_in = text.lines().any(|l| {
        let t = l.trim();
        t.starts_with("\"ExternalConnected\"") && t.contains("Yes")
    });

    Some(BatteryStat {
        timestamp:      Utc::now().timestamp(),
        cycle_count:    cycle_count,
        health_percent: Some(health_pct),
        max_capacity_wh: None,
        is_charging:    is_charging || is_plugged_in,
        charge_percent: Some(charge_pct),
    })
}

/// Parse `"Key" = <integer>` from ioreg text output (top-level fields only).
fn ioreg_int(text: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\" = ", key);
    text.lines()
        .find(|l| l.trim().starts_with(&needle))?
        .split('=')
        .nth(1)?
        .trim()
        .parse()
        .ok()
}
