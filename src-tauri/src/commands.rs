use tauri::AppHandle;

use crate::config::{
    get_default_watch_dir, AppSettings, CompressionProfile,
    persist_settings,
};
use crate::{SharedState, AppSnapshot};

/// 現在のアプリ状態を取得
#[tauri::command]
pub fn get_state(state: tauri::State<SharedState>) -> AppSnapshot {
    let state = state.lock().expect("state lock");
    AppSnapshot {
        settings: state.settings.clone(),
        queue: state.queue.get_queue_items(),
        completed: state.queue.get_completed_items(),
        stats: state.stats.clone(),
        is_watching: state.is_watching,
    }
}

/// デフォルトの監視ディレクトリを取得
#[tauri::command]
pub fn get_default_watch_dir_cmd() -> Option<String> {
    get_default_watch_dir().map(|p| p.to_string_lossy().to_string())
}

/// 監視フォルダを設定
#[tauri::command]
pub fn set_watch_dir(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    watch_dir: Option<String>,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        state.settings.watch_dir = watch_dir;
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// 圧縮プロファイルを追加
#[tauri::command]
pub fn add_profile(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        let profile = CompressionProfile::default();
        state.settings.profiles.push(profile);
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// プロファイルを更新
#[tauri::command]
pub fn update_profile(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    profile: CompressionProfile,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        if let Some(existing) = state.settings.profiles.iter_mut().find(|p| p.id == profile.id) {
            *existing = profile;
        }
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// プロファイルを削除
#[tauri::command]
pub fn remove_profile(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    profile_id: String,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        state.settings.profiles.retain(|p| p.id != profile_id);
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// プロファイルの順序変更
#[tauri::command]
pub fn reorder_profiles(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    profile_ids: Vec<String>,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        let mut reordered = Vec::new();
        for id in &profile_ids {
            if let Some(profile) = state.settings.profiles.iter().find(|p| &p.id == id) {
                reordered.push(profile.clone());
            }
        }
        state.settings.profiles = reordered;
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// プロファイルの有効/無効を切替
#[tauri::command]
pub fn toggle_profile(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    profile_id: String,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        if let Some(profile) = state.settings.profiles.iter_mut().find(|p| p.id == profile_id) {
            profile.enabled = !profile.enabled;
        }
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// 元画像を残すかどうかの設定
#[tauri::command]
pub fn set_keep_original(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    keep: bool,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        state.settings.keep_original = keep;
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// トレイ最小化の設定
#[tauri::command]
pub fn set_minimize_to_tray(
    app_handle: AppHandle,
    state: tauri::State<SharedState>,
    enabled: bool,
) -> Result<AppSettings, String> {
    let updated_settings = {
        let mut state = state.lock().map_err(|_| "state lock failed")?;
        state.settings.minimize_to_tray = enabled;
        state.settings.clone()
    };
    persist_settings(&app_handle, &updated_settings)?;
    Ok(updated_settings)
}

/// キューをクリア
#[tauri::command]
pub fn clear_queue(state: tauri::State<SharedState>) -> Result<(), String> {
    let mut state = state.lock().map_err(|_| "state lock failed")?;
    state.queue.clear_pending();
    Ok(())
}
