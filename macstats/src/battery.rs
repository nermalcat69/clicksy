/// Battery polling via the `battery` crate (IOKit under the hood).
use std::sync::Arc;

use chrono::Utc;
use tokio::time::{interval, Duration};
use tracing::{error, warn};

use macstats_core::{BatteryStat, Database};

use crate::state::SharedState;

pub async fn run(state: Arc<SharedState>, db: Arc<Database>) {
    let mut tick = interval(Duration::from_secs(300)); // every 5 minutes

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
    use battery::units::ratio::ratio;
    use battery::units::energy::watt_hour;
    use battery::State as BS;

    let manager = battery::Manager::new().ok()?;
    let battery = manager.batteries().ok()?.next()?.ok()?;

    let charge   = battery.state_of_charge().get::<ratio>() * 100.0;
    let health   = battery.state_of_health().get::<ratio>() * 100.0;
    let capacity = battery.energy_full().get::<watt_hour>();
    let cycles   = battery.cycle_count().map(|c| c as i64);
    let charging = matches!(battery.state(), BS::Charging | BS::Full);

    Some(BatteryStat {
        timestamp:      Utc::now().timestamp(),
        cycle_count:    cycles,
        health_percent: Some(health as f64),
        max_capacity_wh: Some(capacity as f64),
        is_charging:    charging,
        charge_percent: Some(charge as f64),
    })
}
