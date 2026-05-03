mod commands;
mod compressor;
mod config;
mod queue;

use config::{
    get_effective_watch_dir, load_settings, load_stats, persist_stats, AppSettings,
    CompressionStats,
};
use queue::{CompressionQueue, QueueStatus};
use serde::Serialize;

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use notify::{RecommendedWatcher, Watcher};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

/// アプリ状態
pub struct AppState {
    pub settings: AppSettings,
    pub queue: CompressionQueue,
    pub stats: CompressionStats,
    pub is_watching: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: AppSettings::default(),
            queue: CompressionQueue::new(),
            stats: CompressionStats::default(),
            is_watching: false,
        }
    }
}

pub type SharedState = Arc<Mutex<AppState>>;
pub type SharedWatcher = Arc<Mutex<Option<RecommendedWatcher>>>;

/// フロントエンドに送信するスナップショット
#[derive(Debug, Clone, Serialize)]
pub struct AppSnapshot {
    pub settings: AppSettings,
    pub queue: Vec<queue::QueueItem>,
    pub completed: Vec<queue::QueueItem>,
    pub stats: CompressionStats,
    pub is_watching: bool,
}

/// 状態変更をフロントエンドに通知
fn emit_state_update(app_handle: &AppHandle, state: &SharedState) {
    let snapshot = {
        let state = state.lock().unwrap();
        AppSnapshot {
            settings: state.settings.clone(),
            queue: state.queue.get_queue_items(),
            completed: state.queue.get_completed_items(),
            stats: state.stats.clone(),
            is_watching: state.is_watching,
        }
    };
    let _ = app_handle.emit("state_updated", snapshot);
}

