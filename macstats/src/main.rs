// Daemon modules (used by `macstats serve`)
mod accessibility;
mod aggregator;
mod api;
mod battery;
mod collector;
mod state;
mod system;

use anyhow::{bail, Context, Result};
use chrono::{Local, TimeZone, Utc};
use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;
use serde_json::Value;
use std::sync::Arc;

const API: &str        = "http://127.0.0.1:8421/api";
const BUNDLE_ID: &str  = "com.graycup.macstats";
const PLIST_LABEL: &str = BUNDLE_ID;

// ── CLI definition ────────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(name = "macstats", about = "MacStats — personal analytics for your Mac", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show today's metrics (default)
    Today,
    /// Keyboard analytics
    Keyboard,
    /// Typing speed analytics
    Typing,
    /// Mouse / trackpad analytics
    Mouse,
    /// Battery analytics
    Battery,
    /// Uptime and reboot stats
    Uptime,
    /// Activity sessions
    Sessions,
    /// Achievements
    Achievements,
    /// Export data
    Export {
        #[command(subcommand)]
        format: ExportCmd,
    },
    /// Manage the background daemon
    Daemon {
        #[command(subcommand)]
        action: DaemonCmd,
    },
    /// Install daemon and register with launchd (run once after first download)
    Install,
    /// Run the background daemon — called by launchd, not directly
    Serve,
    /// Open Accessibility settings and print instructions to grant permission
    Accessibility,
}

#[derive(Subcommand)]
enum ExportCmd { Json, Csv }

#[derive(Subcommand)]
enum DaemonCmd { Start, Stop, Restart, Status }

// ── Entry ─────────────────────────────────────────────────────────────────────

fn main() -> Result<()> {
    let cli = Cli::parse();

    // `serve` must block on the main thread (rdev CFRunLoop requirement)
    if matches!(cli.command, Some(Cmd::Serve) | None) {
        if matches!(cli.command, Some(Cmd::Serve)) {
            return run_serve();
        }
    }

    // All other commands are async (HTTP to daemon)
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run_cli(cli))
}

async fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        None | Some(Cmd::Today)       => cmd_overview().await,
        Some(Cmd::Keyboard)           => cmd_keyboard().await,
        Some(Cmd::Typing)             => cmd_typing().await,
        Some(Cmd::Mouse)              => cmd_mouse().await,
        Some(Cmd::Battery)            => cmd_battery().await,
        Some(Cmd::Uptime)             => cmd_uptime().await,
        Some(Cmd::Sessions)           => cmd_sessions().await,
        Some(Cmd::Achievements)       => cmd_achievements().await,
        Some(Cmd::Export { format: ExportCmd::Json }) => cmd_export_json().await,
        Some(Cmd::Export { format: ExportCmd::Csv  }) => cmd_export_csv().await,
        Some(Cmd::Daemon { action })  => cmd_daemon(action),
        Some(Cmd::Install)            => cmd_install(),
        Some(Cmd::Accessibility)      => cmd_accessibility(),
        Some(Cmd::Serve)              => unreachable!(),
    }
}

// ── Daemon (serve) ────────────────────────────────────────────────────────────

fn run_serve() -> Result<()> {
    use tracing_subscriber::{fmt, EnvFilter};

    fmt()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive("macstats=info".parse()?),
        )
        .init();

    tracing::info!("macstats daemon starting");

    let db_path = macstats_core::Database::default_path();
    tracing::info!("database: {}", db_path.display());
    let db = Arc::new(macstats_core::Database::open(&db_path)?);

    let state = Arc::new(state::SharedState::new());

    // Warm battery cache from DB
    {
        let s = state.clone();
        let d = db.clone();
        std::thread::spawn(move || {
            if let Ok(Some(stat)) = d.get_latest_battery() {
                *s.battery_cache.lock() = Some(stat);
            }
        });
    }

    // Start the API + aggregation immediately (tokio in background thread).
    // This means `macstats today` works even before accessibility is granted.
    let async_state = state.clone();
    let async_db    = db.clone();
    std::thread::Builder::new()
        .name("tokio".into())
        .spawn(move || {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime")
                .block_on(async_main(async_state, async_db));
        })?;

    // Blocks on main thread (rdev CFRunLoop).
    // If accessibility is not granted, rdev returns an error immediately —
    // collector::run_event_listener handles it by opening System Settings.
    // launchd (KeepAlive=true, ThrottleInterval=5) then restarts us.
    collector::run_event_listener(state);
    Ok(())
}

