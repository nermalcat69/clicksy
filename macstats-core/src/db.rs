use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{Datelike, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use tracing::info;

use crate::models::*;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("create db directory")?;
        }
        let conn = Connection::open(path).context("open sqlite db")?;
        let db = Self { conn: Mutex::new(conn) };
        db.init()?;
        Ok(db)
    }

    pub fn default_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("MacStats")
            .join("macstats.db")
    }

    fn init(&self) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        conn.execute_batch(SCHEMA)?;
        // Seed lifetime row if first run
        conn.execute(
            "INSERT OR IGNORE INTO lifetime_stats (id, first_install_date, last_boot_time) \
             VALUES (1, unixepoch('now'), 0)",
            [],
        )?;
        info!("database initialised");
        Ok(())
    }

    // ── Minute flush ──────────────────────────────────────────────────────────

    pub fn upsert_minute(&self, stat: &MinuteStat) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO minute_stats \
             (timestamp, keys, left_clicks, right_clicks, scroll_delta, \
              active_seconds, average_wpm, max_wpm) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8) \
             ON CONFLICT(timestamp) DO UPDATE SET \
             keys=keys+excluded.keys, \
             left_clicks=left_clicks+excluded.left_clicks, \
             right_clicks=right_clicks+excluded.right_clicks, \
             scroll_delta=scroll_delta+excluded.scroll_delta, \
             active_seconds=active_seconds+excluded.active_seconds, \
             average_wpm=excluded.average_wpm, \
             max_wpm=MAX(max_wpm, excluded.max_wpm)",
            params![
                stat.timestamp, stat.keys, stat.left_clicks, stat.right_clicks,
                stat.scroll_delta, stat.active_seconds, stat.average_wpm, stat.max_wpm,
            ],
        )?;
        Ok(())
    }

    // ── Lifetime update (called every minute) ────────────────────────────────

    pub fn update_lifetime(&self, stat: &MinuteStat) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE lifetime_stats SET \
             total_keys          = total_keys          + ?1, \
             total_left_clicks   = total_left_clicks   + ?2, \
             total_right_clicks  = total_right_clicks  + ?3, \
             total_scroll        = total_scroll        + ?4, \
             total_active_seconds= total_active_seconds+ ?5, \
             highest_wpm         = MAX(highest_wpm, ?6) \
             WHERE id = 1",
            params![
                stat.keys, stat.left_clicks, stat.right_clicks,
                stat.scroll_delta, stat.active_seconds, stat.max_wpm,
            ],
        )?;
        Ok(())
    }

    pub fn increment_lifetime_sessions(&self) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET total_sessions = total_sessions + 1 WHERE id = 1",
            [],
        )?;
        Ok(())
    }

    pub fn increment_reboots(&self) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET total_reboots = total_reboots + 1 WHERE id = 1",
            [],
        )?;
        Ok(())
    }

    pub fn record_sleep(&self) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET total_sleeps = total_sleeps + 1 WHERE id = 1",
            [],
        )?;
        Ok(())
    }

    pub fn record_wake(&self) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET total_wakes = total_wakes + 1 WHERE id = 1",
            [],
        )?;
        Ok(())
    }

    pub fn update_last_boot(&self, boot_ts: i64) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET last_boot_time = ?1 WHERE id = 1",
            params![boot_ts],
        )?;
        Ok(())
    }

    pub fn update_fastest_day(&self, keys: i64) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE lifetime_stats SET fastest_day_keys = MAX(fastest_day_keys, ?1) WHERE id = 1",
            params![keys],
        )?;
        Ok(())
    }

    // ── Rollups ───────────────────────────────────────────────────────────────

    /// Aggregate minute rows older than 7d into hourly rows, then delete them.
    pub fn rollup_hourly(&self) -> Result<()> {
        let conn = self.conn.lock();
        let cutoff = Utc::now().timestamp() - 7 * 86400;
        conn.execute_batch(&format!(
            "INSERT INTO hourly_stats \
             (timestamp, keys, left_clicks, right_clicks, scroll_delta, \
              active_seconds, average_wpm, max_wpm) \
             SELECT \
               (timestamp / 3600) * 3600 AS hr, \
               SUM(keys), SUM(left_clicks), SUM(right_clicks), \
               SUM(scroll_delta), SUM(active_seconds), \
               AVG(average_wpm), MAX(max_wpm) \
             FROM minute_stats \
             WHERE timestamp < {cutoff} \
             GROUP BY hr \
             ON CONFLICT(timestamp) DO UPDATE SET \
               keys=keys+excluded.keys, \
               left_clicks=left_clicks+excluded.left_clicks, \
               right_clicks=right_clicks+excluded.right_clicks, \
               scroll_delta=scroll_delta+excluded.scroll_delta, \
               active_seconds=active_seconds+excluded.active_seconds, \
               average_wpm=excluded.average_wpm, \
               max_wpm=MAX(max_wpm, excluded.max_wpm); \
             DELETE FROM minute_stats WHERE timestamp < {cutoff};"
        ))?;
        Ok(())
    }

    /// Aggregate hourly rows older than 30d into daily rows.
    pub fn rollup_daily(&self) -> Result<()> {
        let conn = self.conn.lock();
        let cutoff = Utc::now().timestamp() - 30 * 86400;
        conn.execute_batch(&format!(
            "INSERT INTO daily_stats \
             (date, keys, left_clicks, right_clicks, scroll_delta, \
              active_seconds, average_wpm, max_wpm) \
             SELECT \
               date(timestamp, 'unixepoch') AS d, \
               SUM(keys), SUM(left_clicks), SUM(right_clicks), \
               SUM(scroll_delta), SUM(active_seconds), \
               AVG(average_wpm), MAX(max_wpm) \
             FROM hourly_stats \
             WHERE timestamp < {cutoff} \
             GROUP BY d \
             ON CONFLICT(date) DO UPDATE SET \
               keys=keys+excluded.keys, \
               left_clicks=left_clicks+excluded.left_clicks, \
               right_clicks=right_clicks+excluded.right_clicks, \
               scroll_delta=scroll_delta+excluded.scroll_delta, \
               active_seconds=active_seconds+excluded.active_seconds, \
               average_wpm=excluded.average_wpm, \
               max_wpm=MAX(max_wpm, excluded.max_wpm); \
             DELETE FROM hourly_stats WHERE timestamp < {cutoff};"
        ))?;
        Ok(())
    }

    /// Aggregate daily rows older than 12 months into monthly rows.
    pub fn rollup_monthly(&self) -> Result<()> {
        let conn = self.conn.lock();
        let now = Utc::now();
        let cutoff_date = format!(
            "{}-{:02}-01",
            if now.month() > 12 { now.year() + 1 } else { now.year() },
            // 12 months ago
            {
                let m = now.month() as i32 - 12;
                if m <= 0 { (m + 12) as u32 } else { m as u32 }
            }
        );
        conn.execute_batch(&format!(
            "INSERT INTO monthly_stats \
             (month, keys, left_clicks, right_clicks, scroll_delta, \
              active_seconds, average_wpm, max_wpm) \
             SELECT \
               strftime('%Y-%m', date) AS mo, \
               SUM(keys), SUM(left_clicks), SUM(right_clicks), \
               SUM(scroll_delta), SUM(active_seconds), \
               AVG(average_wpm), MAX(max_wpm) \
             FROM daily_stats \
             WHERE date < '{cutoff_date}' \
             GROUP BY mo \
             ON CONFLICT(month) DO UPDATE SET \
               keys=keys+excluded.keys, \
               left_clicks=left_clicks+excluded.left_clicks, \
               right_clicks=right_clicks+excluded.right_clicks, \
               scroll_delta=scroll_delta+excluded.scroll_delta, \
               active_seconds=active_seconds+excluded.active_seconds, \
               average_wpm=excluded.average_wpm, \
               max_wpm=MAX(max_wpm, excluded.max_wpm); \
             DELETE FROM daily_stats WHERE date < '{cutoff_date}';"
        ))?;
        Ok(())
    }

    pub fn vacuum(&self) -> Result<()> {
        self.conn.lock().execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
        Ok(())
    }

    // ── Queries ───────────────────────────────────────────────────────────────

    pub fn get_lifetime(&self) -> Result<LifetimeStat> {
        let conn = self.conn.lock();
        let stat = conn.query_row(
            "SELECT total_keys, total_left_clicks, total_right_clicks, total_scroll, \
             total_active_seconds, total_idle_seconds, total_sessions, total_reboots, \
             total_sleeps, total_wakes, highest_wpm, fastest_day_keys, \
             first_install_date, last_boot_time \
             FROM lifetime_stats WHERE id = 1",
            [],
            |row| {
                Ok(LifetimeStat {
                    total_keys: row.get(0)?,
                    total_left_clicks: row.get(1)?,
                    total_right_clicks: row.get(2)?,
                    total_scroll: row.get(3)?,
                    total_active_seconds: row.get(4)?,
                    total_idle_seconds: row.get(5)?,
                    total_sessions: row.get(6)?,
                    total_reboots: row.get(7)?,
                    total_sleeps: row.get(8)?,
                    total_wakes: row.get(9)?,
                    highest_wpm: row.get(10)?,
                    fastest_day_keys: row.get(11)?,
                    first_install_date: row.get(12)?,
                    last_boot_time: row.get(13)?,
                })
            },
        )?;
        Ok(stat)
    }

    pub fn get_today(&self) -> Result<DailyStat> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let conn = self.conn.lock();

        // Sum up today's minute_stats (still in rolling window)
        let row: Option<(i64, i64, i64, f64, i64, f64, f64)> = conn
            .query_row(
                "SELECT SUM(keys), SUM(left_clicks), SUM(right_clicks), \
                 SUM(scroll_delta), SUM(active_seconds), AVG(average_wpm), MAX(max_wpm) \
                 FROM minute_stats \
                 WHERE date(timestamp, 'unixepoch', 'localtime') = ?1",
                params![today],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
            )
            .ok();

        // Also check daily_stats in case rollup already happened
        let daily: Option<DailyStat> = conn
            .query_row(
                "SELECT date, keys, left_clicks, right_clicks, scroll_delta, \
                 active_seconds, average_wpm, max_wpm FROM daily_stats WHERE date = ?1",
                params![today],
                |row| {
                    Ok(DailyStat {
                        date: row.get(0)?,
                        keys: row.get(1)?,
                        left_clicks: row.get(2)?,
                        right_clicks: row.get(3)?,
                        scroll_delta: row.get(4)?,
                        active_seconds: row.get(5)?,
                        average_wpm: row.get(6)?,
                        max_wpm: row.get(7)?,
                    })
                },
            )
            .ok();

        let minute_stat = row.map(|(k, lc, rc, sc, ac, aw, mw)| DailyStat {
            date: today.clone(),
            keys: k,
            left_clicks: lc,
            right_clicks: rc,
            scroll_delta: sc,
            active_seconds: ac,
            average_wpm: aw,
            max_wpm: mw,
        });

        Ok(match (daily, minute_stat) {
            (Some(mut d), Some(m)) => {
                d.keys += m.keys;
                d.left_clicks += m.left_clicks;
                d.right_clicks += m.right_clicks;
                d.scroll_delta += m.scroll_delta;
                d.active_seconds += m.active_seconds;
                d
            }
            (Some(d), None) => d,
            (None, Some(m)) => m,
            (None, None) => DailyStat { date: today, ..Default::default() },
        })
    }

    pub fn get_history_day(&self) -> Result<Vec<HourlyStat>> {
        let since = Utc::now().timestamp() - 86400;
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT timestamp, keys, left_clicks, right_clicks, scroll_delta, \
             active_seconds, average_wpm, max_wpm \
             FROM minute_stats WHERE timestamp >= ?1 ORDER BY timestamp",
        )?;
        let rows = stmt.query_map(params![since], |row| {
            Ok(HourlyStat {
                timestamp: row.get(0)?,
                keys: row.get(1)?,
                left_clicks: row.get(2)?,
                right_clicks: row.get(3)?,
                scroll_delta: row.get(4)?,
                active_seconds: row.get(5)?,
                average_wpm: row.get(6)?,
                max_wpm: row.get(7)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_history_week(&self) -> Result<Vec<HourlyStat>> {
        let since = Utc::now().timestamp() - 7 * 86400;
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT timestamp, keys, left_clicks, right_clicks, scroll_delta, \
             active_seconds, average_wpm, max_wpm \
             FROM hourly_stats WHERE timestamp >= ?1 \
             UNION ALL \
             SELECT timestamp, keys, left_clicks, right_clicks, scroll_delta, \
             active_seconds, average_wpm, max_wpm \
             FROM minute_stats WHERE timestamp >= ?1 \
             ORDER BY timestamp",
        )?;
        let rows = stmt.query_map(params![since, since], |row| {
            Ok(HourlyStat {
                timestamp: row.get(0)?,
                keys: row.get(1)?,
                left_clicks: row.get(2)?,
                right_clicks: row.get(3)?,
                scroll_delta: row.get(4)?,
                active_seconds: row.get(5)?,
                average_wpm: row.get(6)?,
                max_wpm: row.get(7)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_history_month(&self) -> Result<Vec<DailyStat>> {
        let since_date = (Utc::now() - chrono::Duration::days(30))
            .format("%Y-%m-%d")
            .to_string();
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT date, keys, left_clicks, right_clicks, scroll_delta, \
             active_seconds, average_wpm, max_wpm \
             FROM daily_stats WHERE date >= ?1 ORDER BY date",
        )?;
        let rows = stmt.query_map(params![since_date], |row| {
            Ok(DailyStat {
                date: row.get(0)?,
                keys: row.get(1)?,
                left_clicks: row.get(2)?,
                right_clicks: row.get(3)?,
                scroll_delta: row.get(4)?,
                active_seconds: row.get(5)?,
                average_wpm: row.get(6)?,
                max_wpm: row.get(7)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_history_year(&self) -> Result<Vec<MonthlyStat>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT month, keys, left_clicks, right_clicks, scroll_delta, \
             active_seconds, average_wpm, max_wpm \
             FROM monthly_stats ORDER BY month DESC LIMIT 12",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(MonthlyStat {
                month: row.get(0)?,
                keys: row.get(1)?,
                left_clicks: row.get(2)?,
                right_clicks: row.get(3)?,
                scroll_delta: row.get(4)?,
                active_seconds: row.get(5)?,
                average_wpm: row.get(6)?,
                max_wpm: row.get(7)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_recent_sessions(&self, limit: i64) -> Result<Vec<Session>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, start_time, end_time, keys, left_clicks, right_clicks \
             FROM sessions ORDER BY start_time DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(Session {
                id: row.get(0)?,
                start_time: row.get(1)?,
                end_time: row.get(2)?,
                keys: row.get(3)?,
                left_clicks: row.get(4)?,
                right_clicks: row.get(5)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn start_session(&self, start_time: i64) -> Result<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO sessions (start_time, keys, left_clicks, right_clicks) VALUES (?1, 0, 0, 0)",
            params![start_time],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn end_session(&self, id: i64, end_time: i64, keys: i64, left_clicks: i64, right_clicks: i64) -> Result<()> {
        self.conn.lock().execute(
            "UPDATE sessions SET end_time=?1, keys=?2, left_clicks=?3, right_clicks=?4 WHERE id=?5",
            params![end_time, keys, left_clicks, right_clicks, id],
        )?;
        Ok(())
    }

    pub fn insert_battery(&self, stat: &BatteryStat) -> Result<()> {
        self.conn.lock().execute(
            "INSERT INTO battery_stats \
             (timestamp, cycle_count, health_percent, max_capacity_wh, is_charging, charge_percent) \
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                stat.timestamp,
                stat.cycle_count,
                stat.health_percent,
                stat.max_capacity_wh,
                stat.is_charging as i64,
                stat.charge_percent,
            ],
        )?;
        Ok(())
    }

    pub fn get_latest_battery(&self) -> Result<Option<BatteryStat>> {
        let conn = self.conn.lock();
        let result = conn.query_row(
            "SELECT timestamp, cycle_count, health_percent, max_capacity_wh, \
             is_charging, charge_percent \
             FROM battery_stats ORDER BY timestamp DESC LIMIT 1",
            [],
            |row| {
                Ok(BatteryStat {
                    timestamp: row.get(0)?,
                    cycle_count: row.get(1)?,
                    health_percent: row.get(2)?,
                    max_capacity_wh: row.get(3)?,
                    is_charging: row.get::<_, i64>(4)? != 0,
                    charge_percent: row.get(5)?,
                })
            },
        );
        match result {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn get_battery_history(&self) -> Result<Vec<BatteryStat>> {
        let since = Utc::now().timestamp() - 30 * 86400;
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT timestamp, cycle_count, health_percent, max_capacity_wh, \
             is_charging, charge_percent \
             FROM battery_stats WHERE timestamp >= ?1 ORDER BY timestamp",
        )?;
        let rows = stmt.query_map(params![since], |row| {
            Ok(BatteryStat {
                timestamp: row.get(0)?,
                cycle_count: row.get(1)?,
                health_percent: row.get(2)?,
                max_capacity_wh: row.get(3)?,
                is_charging: row.get::<_, i64>(4)? != 0,
                charge_percent: row.get(5)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_unlocked_achievements(&self) -> Result<Vec<(String, i64)>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare("SELECT name, unlocked_at FROM achievements ORDER BY unlocked_at")?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn unlock_achievement(&self, name: &str) -> Result<()> {
        self.conn.lock().execute(
            "INSERT OR IGNORE INTO achievements (name, unlocked_at) VALUES (?1, unixepoch('now'))",
            params![name],
        )?;
        Ok(())
    }

    pub fn check_and_unlock_achievements(&self, lifetime: &LifetimeStat) -> Result<()> {
        let key_thresholds: &[(&str, i64)] = &[
            ("First Keys", 1_000),
            ("Typist", 10_000),
            ("Power Typist", 100_000),
            ("Million Keys", 1_000_000),
            ("Ten Million Keys", 10_000_000),
        ];
        for (name, threshold) in key_thresholds {
            if lifetime.total_keys >= *threshold {
                self.unlock_achievement(name)?;
            }
        }

        let total_clicks = lifetime.total_left_clicks + lifetime.total_right_clicks;
        let click_thresholds: &[(&str, i64)] = &[
            ("Centurion Clicks", 100),
            ("Click Master", 10_000),
            ("Click Legend", 1_000_000),
        ];
        for (name, threshold) in click_thresholds {
            if total_clicks >= *threshold {
                self.unlock_achievement(name)?;
            }
        }

        if lifetime.highest_wpm >= 100.0 {
            self.unlock_achievement("Speed Demon")?;
        }

        let days_active = {
            let conn = self.conn.lock();
            conn.query_row(
                "SELECT COUNT(DISTINCT date) FROM daily_stats",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
        };
        if days_active >= 7   { self.unlock_achievement("First Week")?; }
        if days_active >= 100 { self.unlock_achievement("Century")?; }
        if days_active >= 365 { self.unlock_achievement("Year One")?; }

        Ok(())
    }
}

// ── Schema ─────────────────────────────────────────────────────────────────

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS minute_stats (
    timestamp      INTEGER PRIMARY KEY,
    keys           INTEGER NOT NULL DEFAULT 0,
    left_clicks    INTEGER NOT NULL DEFAULT 0,
    right_clicks   INTEGER NOT NULL DEFAULT 0,
    scroll_delta   REAL    NOT NULL DEFAULT 0.0,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    average_wpm    REAL    NOT NULL DEFAULT 0.0,
    max_wpm        REAL    NOT NULL DEFAULT 0.0
);
CREATE TABLE IF NOT EXISTS hourly_stats (
    timestamp      INTEGER PRIMARY KEY,
    keys           INTEGER NOT NULL DEFAULT 0,
    left_clicks    INTEGER NOT NULL DEFAULT 0,
    right_clicks   INTEGER NOT NULL DEFAULT 0,
    scroll_delta   REAL    NOT NULL DEFAULT 0.0,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    average_wpm    REAL    NOT NULL DEFAULT 0.0,
    max_wpm        REAL    NOT NULL DEFAULT 0.0
);
CREATE TABLE IF NOT EXISTS daily_stats (
    date           TEXT    PRIMARY KEY,
    keys           INTEGER NOT NULL DEFAULT 0,
    left_clicks    INTEGER NOT NULL DEFAULT 0,
    right_clicks   INTEGER NOT NULL DEFAULT 0,
    scroll_delta   REAL    NOT NULL DEFAULT 0.0,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    average_wpm    REAL    NOT NULL DEFAULT 0.0,
    max_wpm        REAL    NOT NULL DEFAULT 0.0
);
CREATE TABLE IF NOT EXISTS monthly_stats (
    month          TEXT    PRIMARY KEY,
    keys           INTEGER NOT NULL DEFAULT 0,
    left_clicks    INTEGER NOT NULL DEFAULT 0,
    right_clicks   INTEGER NOT NULL DEFAULT 0,
    scroll_delta   REAL    NOT NULL DEFAULT 0.0,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    average_wpm    REAL    NOT NULL DEFAULT 0.0,
    max_wpm        REAL    NOT NULL DEFAULT 0.0
);
CREATE TABLE IF NOT EXISTS battery_stats (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp       INTEGER NOT NULL,
    cycle_count     INTEGER,
    health_percent  REAL,
    max_capacity_wh REAL,
    is_charging     INTEGER NOT NULL DEFAULT 0,
    charge_percent  REAL
);
CREATE TABLE IF NOT EXISTS sessions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    start_time   INTEGER NOT NULL,
    end_time     INTEGER,
    keys         INTEGER NOT NULL DEFAULT 0,
    left_clicks  INTEGER NOT NULL DEFAULT 0,
    right_clicks INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS achievements (
    name         TEXT    PRIMARY KEY,
    unlocked_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS lifetime_stats (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),
    total_keys           INTEGER NOT NULL DEFAULT 0,
    total_left_clicks    INTEGER NOT NULL DEFAULT 0,
    total_right_clicks   INTEGER NOT NULL DEFAULT 0,
    total_scroll         REAL    NOT NULL DEFAULT 0.0,
    total_active_seconds INTEGER NOT NULL DEFAULT 0,
    total_idle_seconds   INTEGER NOT NULL DEFAULT 0,
    total_sessions       INTEGER NOT NULL DEFAULT 0,
    total_reboots        INTEGER NOT NULL DEFAULT 0,
    total_sleeps         INTEGER NOT NULL DEFAULT 0,
    total_wakes          INTEGER NOT NULL DEFAULT 0,
    highest_wpm          REAL    NOT NULL DEFAULT 0.0,
    fastest_day_keys     INTEGER NOT NULL DEFAULT 0,
    first_install_date   INTEGER NOT NULL DEFAULT 0,
    last_boot_time       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_minute_ts  ON minute_stats (timestamp);
CREATE INDEX IF NOT EXISTS idx_hourly_ts  ON hourly_stats  (timestamp);
CREATE INDEX IF NOT EXISTS idx_daily_date ON daily_stats   (date);
CREATE INDEX IF NOT EXISTS idx_battery_ts ON battery_stats (timestamp);
";