/// キュー処理スレッドを開始
fn start_queue_processor(app_handle: AppHandle, state: SharedState) {
    std::thread::spawn(move || {
        // 画像デコードキャッシュ: source_path -> DynamicImage
        let mut image_cache: std::collections::HashMap<String, image::DynamicImage> =
            std::collections::HashMap::new();

        loop {
            let work = {
                let mut s = state.lock().unwrap();
                if let Some(item) = s.queue.next_pending() {
                    item.status = QueueStatus::Processing;
                    let item_clone = item.clone();
                    let settings = s.settings.clone();
                    Some((item_clone, settings))
                } else {
                    None
                }
            };

            if let Some((item, settings)) = work {
                emit_state_update(&app_handle, &state);

                let source_path = Path::new(&item.source_path);

                // プロファイルを検索
                let profile = settings
                    .profiles
                    .iter()
                    .find(|p| p.id == item.profile_id)
                    .cloned();

                let result = if let Some(profile) = profile {
                    // キャッシュから画像を取得、なければデコードしてキャッシュ
                    let img = if let Some(cached) = image_cache.get(&item.source_path) {
                        Ok(cached.clone())
                    } else {
                        let loaded = compressor::load_image(source_path);
                        if let Ok(ref img) = loaded {
                            println!(
                                "[vrc-if] Image decoded and cached: {} ({}x{})",
                                item.source_path,
                                img.width(),
                                img.height()
                            );
                            image_cache.insert(item.source_path.clone(), img.clone());
                        }
                        loaded
                    };

                    match img {
                        Ok(img) => compressor::compress_image_from_decoded(&img, source_path, &profile),
                        Err(e) => Err(e),
                    }
                } else {
                    Err("プロファイルが見つかりません".to_string())
                };

                {
                    let mut s = state.lock().unwrap();
                    match result {
                        Ok(cr) => {
                            s.queue.update_status(
                                &item.id,
                                QueueStatus::Completed,
                                Some(cr.compressed_size),
                                None,
                            );
                            s.stats.total_compressed += 1;
                            s.stats.session_compressed += 1;
                            s.stats.total_original_bytes += item.original_size;
                            s.stats.total_compressed_bytes += cr.compressed_size;
                            let _ = persist_stats(&app_handle, &s.stats);

                            println!(
                                "[vrc-if] Compressed: {} -> {} ({} bytes -> {} bytes)",
                                item.source_path,
                                cr.output_path.display(),
                                item.original_size,
                                cr.compressed_size
                            );
                        }
                        Err(e) => {
                            s.queue.update_status(
                                &item.id,
                                QueueStatus::Failed,
                                None,
                                Some(e.clone()),
                            );
                            eprintln!("[vrc-if] Compression failed: {}", e);
                        }
                    }

                    // 全プロファイルの処理が完了したか確認
                    let all_done = s.queue.all_completed_for_source(&item.source_path);

                    if all_done {
                        // キャッシュからこの画像を解放
                        if image_cache.remove(&item.source_path).is_some() {
                            println!("[vrc-if] Cache released: {}", item.source_path);
                        }

                        // 元画像を削除するか判定
                        if !settings.keep_original {
                            if let Err(e) = std::fs::remove_file(&item.source_path) {
                                eprintln!("[vrc-if] Failed to delete original: {}", e);
                            } else {
                                println!("[vrc-if] Deleted original: {}", item.source_path);
                            }
                        }
                    }
                }

                emit_state_update(&app_handle, &state);
            } else {
                // キューが空なので少し待つ
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

/// ファイル監視を開始/再開
fn setup_watcher(
    app_handle: &AppHandle,
    state: &SharedState,
    watcher_state: &SharedWatcher,
) {
    let watch_dir = {
        let s = state.lock().unwrap();
        get_effective_watch_dir(&s.settings)
    };

    if let Some(watch_dir) = watch_dir {
        if !watch_dir.exists() {
            println!("[vrc-if] Watch directory does not exist: {:?}", watch_dir);
            let mut s = state.lock().unwrap();
            s.is_watching = false;
            return;
        }

        // Use the shared state directly in the watcher callback
        let state_for_watcher = state.clone();
        let app_handle_for_watcher = app_handle.clone();

        // 重複検知を防ぐための処理済みファイルセット
        let processed_files: Arc<Mutex<HashSet<String>>> =
            Arc::new(Mutex::new(HashSet::new()));
        let processed_for_watcher = processed_files.clone();

        let result = notify::RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                match res {
                    Ok(event) => {
                        // デバッグ: 全イベントをログ出力
                        println!("[vrc-if] Event: {:?}", event.kind);

                        // Create と Modify の両方を検知
                        let is_relevant = matches!(
                            event.kind,
                            notify::EventKind::Create(_) | notify::EventKind::Modify(_)
                        );
                        if !is_relevant {
                            return;
                        }

                        for path in event.paths {
                            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                            let is_image = ext.eq_ignore_ascii_case("png");
                            if !is_image {
                                continue;
                            }

                            // 重複チェック
                            let path_str = path.to_string_lossy().to_string();
                            {
                                let mut processed = processed_for_watcher.lock().unwrap();
                                if processed.contains(&path_str) {
                                    println!("[vrc-if] Skipping already processed: {}", path_str);
                                    continue;
                                }
                                processed.insert(path_str.clone());
                            }

                            println!("[vrc-if] New image detected: {:?}", path);

                            // 処理を別スレッドで実行（コールバックをブロックしない）
                            let state_clone = state_for_watcher.clone();
                            let app_handle_clone = app_handle_for_watcher.clone();
                            let processed_clone = processed_files.clone();
                            let path_str_clone = path_str.clone();

                            std::thread::spawn(move || {
                                // ファイルの書き込み完了を待つ
                                std::thread::sleep(Duration::from_secs(3));

                                let original_size = match std::fs::metadata(&path) {
                                    Ok(meta) => meta.len(),
                                    Err(e) => {
                                        eprintln!("[vrc-if] Cannot read file: {} - {}", path_str_clone, e);
                                        let mut processed = processed_clone.lock().unwrap();
                                        processed.remove(&path_str_clone);
                                        return;
                                    }
                                };

                                if original_size == 0 {
                                    println!("[vrc-if] File is empty, skipping: {}", path_str_clone);
                                    let mut processed = processed_clone.lock().unwrap();
                                    processed.remove(&path_str_clone);
                                    return;
                                }

                                println!("[vrc-if] Queueing image: {} ({} bytes)", path_str_clone, original_size);

                                {
                                    let mut s = state_clone.lock().unwrap();
                                    let profiles: Vec<_> = s
                                        .settings
                                        .profiles
                                        .iter()
                                        .filter(|p| p.enabled)
                                        .cloned()
                                        .collect();

                                    if profiles.is_empty() {
                                        println!("[vrc-if] No enabled profiles, skipping");
                                    }

                                    for profile in &profiles {
                                        println!("[vrc-if] Enqueuing profile: {}", profile.name);
                                        s.queue.enqueue(&path_str_clone, profile, original_size);
                                    }
                                }

                                emit_state_update(&app_handle_clone, &state_clone);

                                // 一定時間後に処理済みセットから除去
                                std::thread::sleep(Duration::from_secs(30));
                                let mut processed = processed_clone.lock().unwrap();
                                processed.remove(&path_str_clone);
                            });
                        }
                    }
                    Err(e) => eprintln!("[vrc-if] Watch error: {}", e),
                }
            },
            notify::Config::default(),
        );

        match result {
            Ok(mut w) => {
                if let Err(e) = w.watch(&watch_dir, notify::RecursiveMode::Recursive) {
                    eprintln!("[vrc-if] Failed to watch directory: {}", e);
                    let mut s = state.lock().unwrap();
                    s.is_watching = false;
                } else {
                    println!("[vrc-if] Watching: {:?}", watch_dir);
                    let mut ws = watcher_state.lock().unwrap();
                    *ws = Some(w);
                    let mut s = state.lock().unwrap();
                    s.is_watching = true;
                }
            }
            Err(e) => {
                eprintln!("[vrc-if] Failed to create watcher: {}", e);
                let mut s = state.lock().unwrap();
                s.is_watching = false;
            }
        }
    } else {
        println!("[vrc-if] No watch directory configured");
        let mut s = state.lock().unwrap();
        s.is_watching = false;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared_state: SharedState = Arc::new(Mutex::new(AppState::default()));
    let watcher_state: SharedWatcher = Arc::new(Mutex::new(None));

    tauri::Builder::default()
        .manage(shared_state.clone())
        .manage(watcher_state.clone())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // 設定を読み込み
            if let Some(settings) = load_settings(&app_handle) {
                let mut s = shared_state.lock().unwrap();
                s.settings = settings;
            }

            // 統計を読み込み
            if let Some(stats) = load_stats(&app_handle) {
                let mut s = shared_state.lock().unwrap();
                s.stats = stats;
                s.stats.session_compressed = 0; // セッション統計はリセット
            }

            // ウィンドウの表示
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
            }

            // トレイアイコン
            let show_item = tauri::menu::MenuItemBuilder::new("表示")
                .id("show")
                .build(app)?;
            let quit_item = tauri::menu::MenuItemBuilder::new("終了")
                .id("quit")
                .build(app)?;
            let tray_menu = tauri::menu::Menu::with_items(app, &[&show_item, &quit_item])?;

            tauri::tray::TrayIconBuilder::new()
                .icon(
                    app.default_window_icon()
                        .cloned()
                        .expect("failed to get default window icon"),
                )
                .menu(&tray_menu)
                .tooltip("VRC Image Formatter")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // ファイル監視を開始
            setup_watcher(&app_handle, &shared_state, &watcher_state);

            // キュー処理スレッドを開始
            start_queue_processor(app_handle.clone(), shared_state.clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // トレイに最小化
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_default_watch_dir_cmd,
            commands::set_watch_dir,
            commands::add_profile,
            commands::update_profile,
            commands::remove_profile,
            commands::reorder_profiles,
            commands::toggle_profile,
            commands::set_keep_original,
            commands::set_minimize_to_tray,
            commands::clear_queue,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