async fn async_main(state: Arc<state::SharedState>, db: Arc<macstats_core::Database>) {
    let app_state = api::AppState { db: db.clone(), state: state.clone() };
    tokio::join!(
        api::run_server(app_state),
        aggregator::run(state.clone(), db.clone()),
        battery::run(state.clone(), db.clone()),
        system::run(state, db),
    );
}

// ── HTTP helper ───────────────────────────────────────────────────────────────

async fn get(endpoint: &str) -> Result<Value> {
    let url = format!("{API}{endpoint}");
    reqwest::get(&url)
        .await
        .with_context(|| format!("cannot reach daemon at {url}\n  → run: macstats daemon start"))?
        .json::<Value>()
        .await
        .context("parsing response")
}

// ── CLI commands ──────────────────────────────────────────────────────────────

async fn cmd_overview() -> Result<()> {
    let v = get("/stats").await?;
    header("MacStats — Today");

    let lifetime = &v["lifetime"];
    let today    = &v["today"];

    section("Today");
    kv("Keys",         fmt_num(today["keys"].as_i64()));
    kv("Left Clicks",  fmt_num(today["left_clicks"].as_i64()));
    kv("Right Clicks", fmt_num(today["right_clicks"].as_i64()));
    kv("Active Time",  fmt_duration(today["active_seconds"].as_i64()));
    kv("Avg Typing WPM", fmt_f(today["average_wpm"].as_f64()));

    section("Lifetime");
    kv("Total Keys",   fmt_num(lifetime["total_keys"].as_i64()));
    kv("Total Clicks", fmt_num(Some(
        lifetime["total_left_clicks"].as_i64().unwrap_or(0)
        + lifetime["total_right_clicks"].as_i64().unwrap_or(0)
    )));
    kv("Active Time",  fmt_duration(lifetime["total_active_seconds"].as_i64()));
    kv("Peak WPM",     fmt_f(lifetime["highest_wpm"].as_f64()));
    kv("Sessions",     fmt_num(lifetime["total_sessions"].as_i64()));

    if let Some(bat) = v.get("battery").and_then(|b| if b.is_null() { None } else { Some(b) }) {
        section("Battery");
        kv("Charge",     fmt_f(bat["charge_percent"].as_f64()).to_string() + "%");
        kv("Health",     fmt_f(bat["health_percent"].as_f64()).to_string() + "%");
        kv("Cycles",     fmt_num(bat["cycle_count"].as_i64()));
        kv("Plugged In", if bat["is_charging"].as_bool().unwrap_or(false) { "Yes" } else { "No" });
    }

    println!();
    let active = v["is_active"].as_bool().unwrap_or(false);
    kv("Status", if active { "Active".green().to_string() } else { "Idle".yellow().to_string() });
    kv("Uptime", fmt_duration(v["uptime_seconds"].as_i64()));
    println!();
    println!("  Dashboard → {}", "http://localhost:8421".cyan());
    Ok(())
}

async fn cmd_keyboard() -> Result<()> {
    let v = get("/keyboard").await?;
    header("Keyboard Analytics");
    kv("Total Keys (lifetime)", fmt_num(v["total_keys"].as_i64()));
    kv("Today",                 fmt_num(v["today_keys"].as_i64()));
    Ok(())
}

async fn cmd_typing() -> Result<()> {
    let v = get("/typing").await?;
    header("Typing Analytics");
    kv("Avg Typing WPM",  fmt_f(v["avg_typing_wpm"].as_f64()));
    kv("Peak 10s WPM",    fmt_f(v["peak_wpm_10s"].as_f64()));
    kv("Peak 1m WPM",     fmt_f(v["peak_wpm_1m"].as_f64()));
    kv("All-time Peak",   fmt_f(v["highest_wpm_ever"].as_f64()));
    Ok(())
}

