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
