//! Preset persistence. The shape of `config_json` is preset-kind specific and
//! lives in `crate::presets` modules to keep DB concerns thin.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PresetRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub config_json: String,
    pub is_builtin: i64,
    pub created_at: String,
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<PresetRow>, sqlx::Error> {
    sqlx::query_as::<_, PresetRow>("SELECT * FROM presets ORDER BY is_builtin DESC, name ASC")
        .fetch_all(pool)
        .await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<PresetRow>, sqlx::Error> {
    sqlx::query_as::<_, PresetRow>("SELECT * FROM presets WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn insert(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    kind: &str,
    config_json: &str,
    is_builtin: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO presets (id, name, kind, config_json, is_builtin) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(name)
    .bind(kind)
    .bind(config_json)
    .bind(if is_builtin { 1 } else { 0 })
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn upsert_builtin(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    kind: &str,
    config_json: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO presets (id, name, kind, config_json, is_builtin) VALUES (?, ?, ?, ?, 1) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, kind = excluded.kind, \
         config_json = excluded.config_json, is_builtin = 1",
    )
    .bind(id)
    .bind(name)
    .bind(kind)
    .bind(config_json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Update name and config for a user-created (non-builtin) preset.
/// Built-ins are protected and will not be affected.
pub async fn update_user(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    config_json: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE presets SET name = ?, config_json = ? WHERE id = ? AND is_builtin = 0",
    )
    .bind(name)
    .bind(config_json)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

/// User-created presets only; built-ins are protected.
pub async fn delete_user(pool: &SqlitePool, id: &str) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM presets WHERE id = ? AND is_builtin = 0")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