async fn cmd_mouse() -> Result<()> {
    let v = get("/mouse").await?;
    header("Mouse / Trackpad");
    kv("Left Clicks (lifetime)",  fmt_num(v["total_left_clicks"].as_i64()));
    kv("Right Clicks (lifetime)", fmt_num(v["total_right_clicks"].as_i64()));
    kv("Left Clicks (today)",     fmt_num(v["today_left_clicks"].as_i64()));
    kv("Right Clicks (today)",    fmt_num(v["today_right_clicks"].as_i64()));
    kv("Scroll (lifetime)",       fmt_f(v["total_scroll"].as_f64()) + " units");
    Ok(())
}

async fn cmd_battery() -> Result<()> {
    let v = get("/battery").await?;
    header("Battery");
    if let Some(b) = v.get("latest").and_then(|b| if b.is_null() { None } else { Some(b) }) {
        kv("Charge",      fmt_f(b["charge_percent"].as_f64()) + "%");
        kv("Health",      fmt_f(b["health_percent"].as_f64()) + "%");
        kv("Cycles",      fmt_num(b["cycle_count"].as_i64()));
        kv("Plugged In",  if b["is_charging"].as_bool().unwrap_or(false) { "Yes" } else { "No" });
    } else {
        println!("  {}", "No battery data yet (daemon samples every 5 min)".dimmed());
    }
    Ok(())
}

async fn cmd_uptime() -> Result<()> {
    let v = get("/uptime").await?;
    header("Uptime");
    kv("Current Uptime", fmt_duration(v["current_uptime_seconds"].as_i64()));
    kv("Total Reboots",  fmt_num(v["total_reboots"].as_i64()));
    kv("Total Sleeps",   fmt_num(v["total_sleeps"].as_i64()));
    kv("Total Wakes",    fmt_num(v["total_wakes"].as_i64()));
    Ok(())
}

async fn cmd_sessions() -> Result<()> {
    let v = get("/sessions").await?;
    header("Activity Sessions");
    kv("Total Sessions", fmt_num(v["total_sessions"].as_i64()));
    println!();
    if let Some(sessions) = v["sessions"].as_array() {
        println!("  {:<26} {:<26} {:>10} {:>8}",
            "Start".bold(), "End".bold(), "Duration".bold(), "Keys".bold());
        println!("  {}", "─".repeat(74).dimmed());
        for s in sessions.iter().take(20) {
            let start = fmt_ts(s["start_time"].as_i64());
            let end   = s["end_time"].as_i64()
                .map(|t| fmt_ts(Some(t)))
                .unwrap_or_else(|| "active".green().to_string());
            let dur   = s["end_time"].as_i64()
                .and_then(|e| s["start_time"].as_i64().map(|st| e - st))
                .map(|d| fmt_duration(Some(d)))
                .unwrap_or_else(|| "—".into());
            let keys  = fmt_num(s["keys"].as_i64());
            println!("  {:<26} {:<26} {:>10} {:>8}", start, end, dur, keys);
        }
    }
    Ok(())
}

async fn cmd_achievements() -> Result<()> {
    let v = get("/achievements").await?;
    header("Achievements");
    if let Some(list) = v["achievements"].as_array() {
        for a in list {
            let unlocked = a["unlocked_at"].as_i64();
            let icon = if unlocked.is_some() { "✓".green().to_string() } else { "○".dimmed().to_string() };
            let name = a["name"].as_str().unwrap_or("");
            let desc = a["description"].as_str().unwrap_or("");
            let when = unlocked
                .map(|ts| format!("  {}", fmt_ts(Some(ts)).dimmed().to_string()))
                .unwrap_or_default();
            println!("  {} {:<24} {}{}", icon, name.bold(), desc.dimmed(), when);
        }
    }
    Ok(())
}

async fn cmd_export_json() -> Result<()> {
    let (stats, month, year, bat, ach) = tokio::join!(
        get("/stats"), get("/history/month"), get("/history/year"),
        get("/battery"), get("/achievements"),
    );
    let export = serde_json::json!({
        "exported_at": Utc::now().to_rfc3339(),
        "stats": stats?, "history_month": month?, "history_year": year?,
        "battery": bat?, "achievements": ach?,
    });
    println!("{}", serde_json::to_string_pretty(&export)?);
    Ok(())
}

