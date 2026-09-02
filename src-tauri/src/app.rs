use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use egui::{Color32, RichText, Stroke, Vec2};

use crate::compressor;
use crate::config::{
    get_effective_watch_dir, load_settings, load_stats, persist_settings, persist_stats,
};
use crate::queue::QueueStatus;
use crate::{SharedState, SharedWatcher, AppState};
use notify::Watcher;

// ponytail: 単一バイナリ配布、trayは後付け。closeで終了
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Compression,
    Settings,
    About,
}

pub struct VrcApp {
    state: SharedState,
    watcher: SharedWatcher,
    page: Page,
    expanded_profile_id: Option<String>,
}

impl VrcApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // egui style: dark, Windows11風
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(0x1a, 0x1a, 0x1a);
        style.visuals.window_fill = Color32::from_rgb(0x1a, 0x1a, 0x1a);
        style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(0x2d, 0x2d, 0x2d);
        cc.egui_ctx.set_style(style);
        // 日本語フォントはデフォルトに任せる（eguiはNoto含む）
        let state: SharedState = Arc::new(Mutex::new(AppState::default()));
        let watcher: SharedWatcher = Arc::new(Mutex::new(None));

        // 設定・統計読み込み
        if let Some(settings) = load_settings() {
            state.lock().unwrap().settings = settings;
        }
        if let Some(stats) = load_stats() {
            let mut s = state.lock().unwrap();
            s.stats = stats;
            s.stats.session_compressed = 0;
        }

        let ctx = cc.egui_ctx.clone();
        setup_watcher(ctx.clone(), state.clone(), watcher.clone());
        start_queue_processor(ctx.clone(), state.clone());

        Self {
            state,
            watcher,
            page: Page::Home,
            expanded_profile_id: None,
        }
    }

    fn title_bar(&mut self, ctx: &egui::Context) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        egui::TopBottomPanel::top("title_bar")
            .exact_height(32.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x1a, 0x1a, 0x1a))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 13))),
            )
            .show(ctx, |ui| {
                // Drag領域
                let bar_rect = ui.available_rect_before_wrap();
                let bar_response = ui.interact(bar_rect, ui.id().with("drag"), egui::Sense::click_and_drag());
                if bar_response.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                // レイアウト
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("VRC Image Formatter")
                            .size(12.0)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 180))
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Close
                        let close_btn = egui::Button::new(
                            RichText::new("✕").size(14.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 150)),
                        )
                        .frame(false);
                        if ui.add_sized([44.0, 32.0], close_btn).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        // Maximize
                        let max_label = if is_maximized { "❐" } else { "□" };
                        let max_btn = egui::Button::new(
                            RichText::new(max_label).size(11.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 150)),
                        )
                        .frame(false);
                        if ui.add_sized([44.0, 32.0], max_btn).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }
                        // Minimize
                        let min_btn = egui::Button::new(
                            RichText::new("—").size(12.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 150)),
                        )
                        .frame(false);
                        if ui.add_sized([44.0, 32.0], min_btn).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(192.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x20, 0x20, 0x20))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 13)))
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                for (id, label, icon) in [
                    (Page::Home, "ホーム", "⌂"),
                    (Page::Compression, "圧縮設定", "⚙"),
                    (Page::Settings, "アプリ設定", "≡"),
                    (Page::About, "このアプリについて", "ⓘ"),
                ] {
                    let is_active = self.page == id;
                    let bg = if is_active {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 25)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_color = if is_active {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 130)
                    };
                    let btn = egui::Button::new(
                        RichText::new(format!("{}  {}", icon, label))
                            .size(13.0)
                            .color(text_color),
                    )
                    .fill(bg)
                    .corner_radius(6);
                    if ui.add_sized([176.0, 36.0], btn).clicked() {
                        self.page = id;
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    let sep = egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 25))
                        .corner_radius(0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(176.0, 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 25));
                    let _ = sep;
                });
            });
    }

    fn central_content(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x1a, 0x1a, 0x1a))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    match self.page {
                        Page::Home => self.ui_home(ui),
                        Page::Compression => self.ui_compression(ui),
                        Page::Settings => self.ui_settings(ui, ctx),
                        Page::About => self.ui_about(ui),
                    }
                });
            });
    }

    // ---- Placeholder pages (次コミットで本実装) ----
    fn ui_home(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("ホーム").size(20.0).color(Color32::WHITE).strong());
        ui.add_space(12.0);
        let (stats, queue, completed, is_watching) = {
            let s = self.state.lock().unwrap();
            (
                s.stats.clone(),
                s.queue.get_queue_items(),
                s.queue.get_completed_items(),
                s.is_watching,
            )
        };
        ui.horizontal(|ui| {
            let dot_color = if is_watching {
                Color32::from_rgb(0x10, 0xb9, 0x81)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 50)
            };
            ui.painter().circle_filled(ui.cursor().min + Vec2::new(6.0, 8.0), 4.0, dot_color);
            ui.add_space(14.0);
            ui.label(
                RichText::new(if is_watching { "監視中" } else { "停止中" })
                    .size(11.0)
                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
            );
        });
        ui.add_space(12.0);
        // 4 stats
        ui.columns(4, |cols| {
            let saved = stats.total_original_bytes.saturating_sub(stats.total_compressed_bytes);
            let data = [
                ("総圧縮数", stats.total_compressed.to_string(), Color32::from_rgb(0x00, 0x78, 0xd4)),
                ("今回のセッション", stats.session_compressed.to_string(), Color32::from_rgb(0x8b, 0x5c, 0xf6)),
                ("節約容量", format_bytes(saved), Color32::from_rgb(0x10, 0xb9, 0x81)),
                ("平均圧縮率", {
                    if stats.total_original_bytes > 0 {
                        compression_ratio(stats.total_original_bytes, stats.total_compressed_bytes)
                    } else {
                        "—".to_string()
                    }
                }, Color32::from_rgb(0xf5, 0x9e, 0x0b)),
            ];
            for (i, (label, value, accent)) in data.into_iter().enumerate() {
                cols[i].vertical(|ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x2d, 0x2d, 0x2d))
                        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 13)))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(RichText::new(label).size(11.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 130)));
                            ui.add_space(4.0);
                            ui.label(RichText::new(value).size(20.0).strong().color(Color32::WHITE));
                            let _ = accent;
                        });
                });
            }
        });
        ui.add_space(16.0);
        ui.label(RichText::new(format!("処理キュー ({})", queue.len())).size(13.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 150)).strong());
        if queue.is_empty() {
            egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).corner_radius(8).inner_margin(egui::Margin::symmetric(12,20)).show(ui, |ui| {
                ui.label(RichText::new("処理待ちのアイテムはありません").size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
            });
        } else {
            for item in queue.iter().take(50) {
                self.queue_row(ui, item);
            }
        }
        ui.add_space(16.0);
        ui.label(RichText::new("最近の処理結果").size(13.0).color(Color32::from_rgba_unmultiplied(255,255,255,150)).strong());
        if completed.is_empty() {
            egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).corner_radius(8).inner_margin(egui::Margin::symmetric(12,20)).show(ui, |ui| {
                ui.label(RichText::new("処理結果はまだありません").size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
            });
        } else {
            for item in completed.iter().take(20) {
                self.queue_row(ui, item);
            }
        }
    }

    fn queue_row(&self, ui: &mut egui::Ui, item: &crate::queue::QueueItem) {
        let filename = item.source_path.split(&['/', '\\'][..]).last().unwrap_or(&item.source_path);
        egui::Frame::new()
            .fill(Color32::from_rgb(0x2d,0x2d,0x2d))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255,255,255,13)))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12,8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let status_icon = match item.status {
                        QueueStatus::Processing => "⟳",
                        QueueStatus::Completed => "✓",
                        QueueStatus::Failed => "✗",
                        QueueStatus::Pending => "…",
                    };
                    let status_color = match item.status {
                        QueueStatus::Processing => Color32::from_rgb(0x00,0x78,0xd4),
                        QueueStatus::Completed => Color32::from_rgb(0x10,0xb9,0x81),
                        QueueStatus::Failed => Color32::from_rgb(0xef,0x44,0x44),
                        QueueStatus::Pending => Color32::from_rgba_unmultiplied(255,255,255,80),
                    };
                    ui.label(RichText::new(status_icon).size(14.0).color(status_color));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(filename).size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,230)));
                        ui.label(RichText::new(format!("{} • {}", item.profile_name, item.format.to_uppercase())).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match item.status {
                            QueueStatus::Completed => {
                                if let Some(cs) = item.compressed_size {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(compression_ratio(item.original_size, cs)).size(11.0).color(Color32::from_rgb(0x10,0xb9,0x81)));
                                        ui.label(RichText::new(format!("{} → {}", format_bytes(item.original_size), format_bytes(cs))).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
                                    });
                                }
                            }
                            QueueStatus::Failed => {
                                ui.label(RichText::new(item.error.as_deref().unwrap_or("エラー")).size(11.0).color(Color32::from_rgb(0xef,0x44,0x44)));
                            }
                            _ => {
                                ui.label(RichText::new(format_bytes(item.original_size)).size(11.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
                            }
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }

    fn ui_compression(&mut self, ui: &mut egui::Ui) {
        // 仮: 次コミットで本実装
        ui.heading(RichText::new("圧縮設定").size(20.0).color(Color32::WHITE).strong());
        ui.label(RichText::new("このページは次コミットで本実装されます").size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,120)));
        let settings_clone = self.state.lock().unwrap().settings.clone();
        ui.label(format!("プロファイル数: {}", settings_clone.profiles.len()));
        if ui.button("プロファイル追加（仮）").clicked() {
            let mut s = self.state.lock().unwrap();
            let profile = crate::config::CompressionProfile::default();
            let id = profile.id.clone();
            s.settings.profiles.push(profile);
            let to_persist = s.settings.clone();
            drop(s);
            let _ = persist_settings(&to_persist);
            self.expanded_profile_id = Some(id);
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        ui.heading(RichText::new("アプリ設定").size(20.0).color(Color32::WHITE).strong());
        ui.add_space(12.0);
        let mut settings = self.state.lock().unwrap().settings.clone();
        let default_dir = crate::config::get_default_watch_dir().map(|p| p.display().to_string()).unwrap_or_else(|| "未設定".to_string());
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.label(RichText::new("監視フォルダ").size(13.0).color(Color32::from_rgba_unmultiplied(255,255,255,180)).strong());
            ui.add_space(6.0);
            ui.label(RichText::new(settings.watch_dir.as_deref().unwrap_or(&default_dir)).size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,200)));
            ui.label(RichText::new(if settings.watch_dir.is_some() { "カスタムパス" } else { "デフォルト (VRChat画像フォルダ)" }).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("変更…").clicked() {
                    // rfdはblockingではないため、別スレッドで開く必要があるが、まずは簡易的にtry
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        let mut s = self.state.lock().unwrap();
                        s.settings.watch_dir = Some(path.display().to_string());
                        let to_persist = s.settings.clone();
                        let watch_dir = s.settings.watch_dir.clone();
                        let is_watching_before = s.is_watching;
                        drop(s);
                        let _ = persist_settings(&to_persist);
                        // watcher再起動が必要だが、現状は再起動を促すメッセージのみ
                        let _ = (watch_dir, is_watching_before);
                    }
                }
                if settings.watch_dir.is_some() && ui.button("リセット").clicked() {
                    let mut s = self.state.lock().unwrap();
                    s.settings.watch_dir = None;
                    let to_persist = s.settings.clone();
                    drop(s);
                    let _ = persist_settings(&to_persist);
                }
            });
        });
        ui.add_space(12.0);
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.label(RichText::new("一般").size(13.0).color(Color32::from_rgba_unmultiplied(255,255,255,180)).strong());
            ui.add_space(8.0);
            let mut keep = settings.keep_original;
            if ui.checkbox(&mut keep, "元画像を保持する").changed() {
                let mut s = self.state.lock().unwrap();
                s.settings.keep_original = keep;
                let to_persist = s.settings.clone();
                drop(s);
                let _ = persist_settings(&to_persist);
            }
            ui.label(RichText::new("オフにすると元画像は削除されます").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
            ui.add_space(8.0);
            let mut minimize = settings.minimize_to_tray;
            if ui.checkbox(&mut minimize, "閉じる時にトレイに最小化").changed() {
                let mut s = self.state.lock().unwrap();
                s.settings.minimize_to_tray = minimize;
                let to_persist = s.settings.clone();
                drop(s);
                let _ = persist_settings(&to_persist);
            }
            ui.label(RichText::new("現在は単一バイナリのため終了します（trayは後付け）").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
        });
        // 変更を反映するため即時repaint
    }

    fn ui_about(&self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("このアプリについて").size(20.0).color(Color32::WHITE).strong());
        ui.add_space(12.0);
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(56.0,56.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 12.0, Color32::from_rgb(0x00,0x78,0xd4));
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "IF", egui::FontId::proportional(22.0), Color32::WHITE);
                ui.vertical(|ui| {
                    ui.label(RichText::new("VRC Image Formatter").size(16.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new("バージョン 0.1.0").size(11.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                });
            });
            ui.add_space(12.0);
            ui.label(RichText::new("VRChatの画像フォルダを自動的に監視し、新しい画像が撮影された際に設定したプロファイルに基づいて自動圧縮を行うツールです。").size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,160)));
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(RichText::new("開発者: TommyZ7  https://x.com/TommyZ794685").size(12.0).color(Color32::from_rgb(0x00,0x78,0xd4)));
        });
    }
}

