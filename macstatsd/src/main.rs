mod aggregator;
mod api;
mod battery;
mod collector;
mod state;
mod system;

use std::sync::Arc;

use anyhow::Result;
use tracing::info;
use tracing_subscriber::{fmt, EnvFilter};

use macstats_core::Database;

use api::AppState;
use state::SharedState;

fn main() -> Result<()> {
    // Tracing / logging
    fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("macstatsd=info".parse()?))
        .init();

    info!("macstatsd starting up");

    // Database
    let db_path = Database::default_path();
    info!("database path: {}", db_path.display());
    let db = Arc::new(Database::open(&db_path)?);

    // Shared in-memory state
    let state = Arc::new(SharedState::new());

    // Sample battery once at startup
    {
        let bat_state = state.clone();
        let bat_db    = db.clone();
        std::thread::spawn(move || {
            if let Ok(Some(stat)) = bat_db.get_latest_battery() {
                *bat_state.battery_cache.lock() = Some(stat);
            }
        });
    }

    // Async runtime lives in a background thread so the main thread is free
    // for rdev's CFRunLoop (required on macOS).
    let async_state = state.clone();
    let async_db    = db.clone();
    let _rt_thread = std::thread::Builder::new()
        .name("tokio".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(run_async(async_state, async_db));
        })?;

    // Event tap — blocks on the main thread
    collector::run_event_listener(state);

    Ok(())
}

async fn run_async(state: Arc<SharedState>, db: Arc<Database>) {
    let app_state = AppState { db: db.clone(), state: state.clone() };

    tokio::join!(
        api::run_server(app_state),
        aggregator::run(state.clone(), db.clone()),
        battery::run(state.clone(), db.clone()),
        system::run(state, db),
    );
}