async fn cmd_export_csv() -> Result<()> {
    let month = get("/history/month").await?;
    println!("date,keys,left_clicks,right_clicks,scroll_delta,active_seconds,average_wpm,max_wpm");
    if let Some(rows) = month.as_array() {
        for row in rows {
            println!("{},{},{},{},{},{},{},{}",
                row["date"].as_str().unwrap_or(""),
                row["keys"].as_i64().unwrap_or(0),
                row["left_clicks"].as_i64().unwrap_or(0),
                row["right_clicks"].as_i64().unwrap_or(0),
                row["scroll_delta"].as_f64().unwrap_or(0.0),
                row["active_seconds"].as_i64().unwrap_or(0),
                row["average_wpm"].as_f64().unwrap_or(0.0),
                row["max_wpm"].as_f64().unwrap_or(0.0),
            );
        }
    }
    Ok(())
}

fn cmd_daemon(action: DaemonCmd) -> Result<()> {
    let plist = plist_path();
    match action {
        DaemonCmd::Start => {
            run_cmd("launchctl", &["load", "-w", &plist])?;
            println!("daemon started");
        }
        DaemonCmd::Stop => {
            run_cmd("launchctl", &["unload", &plist])?;
            println!("daemon stopped");
        }
        DaemonCmd::Restart => {
            let _ = run_cmd("launchctl", &["unload", &plist]);
            run_cmd("launchctl", &["load", "-w", &plist])?;
            println!("daemon restarted");
        }
        DaemonCmd::Status => {
            let out = std::process::Command::new("launchctl")
                .args(["list", PLIST_LABEL])
                .output()?;
            if out.status.success() {
                println!("{}", String::from_utf8_lossy(&out.stdout));
            } else {
                println!("{}", "daemon not loaded".yellow());
                println!("  run: macstats daemon start");
            }
        }
    }
    Ok(())
}

/// Path to the .app bundle (the thing users add in System Settings).
fn app_bundle_path() -> String {
    expand_tilde("~/.local/bin/MacStats.app")
}

/// Path to the executable inside the bundle (what launchd runs).
fn bundle_exe_path() -> String {
    format!("{}/Contents/MacOS/macstats", app_bundle_path())
}

fn cmd_install() -> Result<()> {
    let src = std::env::current_exe()
        .context("cannot determine own path")?;

    // Create MacStats.app bundle structure.
    let app   = app_bundle_path();
    let macos = format!("{app}/Contents/MacOS");
    let exe   = bundle_exe_path();

    std::fs::create_dir_all(&macos).context("create MacStats.app/Contents/MacOS")?;

    // Symlink ~/.local/bin/macstats → inside the bundle so `macstats` works on PATH.
    let symlink = expand_tilde("~/.local/bin/macstats");
    let _ = std::fs::remove_file(&symlink);
    std::os::unix::fs::symlink(&exe, &symlink).context("create ~/.local/bin/macstats symlink")?;

    // Write Info.plist — the bundle ID is what TCC remembers, not the path.
    let info_plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>{BUNDLE_ID}</string>
  <key>CFBundleName</key>
  <string>MacStats</string>
  <key>CFBundleDisplayName</key>
  <string>MacStats</string>
  <key>CFBundleExecutable</key>
  <string>macstats</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSAccessibilityUsageDescription</key>
  <string>MacStats counts keystrokes and clicks to show your productivity stats.</string>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
"#
    );
    std::fs::write(format!("{app}/Contents/Info.plist"), info_plist)
        .context("write Info.plist")?;

    // Copy binary into the bundle.
    std::fs::copy(&src, &exe).context("copy binary into bundle")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))
            .context("chmod +x")?;
    }

    // Sign with an identifier-based designated requirement so TCC recognises the
    // bundle by ID across rebuilds — not by binary hash (which changes every build).
    let dr = format!("=designated => identifier \"{BUNDLE_ID}\"");
    match std::process::Command::new("codesign")
        .args(["--force", "--deep", "--sign", "-", "--requirements", &dr, &app])
        .output()
    {
        Ok(o) if o.status.success() => println!("Signed  → {app}"),
        _ => eprintln!("  (codesign skipped — install Xcode Command Line Tools if tap fails)"),
    }

    // Write launchd plist pointing at the bundle executable.
    let plist_dir  = expand_tilde("~/Library/LaunchAgents");
    let plist_file = plist_path();
    std::fs::create_dir_all(&plist_dir).context("create LaunchAgents dir")?;

    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{BUNDLE_ID}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>serve</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardOutPath</key>
  <string>/tmp/macstats.log</string>
  <key>StandardErrorPath</key>
  <string>/tmp/macstats.err</string>
  <key>ProcessType</key>
  <string>Background</string>
  <key>ThrottleInterval</key>
  <integer>5</integer>
