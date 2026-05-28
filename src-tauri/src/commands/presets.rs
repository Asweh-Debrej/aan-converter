use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

use crate::db::presets;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct CreatePresetInput {
    pub name: String,
    pub kind: String,
    pub config_json: serde_json::Value,
}

#[tauri::command]
pub async fn list_presets(state: State<'_, AppState>) -> Result<Vec<presets::PresetRow>, String> {
    presets::list(&state.db).await.map_err(|e| format!("db: {e}"))
}

#[tauri::command]
pub async fn create_preset(
    state: State<'_, AppState>,
    input: CreatePresetInput,
) -> Result<String, String> {
    let id = Uuid::new_v4().to_string();
    presets::insert(
        &state.db,
        &id,
        input.name.trim(),
        &input.kind,
        &input.config_json.to_string(),
        false,
    )
    .await
    .map_err(|e| format!("db: {e}"))?;
    Ok(id)
}

#[derive(Debug, Deserialize)]
pub struct UpdatePresetInput {
    pub id: String,
    pub name: String,
    pub config_json: serde_json::Value,
}

#[tauri::command]
pub async fn update_preset(
    state: State<'_, AppState>,
    input: UpdatePresetInput,
) -> Result<bool, String> {
    let n = presets::update_user(
        &state.db,
        &input.id,
        input.name.trim(),
        &input.config_json.to_string(),
    )
    .await
    .map_err(|e| format!("db: {e}"))?;
    Ok(n > 0)
}

#[tauri::command]
pub async fn delete_preset(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let n = presets::delete_user(&state.db, &id)
        .await
        .map_err(|e| format!("db: {e}"))?;
    Ok(n > 0)
}

/// Input shape for a single preset when importing from an exported JSON file.
#[derive(Debug, Deserialize)]
pub struct ImportPresetInput {
    pub name: String,
    pub kind: String,
    /// Parsed config object (not a raw JSON string). Stored as a JSON string in the DB.
    pub config_json: serde_json::Value,
}

/// Import one or more user presets from a deserialized export JSON.
///
/// Each entry is validated (non-empty name, known kind) before insertion.
/// Partial success is not supported: on the first invalid entry the command
/// returns an error and no rows are committed.
#[tauri::command]
pub async fn import_presets(
    state: State<'_, AppState>,
    rows: Vec<ImportPresetInput>,
) -> Result<Vec<String>, String> {
    let mut ids = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row.name.trim().to_string();
        if name.is_empty() {
            return Err("preset name cannot be empty".into());
        }
        // Reuse parse_kind for validation so the set of valid kinds stays in
        // one place.
        crate::commands::jobs::parse_kind(&row.kind)
            .map_err(|e| format!("invalid preset kind '{0}': {e}", row.kind))?;

        let id = Uuid::new_v4().to_string();
        presets::insert(
            &state.db,
            &id,
            &name,
            &row.kind,
            &row.config_json.to_string(),
            false,
        )
        .await
        .map_err(|e| format!("db: {e}"))?;
        ids.push(id);
    }
    Ok(ids)
}
