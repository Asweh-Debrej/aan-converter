use tauri::State;

use crate::db::settings;
use crate::state::AppState;

#[tauri::command]
pub async fn get_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>, String> {
    settings::get(&state.db, &key).await.map_err(|e| format!("db: {e}"))
}

#[tauri::command]
pub async fn set_setting(state: State<'_, AppState>, key: String, value: String) -> Result<(), String> {
    settings::set(&state.db, &key, &value).await.map_err(|e| format!("db: {e}"))
}

#[tauri::command]
pub async fn get_all_settings(state: State<'_, AppState>) -> Result<Vec<settings::SettingRow>, String> {
    settings::list_all(&state.db).await.map_err(|e| format!("db: {e}"))
}