</dict>
</plist>
"#
    );
    std::fs::write(&plist_file, plist).context("write plist")?;
    println!("Wrote   → {plist_file}");

    // Unload any previous version (ignore errors), then load.
    let _ = std::process::Command::new("launchctl").args(["unload", &plist_file]).output();
    run_cmd("launchctl", &["load", "-w", &plist_file])?;

    println!();
    println!("  {} MacStats installed!", "✓".green().bold());
    println!();
    print_accessibility_instructions(&app);
    Ok(())
}

fn cmd_accessibility() -> Result<()> {
    let app = app_bundle_path();

    let ax = crate::accessibility::is_trusted();
    let im = crate::accessibility::input_monitoring_granted();

    if ax && im {
        println!("  {} Both permissions granted — tracking is active.", "✓".green().bold());
        return Ok(());
    }

    if !ax { crate::accessibility::request_access(); }
    if !im { crate::accessibility::request_input_monitoring(); }

    print_accessibility_instructions(&app);
    Ok(())
}

fn print_accessibility_instructions(app_path: &str) {
    println!("  {}", "Two permissions required (both under Privacy & Security):".bold());
    println!();
    println!("  1. {} → add {} → toggle ON",
        "Accessibility".cyan().bold(), app_path);
    println!("  2. {} → add {} → toggle ON",
        "Input Monitoring".cyan().bold(), app_path);
    println!();
    println!("  Input Monitoring is what rdev actually needs to receive");
    println!("  keystroke and click events on macOS Sonoma / Sequoia.");
    println!();
    println!("  macOS remembers by bundle ID ({BUNDLE_ID}),");
    println!("  so you only need to do this once — even after updates.");
    println!();
    println!("  After granting both:  macstats daemon restart");
    println!("  Dashboard → {}", "http://localhost:8421".cyan());
}

// ── Display helpers ───────────────────────────────────────────────────────────

fn header(title: &str) {
    println!();
    println!("  {}", title.bold().white());
    println!("  {}", "─".repeat(title.len() + 2).dimmed());
}

fn section(title: &str) {
    println!();
    println!("  {}", title.bold().cyan());
}

fn kv(key: &str, val: impl std::fmt::Display) {
    println!("  {:<22} {}", format!("{key}:").dimmed(), val);
}

fn fmt_num(n: Option<i64>) -> String {
    match n {
        None | Some(0) => "—".to_string(),
        Some(n) => {
            let s = n.to_string();
            let mut out = String::new();
            for (i, c) in s.chars().rev().enumerate() {
                if i > 0 && i % 3 == 0 { out.push(','); }
                out.push(c);
            }
            out.chars().rev().collect()
        }
    }
}

fn fmt_f(f: Option<f64>) -> String {
    match f {
        None => "—".to_string(),
        Some(v) if v == 0.0 => "—".to_string(),
        Some(v) => format!("{:.1}", v),
    }
}

fn fmt_duration(secs: Option<i64>) -> String {
    match secs {
        None | Some(0) => "—".to_string(),
        Some(s) => {
            let h = s / 3600;
            let m = (s % 3600) / 60;
            let s = s % 60;
            if h > 0 { format!("{h}h {m:02}m") }
            else if m > 0 { format!("{m}m {s:02}s") }
            else { format!("{s}s") }
        }
    }
}

fn fmt_ts(ts: Option<i64>) -> String {
    ts.and_then(|t| Local.timestamp_opt(t, 0).single())
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "—".to_string())
}

// ── System helpers ────────────────────────────────────────────────────────────

fn plist_path() -> String {
    format!(
        "{}/Library/LaunchAgents/{PLIST_LABEL}.plist",
        std::env::var("HOME").unwrap_or_default()
    )
}

fn run_cmd(prog: &str, args: &[&str]) -> Result<()> {
    let status = std::process::Command::new(prog).args(args).status()?;
    if !status.success() {
        bail!("{prog} exited with {status}");
    }
    Ok(())
}

fn expand_tilde(path: &str) -> String {
    if path.starts_with("~/") {
        format!("{}{}", std::env::var("HOME").unwrap_or_default(), &path[1..])
    } else {
        path.to_string()
    }
}
