/// Axum REST API + embedded SvelteKit dashboard served on localhost:8421.
use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{header, Response, StatusCode, Uri},
    response::{IntoResponse, Json},
    routing::get,
    Router,
};
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};
use tracing::info;

static DASHBOARD: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../dashboard/build");
// Forces recompilation (and re-embedding) when the dashboard build changes.
include!(concat!(env!("OUT_DIR"), "/dashboard_ver.rs"));

use macstats_core::{
    models::{all_achievements, OverviewResponse, ProductivityScore, TypingResponse},
    Database,
};

use crate::{state::SharedState, system::uptime_seconds};

#[derive(Clone)]
pub struct AppState {
    pub db:    Arc<Database>,
    pub state: Arc<SharedState>,
}

pub async fn run_server(app_state: AppState) {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let router = Router::new()
        .route("/api/stats",          get(stats))
        .route("/api/keyboard",       get(keyboard))
        .route("/api/typing",         get(typing))
        .route("/api/mouse",          get(mouse))
        .route("/api/battery",        get(battery))
        .route("/api/uptime",         get(uptime))
        .route("/api/sessions",       get(sessions))
        .route("/api/achievements",   get(achievements))
        .route("/api/history/day",    get(history_day))
        .route("/api/history/week",   get(history_week))
        .route("/api/history/month",  get(history_month))
        .route("/api/history/year",   get(history_year))
        .route("/health",             get(|| async { Json(json!({"status":"ok"})) }))
        .fallback(serve_dashboard)
        .layer(cors)
        .with_state(app_state);

    let addr = "127.0.0.1:8421";
    // Retry for up to 15 s — launchd may restart us while the previous
    // instance is still releasing the port.
    let listener = {
        let mut attempts = 0u32;
        loop {
            match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => break l,
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && attempts < 15 => {
                    attempts += 1;
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                }
                Err(e) => panic!("failed to bind {addr}: {e}"),
            }
        }
    };
    info!("API server listening on http://{addr}");
    axum::serve(listener, router).await.expect("server error");
}

// ── Handlers ──────────────────────────────────────────────────────────────────

async fn stats(State(s): State<AppState>) -> Json<Value> {
    let lifetime   = s.db.get_lifetime().unwrap_or_default();
    let today      = s.db.get_today().unwrap_or_default();
    let battery    = s.db.get_latest_battery().unwrap_or(None);
    let current_wpm = s.state.get_current_wpm();
    let is_active  = s.state.is_active.load(std::sync::atomic::Ordering::Relaxed);
    let uptime     = uptime_seconds();

    let daily_score = ProductivityScore::compute(
        today.active_seconds, today.keys, 1,
    );

    let overview = OverviewResponse {
        lifetime: lifetime.clone(),
        today,
        current_wpm,
        is_active,
        uptime_seconds: uptime,
        battery,
        productivity: ProductivityScore {
            daily: daily_score,
            weekly: 0.0,
            monthly: 0.0,
            lifetime: ProductivityScore::compute(
                lifetime.total_active_seconds,
                lifetime.total_keys,
                lifetime.total_sessions,
            ),
        },
    };
    Json(serde_json::to_value(overview).unwrap())
}

async fn keyboard(State(s): State<AppState>) -> Json<Value> {
    let lifetime = s.db.get_lifetime().unwrap_or_default();
    let today    = s.db.get_today().unwrap_or_default();
    Json(json!({
        "total_keys":        lifetime.total_keys,
        "today_keys":        today.keys,
        "total_left_clicks": lifetime.total_left_clicks,
        "total_right_clicks":lifetime.total_right_clicks,
    }))
}

async fn typing(State(s): State<AppState>) -> Json<Value> {
    let lifetime    = s.db.get_lifetime().unwrap_or_default();
    let today       = s.db.get_today().unwrap_or_default();
    let peak_wpm_10s = s.state.get_peak_wpm_10s();

    let resp = TypingResponse {
        avg_typing_wpm:  today.average_wpm,
        peak_wpm_1m:     today.max_wpm,
        peak_wpm_10s,
        highest_wpm_ever: lifetime.highest_wpm,
    };
    Json(serde_json::to_value(resp).unwrap())
}

async fn mouse(State(s): State<AppState>) -> Json<Value> {
    let lifetime = s.db.get_lifetime().unwrap_or_default();
    let today    = s.db.get_today().unwrap_or_default();
    Json(json!({
        "total_left_clicks":  lifetime.total_left_clicks,
        "total_right_clicks": lifetime.total_right_clicks,
        "today_left_clicks":  today.left_clicks,
        "today_right_clicks": today.right_clicks,
        "total_scroll":       lifetime.total_scroll,
        "today_scroll":       today.scroll_delta,
    }))
}

async fn battery(State(s): State<AppState>) -> Json<Value> {
    let latest  = s.db.get_latest_battery().unwrap_or(None);
    let history = s.db.get_battery_history().unwrap_or_default();
    Json(json!({ "latest": latest, "history": history }))
}

async fn uptime(State(s): State<AppState>) -> Json<Value> {
    let lifetime  = s.db.get_lifetime().unwrap_or_default();
    let current_s = uptime_seconds();
    Json(json!({
        "current_uptime_seconds": current_s,
        "total_reboots":          lifetime.total_reboots,
        "total_sleeps":           lifetime.total_sleeps,
        "total_wakes":            lifetime.total_wakes,
    }))
}

async fn sessions(State(s): State<AppState>) -> Json<Value> {
    let list     = s.db.get_recent_sessions(50).unwrap_or_default();
    let lifetime = s.db.get_lifetime().unwrap_or_default();
    Json(json!({
        "sessions":       list,
        "total_sessions": lifetime.total_sessions,
    }))
}

async fn achievements(State(s): State<AppState>) -> Json<Value> {
    let unlocked: std::collections::HashMap<String, i64> = s
        .db
        .get_unlocked_achievements()
        .unwrap_or_default()
        .into_iter()
        .collect();

    let list: Vec<Value> = all_achievements()
        .into_iter()
        .map(|a| {
            json!({
                "name":        a.name,
                "description": a.description,
                "unlocked_at": unlocked.get(a.name).copied(),
            })
        })
        .collect();
    Json(json!({ "achievements": list }))
}

async fn history_day(State(s): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(s.db.get_history_day().unwrap_or_default()).unwrap())
}

async fn history_week(State(s): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(s.db.get_history_week().unwrap_or_default()).unwrap())
}

async fn history_month(State(s): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(s.db.get_history_month().unwrap_or_default()).unwrap())
}

async fn history_year(State(s): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(s.db.get_history_year().unwrap_or_default()).unwrap())
}

// ── Static dashboard ──────────────────────────────────────────────────────────

async fn serve_dashboard(uri: Uri) -> impl IntoResponse {
    let raw = uri.path().trim_start_matches('/');
    let path = if raw.is_empty() { "index.html" } else { raw };

    match DASHBOARD.get_file(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path)
                .first_or_octet_stream()
                .to_string();
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .body(Body::from(file.contents()))
                .unwrap()
        }
        None => {
            // SPA fallback: unknown paths → index.html (client-side router handles it)
            let index = DASHBOARD.get_file("index.html")
                .map(|f| f.contents())
                .unwrap_or(b"Not found");
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                .body(Body::from(index))
                .unwrap()
        }
    }
}