impl eframe::App for VrcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 定期的にrepaintしてキュー更新を反映
        ctx.request_repaint_after(Duration::from_millis(500));
        self.title_bar(ctx);
        self.sidebar(ctx);
        self.central_content(ctx);
    }
}

// ---- helpers ----
fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let k = 1024.0_f64;
    let sizes = ["B", "KB", "MB", "GB"];
    let i = ((bytes as f64).ln() / k.ln()).floor() as usize;
    let i = i.min(sizes.len() - 1);
    format!("{:.1} {}", bytes as f64 / k.powi(i as i32), sizes[i])
}
fn compression_ratio(original: u64, compressed: u64) -> String {
    if original == 0 { return "0%".to_string(); }
    let ratio = (1.0 - compressed as f64 / original as f64) * 100.0;
    format!("{:.1}%", ratio)
}

// ---- watcher / processor (adapted from lib.rs) ----
fn setup_watcher(ctx: egui::Context, state: SharedState, watcher_state: SharedWatcher) {
    let watch_dir = {
        let s = state.lock().unwrap();
        get_effective_watch_dir(&s.settings)
    };
    let Some(watch_dir) = watch_dir else {
        println!("[vrc-if] No watch directory configured");
        state.lock().unwrap().is_watching = false;
        return;
    };
    if !watch_dir.exists() {
        println!("[vrc-if] Watch directory does not exist: {:?}", watch_dir);
        state.lock().unwrap().is_watching = false;
        return;
    }
    let state_for_watcher = state.clone();
    let processed_files: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
    let processed_for_watcher = processed_files.clone();
    let ctx_for_watcher = ctx.clone();

    let result = notify::RecommendedWatcher::new(
        move |res: Result<notify::Event, notify::Error>| {
            match res {
                Ok(event) => {
                    println!("[vrc-if] Event: {:?}", event.kind);
                    let is_relevant = matches!(
                        event.kind,
                        notify::EventKind::Create(_) | notify::EventKind::Modify(_)
                    );
                    if !is_relevant { return; }
                    for path in event.paths {
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if !ext.eq_ignore_ascii_case("png") { continue; }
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
                        let state_clone = state_for_watcher.clone();
                        let processed_clone = processed_files.clone();
                        let path_str_clone = path_str.clone();
                        let ctx_clone = ctx_for_watcher.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(3));
                            let original_size = match std::fs::metadata(&path) {
                                Ok(meta) => meta.len(),
                                Err(e) => {
                                    eprintln!("[vrc-if] Cannot read file: {} - {}", path_str_clone, e);
                                    processed_clone.lock().unwrap().remove(&path_str_clone);
                                    return;
                                }
                            };
                            if original_size == 0 {
                                println!("[vrc-if] File is empty, skipping: {}", path_str_clone);
                                processed_clone.lock().unwrap().remove(&path_str_clone);
                                return;
                            }
                            println!("[vrc-if] Queueing image: {} ({} bytes)", path_str_clone, original_size);
                            {
                                let mut s = state_clone.lock().unwrap();
                                let profiles: Vec<_> = s.settings.profiles.iter().filter(|p| p.enabled).cloned().collect();
                                if profiles.is_empty() { println!("[vrc-if] No enabled profiles, skipping"); }
                                for profile in &profiles {
                                    println!("[vrc-if] Enqueuing profile: {}", profile.name);
                                    s.queue.enqueue(&path_str_clone, profile, original_size);
                                }
                            }
                            ctx_clone.request_repaint();
                            std::thread::sleep(Duration::from_secs(30));
                            processed_clone.lock().unwrap().remove(&path_str_clone);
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
            use notify::Watcher;
            if let Err(e) = w.watch(&watch_dir, notify::RecursiveMode::Recursive) {
                eprintln!("[vrc-if] Failed to watch directory: {}", e);
                state.lock().unwrap().is_watching = false;
            } else {
                println!("[vrc-if] Watching: {:?}", watch_dir);
                *watcher_state.lock().unwrap() = Some(w);
                state.lock().unwrap().is_watching = true;
                ctx.request_repaint();
            }
        }
        Err(e) => {
            eprintln!("[vrc-if] Failed to create watcher: {}", e);
            state.lock().unwrap().is_watching = false;
        }
    }
}

fn start_queue_processor(ctx: egui::Context, state: SharedState) {
    std::thread::spawn(move || {
        let mut image_cache: HashMap<String, image::DynamicImage> = HashMap::new();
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
                ctx.request_repaint();
                let source_path = Path::new(&item.source_path);
                let profile = settings.profiles.iter().find(|p| p.id == item.profile_id).cloned();
                let result = if let Some(profile) = profile {
                    let img = if let Some(cached) = image_cache.get(&item.source_path) {
                        Ok(cached.clone())
                    } else {
                        let loaded = compressor::load_image(source_path);
                        if let Ok(ref img) = loaded {
                            println!("[vrc-if] Image decoded and cached: {} ({}x{})", item.source_path, img.width(), img.height());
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
                            s.queue.update_status(&item.id, QueueStatus::Completed, Some(cr.compressed_size), None);
                            s.stats.total_compressed += 1;
                            s.stats.session_compressed += 1;
                            s.stats.total_original_bytes += item.original_size;
                            s.stats.total_compressed_bytes += cr.compressed_size;
                            let _ = persist_stats(&s.stats);
                            println!("[vrc-if] Compressed: {} -> {} ({} -> {} bytes)", item.source_path, cr.output_path.display(), item.original_size, cr.compressed_size);
                        }
                        Err(e) => {
                            s.queue.update_status(&item.id, QueueStatus::Failed, None, Some(e.clone()));
                            eprintln!("[vrc-if] Compression failed: {}", e);
                        }
                    }
                    let all_done = s.queue.all_completed_for_source(&item.source_path);
                    if all_done {
                        if image_cache.remove(&item.source_path).is_some() {
                            println!("[vrc-if] Cache released: {}", item.source_path);
                        }
                        if !settings.keep_original {
                            if let Err(e) = std::fs::remove_file(&item.source_path) {
                                eprintln!("[vrc-if] Failed to delete original: {}", e);
                            } else {
                                println!("[vrc-if] Deleted original: {}", item.source_path);
                            }
                        }
                    }
                }
                ctx.request_repaint();
            } else {
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}
