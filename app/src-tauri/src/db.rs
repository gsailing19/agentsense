use rusqlite::{Connection, Result};
use std::path::Path;

pub fn init_db(data_dir: &Path) -> Result<Connection> {
    std::fs::create_dir_all(data_dir).ok();
    let db_path = data_dir.join("agentsense.db");
    let conn = Connection::open(&db_path)?;

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS scan_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            scanned_at TEXT NOT NULL,
            scan_status TEXT NOT NULL DEFAULT 'running',
            total_agents INTEGER DEFAULT 0,
            total_skills INTEGER DEFAULT 0,
            total_mcp INTEGER DEFAULT 0,
            epoch INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS user_feedback (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recommendation_id TEXT NOT NULL,
            action TEXT NOT NULL CHECK(action IN ('liked','dismissed','installed')),
            github_url TEXT,
            category TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            undone INTEGER DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS app_config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )?;

    // Migration: add ended_at column if missing
    migrate(&conn)?;

    // Clean up any orphaned 'running' scan_log rows (crashed before completion)
    cleanup_orphaned_scans(&conn)?;

    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    // Check if ended_at column exists
    let has_col: bool = conn
        .prepare("SELECT COUNT(*) FROM pragma_table_info('scan_log') WHERE name = 'ended_at'")?
        .query_row([], |row| row.get::<_, i64>(0))
        .map(|n| n > 0)?;

    if !has_col {
        conn.execute_batch("ALTER TABLE scan_log ADD COLUMN ended_at TEXT;")?;
    }
    Ok(())
}

fn cleanup_orphaned_scans(conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE scan_log SET scan_status = 'crashed', ended_at = datetime('now') WHERE scan_status = 'running' AND ended_at IS NULL",
        [],
    )?;
    Ok(())
}

fn open_with_config_table(data_dir: &Path) -> Result<Connection> {
    std::fs::create_dir_all(data_dir).ok();
    let conn = Connection::open(data_dir.join("agentsense.db"))?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS app_config (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        [],
    )?;
    Ok(conn)
}

/// Get a config value by key from the app_config table.
pub fn get_config(data_dir: &Path, key: &str) -> Result<Option<String>> {
    let conn = open_with_config_table(data_dir)?;
    let mut stmt = conn.prepare("SELECT value FROM app_config WHERE key = ?1")?;
    let mut rows = stmt.query_map([key], |row| row.get::<_, String>(0))?;
    match rows.next() {
        Some(Ok(val)) => Ok(Some(val)),
        _ => Ok(None),
    }
}

/// Set a config value in the app_config table (upsert).
pub fn set_config(data_dir: &Path, key: &str, value: &str) -> Result<()> {
    let conn = open_with_config_table(data_dir)?;
    conn.execute(
        "INSERT OR REPLACE INTO app_config (key, value) VALUES (?1, ?2)",
        [key, value],
    )?;
    Ok(())
}

/// Delete a config key from the app_config table (no-op if absent).
pub fn delete_config(data_dir: &Path, key: &str) -> Result<()> {
    let conn = open_with_config_table(data_dir)?;
    conn.execute("DELETE FROM app_config WHERE key = ?1", [key])?;
    Ok(())
}
