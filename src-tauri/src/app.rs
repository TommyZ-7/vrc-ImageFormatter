use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use egui::{Color32, RichText, Stroke, Vec2};

use crate::compressor;
use crate::config::{
    get_effective_watch_dir, load_settings, load_stats, persist_settings, persist_stats,
    CompressionFormat, CompressionProfile,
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
        // 日本語フォント埋め込み（豆腐対策）- Noto Sans JP を最優先
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "NotoSansJP".to_owned(),
            egui::FontData::from_static(include_bytes!("../assets/NotoSansJP.ttf")).into(),
        );
        // Proportional と Monospace の先頭に挿入して日本語を優先
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "NotoSansJP".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "NotoSansJP".to_owned());
        cc.egui_ctx.set_fonts(fonts);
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
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13))),
            )
            .show(ctx, |ui| {
                // Drag領域 - Sense::drag にしてボタンのクリックを妨げない
                let bar_rect = ui.available_rect_before_wrap();
                let bar_response = ui.interact(bar_rect, ui.id().with("drag"), egui::Sense::drag());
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
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)))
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
                        egui::RichText::new(format!("{}  {}", icon, label))
                            .size(13.0)
                            .color(text_color),
                    )
                    .fill(bg)
                    .corner_radius(6)
                    .wrap_mode(egui::TextWrapMode::Truncate);
                    let w = ui.available_width();
                    if ui.add_sized([w, 36.0], btn).clicked() {
                        self.page = id;
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    let w = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 25));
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
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // 横幅を確保してレイアウト崩れ防止
                        ui.set_width(ui.available_width());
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
        // 4 stats - レスポンシブ Grid で崩れ防止
        let avail_w = ui.available_width();
        let cols = if avail_w < 650.0 { 2 } else { 4 };
        let saved = stats.total_original_bytes.saturating_sub(stats.total_compressed_bytes);
        let data = [
            ("総圧縮数", stats.total_compressed.to_string()),
            ("今回のセッション", stats.session_compressed.to_string()),
            ("節約容量", format_bytes(saved)),
            ("平均圧縮率", {
                if stats.total_original_bytes > 0 {
                    compression_ratio(stats.total_original_bytes, stats.total_compressed_bytes)
                } else {
                    "—".to_string()
                }
            }),
        ];
        egui::Grid::new("stats_grid")
            .num_columns(cols)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for (idx, (label, value)) in data.into_iter().enumerate() {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x2d, 0x2d, 0x2d))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width((avail_w - 8.0 * (cols as f32 - 1.0)) / cols as f32 - 24.0);
                            ui.label(
                                egui::RichText::new(label)
                                    .size(11.0)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(value)
                                    .size(18.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                        });
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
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
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,13)))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12,8))
            .show(ui, |ui| {
                // 横幅確保して崩れ防止
                ui.set_width(ui.available_width());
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
                    // 中央は可変幅、右側は固定幅を確保
                    let right_w = 140.0;
                    let avail = (ui.available_width() - right_w).max(80.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(avail);
                        ui.add(
                            egui::Label::new(RichText::new(filename).size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,230)))
                                .truncate()
                                .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} • {}", item.profile_name, item.format.to_uppercase()))
                                    .size(10.0)
                                    .color(Color32::from_rgba_unmultiplied(255,255,255,100)),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.set_max_width(right_w);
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
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(item.error.as_deref().unwrap_or("エラー"))
                                            .size(11.0)
                                            .color(Color32::from_rgb(0xef,0x44,0x44)),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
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
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("圧縮設定").size(20.0).strong().color(Color32::WHITE));
                ui.label(
                    RichText::new("新規画像に対して上から順にリストの圧縮処理を実行します")
                        .size(11.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 100)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new(
                    RichText::new("＋ プロファイル追加").size(12.0).color(Color32::WHITE).strong(),
                )
                .fill(Color32::from_rgb(0x00, 0x78, 0xd4))
                .corner_radius(6);
                if ui.add_sized([150.0, 32.0], btn).clicked() {
                    let mut s = self.state.lock().unwrap();
                    let profile = CompressionProfile::default();
                    let id = profile.id.clone();
                    s.settings.profiles.push(profile);
                    let to_persist = s.settings.clone();
                    drop(s);
                    let _ = persist_settings(&to_persist);
                    self.expanded_profile_id = Some(id);
                }
            });
        });
        ui.add_space(12.0);

        let profiles = self.state.lock().unwrap().settings.profiles.clone();
        if profiles.is_empty() {
            egui::Frame::new()
                .fill(Color32::from_rgb(0x2d, 0x2d, 0x2d))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)))
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(12, 32))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("圧縮プロファイルがありません").size(12.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 100)));
                        ui.add_space(8.0);
                        if ui.button(RichText::new("最初のプロファイルを追加 →").size(12.0).color(Color32::from_rgb(0x00,0x78,0xd4))).clicked() {
                            let mut s = self.state.lock().unwrap();
                            let profile = CompressionProfile::default();
                            let id = profile.id.clone();
                            s.settings.profiles.push(profile);
                            let to_persist = s.settings.clone();
                            drop(s);
                            let _ = persist_settings(&to_persist);
                            self.expanded_profile_id = Some(id);
                        }
                    });
                });
            return;
        }

        for (index, profile) in profiles.clone().into_iter().enumerate() {
            let is_expanded = self.expanded_profile_id.as_deref() == Some(&profile.id);
            let mut p = profile.clone();
            let total = profiles.len();
            let mut should_persist = false;
            let mut should_remove = false;
            let mut move_dir: Option<&str> = None;

            let card_fill = if p.enabled {
                Color32::from_rgb(0x1e, 0x1e, 0x1e)
            } else {
                Color32::from_rgba_unmultiplied(30, 30, 30, 100)
            };
            let stroke_color = if p.enabled {
                Color32::from_rgba_unmultiplied(255, 255, 255, 15)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 10)
            };

            egui::Frame::new()
                .fill(card_fill)
                .stroke(Stroke::new(1.0_f32, stroke_color))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    // header
                    ui.horizontal(|ui| {
                        // move buttons
                        ui.vertical(|ui| {
                            let up_btn = egui::Button::new(RichText::new("▲").size(8.0).color(if index==0 {Color32::from_rgba_unmultiplied(255,255,255,40)} else {Color32::from_rgba_unmultiplied(255,255,255,150)} )).frame(false);
                            if ui.add_sized([16.0,12.0], up_btn).clicked() && index>0 {
                                move_dir = Some("up");
                            }
                            let down_btn = egui::Button::new(RichText::new("▼").size(8.0).color(if index==total-1 {Color32::from_rgba_unmultiplied(255,255,255,40)} else {Color32::from_rgba_unmultiplied(255,255,255,150)} )).frame(false);
                            if ui.add_sized([16.0,12.0], down_btn).clicked() && index < total-1 {
                                move_dir = Some("down");
                            }
                        });
                        // toggle enabled
                        let mut enabled = p.enabled;
                        if toggle_switch(ui, &mut enabled) {
                            p.enabled = enabled;
                            should_persist = true;
                        }
                        // profile info (click to expand) - truncate対策
                        let header_resp = ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width() - 60.0);
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&p.name).size(13.0).strong().color(Color32::WHITE))
                                        .truncate()
                                        .selectable(false),
                                );
                                let (fmt_bg, fmt_fg) = format_colors(&p.format);
                                egui::Frame::new().fill(fmt_bg).stroke(Stroke::new(1.0_f32, fmt_fg)).corner_radius(8).inner_margin(egui::Margin::symmetric(6,2)).show(ui, |ui| {
                                    ui.label(RichText::new(format_label(&p.format)).size(9.0).color(fmt_fg));
                                });
                                if p.lossless {
                                    egui::Frame::new().fill(Color32::from_rgba_unmultiplied(16,185,129,25)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(16,185,129))).corner_radius(8).inner_margin(egui::Margin::symmetric(6,2)).show(ui, |ui| {
                                        ui.label(RichText::new("Lossless").size(9.0).color(Color32::from_rgb(16,185,129)));
                                    });
                                }
                            });
                            let has_speed = matches!(p.format, CompressionFormat::Avif | CompressionFormat::JpegXl);
                            let mut sub = String::new();
                            if !p.lossless { sub.push_str(&format!("Q{} ", p.quality)); }
                            if has_speed { sub.push_str(&format!("S{} ", p.encode_speed)); }
                            if p.resize_enabled { sub.push_str(&format!("{}×{} ", p.width, p.height)); }
                            if !p.suffix.is_empty() { sub.push_str(&p.suffix); }
                            ui.add(
                                egui::Label::new(RichText::new(sub.trim()).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,70)))
                                    .truncate()
                                    .selectable(false),
                            );
                        }).response;
                        if header_resp.interact(egui::Sense::click()).clicked() {
                            if is_expanded {
                                self.expanded_profile_id = None;
                            } else {
                                self.expanded_profile_id = Some(p.id.clone());
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let icon = if is_expanded { "▲" } else { "▼" };
                            if ui.button(RichText::new(icon).size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,100))).clicked() {
                                if is_expanded {
                                    self.expanded_profile_id = None;
                                } else {
                                    self.expanded_profile_id = Some(p.id.clone());
                                }
                            }
                        });
                    });

                    if is_expanded {
                        ui.separator();
                        ui.add_space(8.0);
                        // 2 columns: Basic + Encode
                        ui.columns(2, |cols| {
                            // Basic
                            egui::Frame::new().fill(Color32::from_rgba_unmultiplied(20,20,20,130)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,10))).corner_radius(8).inner_margin(egui::Margin::same(10)).show(&mut cols[0], |ui| {
                                ui.label(RichText::new("基本").size(10.0).strong().color(Color32::from_rgba_unmultiplied(255,255,255,90)));
                                ui.add_space(6.0);
                                ui.label(RichText::new("プロファイル名").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                let mut name = p.name.clone();
                                if ui.text_edit_singleline(&mut name).changed() {
                                    p.name = name;
                                    should_persist = true;
                                }
                                ui.add_space(6.0);
                                ui.label(RichText::new("フォーマット").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                // 横幅に応じて折り返し、崩れ防止
                                ui.horizontal_wrapped(|ui| {
                                    let btn_w = ((ui.available_width() - 12.0) / 4.0).clamp(60.0, 80.0);
                                    for fmt in [CompressionFormat::Jpeg, CompressionFormat::Webp, CompressionFormat::Avif, CompressionFormat::JpegXl] {
                                        let active = p.format == fmt;
                                        let (bg, fg) = format_colors(&fmt);
                                        let btn_bg = if active { bg } else { Color32::from_rgba_unmultiplied(255,255,255,10) };
                                        let btn_fg = if active { fg } else { Color32::from_rgba_unmultiplied(255,255,255,80) };
                                        let btn = egui::Button::new(RichText::new(format_label(&fmt)).size(10.0).color(btn_fg)).fill(btn_bg).corner_radius(6);
                                        if ui.add_sized([btn_w,24.0], btn).clicked() {
                                            p.format = fmt.clone();
                                            should_persist = true;
                                        }
                                    }
                                });
                            });
                            // Encode
                            egui::Frame::new().fill(Color32::from_rgba_unmultiplied(20,20,20,130)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,10))).corner_radius(8).inner_margin(egui::Margin::same(10)).show(&mut cols[1], |ui| {
                                ui.label(RichText::new("エンコード").size(10.0).strong().color(Color32::from_rgba_unmultiplied(255,255,255,90)));
                                ui.add_space(6.0);
                                if p.format != CompressionFormat::Jpeg {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("ロスレス").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let mut lossless = p.lossless;
                                            if toggle_switch(ui, &mut lossless) {
                                                p.lossless = lossless;
                                                should_persist = true;
                                            }
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                                if !p.lossless {
                                    ui.label(RichText::new(format!("品質: {}", p.quality)).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                    let mut q = p.quality as i32;
                                    let resp = ui.add(egui::Slider::new(&mut q, 1..=100).show_value(false));
                                    if resp.changed() { p.quality = q as u8; should_persist = true; }
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("").size(8.0).color(Color32::TRANSPARENT));
                                        let mut q2 = p.quality as i32;
                                        if ui.add(egui::DragValue::new(&mut q2).range(1..=100).speed(1)).changed() {
                                            p.quality = q2.clamp(1,100) as u8;
                                            should_persist = true;
                                        }
                                    });
                                    ui.add_space(4.0);
                                }
                                let has_speed = matches!(p.format, CompressionFormat::Avif | CompressionFormat::JpegXl);
                                if has_speed {
                                    ui.label(RichText::new(format!("速度: {} — {}", p.encode_speed, speed_label(p.encode_speed))).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("品質").size(8.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
                                        let mut s = p.encode_speed as i32;
                                        if ui.add(egui::Slider::new(&mut s, 1..=10).show_value(false)).changed() {
                                            p.encode_speed = s as u8;
                                            should_persist = true;
                                        }
                                        ui.label(RichText::new("速度").size(8.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
                                    });
                                    ui.horizontal(|ui| {
                                        let mut s2 = p.encode_speed as i32;
                                        if ui.add(egui::DragValue::new(&mut s2).range(1..=10).speed(1)).changed() {
                                            p.encode_speed = s2.clamp(1,10) as u8;
                                            should_persist = true;
                                        }
                                        ui.label(RichText::new(speed_label(p.encode_speed)).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                    });
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.columns(2, |cols| {
                            // Resize
                            egui::Frame::new().fill(Color32::from_rgba_unmultiplied(20,20,20,130)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,10))).corner_radius(8).inner_margin(egui::Margin::same(10)).show(&mut cols[0], |ui| {
                                ui.label(RichText::new("リサイズ").size(10.0).strong().color(Color32::from_rgba_unmultiplied(255,255,255,90)));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("有効").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let mut en = p.resize_enabled;
                                        if toggle_switch(ui, &mut en) { p.resize_enabled = en; should_persist = true; }
                                    });
                                });
                                if p.resize_enabled {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        for (label,w,h) in [("HD",1280,720),("FHD",1920,1080),("2K",2560,1440),("4K",3840,2160)] {
                                            if ui.small_button(label).clicked() { p.width=w; p.height=h; should_persist=true; }
                                        }
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        let mut w = p.width as i32;
                                        if ui.add(egui::DragValue::new(&mut w).range(1..=8192).speed(10)).changed() { p.width = w.max(1) as u32; should_persist=true; }
                                        ui.label("×");
                                        let mut h = p.height as i32;
                                        if ui.add(egui::DragValue::new(&mut h).range(1..=8192).speed(10)).changed() { p.height = h.max(1) as u32; should_persist=true; }
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("アスペクト比維持").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let mut m = p.maintain_aspect;
                                            if toggle_switch(ui, &mut m) { p.maintain_aspect = m; should_persist=true; }
                                        });
                                    });
                                }
                            });
                            // Output
                            egui::Frame::new().fill(Color32::from_rgba_unmultiplied(20,20,20,130)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,10))).corner_radius(8).inner_margin(egui::Margin::same(10)).show(&mut cols[1], |ui| {
                                ui.label(RichText::new("出力").size(10.0).strong().color(Color32::from_rgba_unmultiplied(255,255,255,90)));
                                ui.add_space(6.0);
                                ui.label(RichText::new("サフィックス").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                let mut suffix = p.suffix.clone();
                                if ui.text_edit_singleline(&mut suffix).changed() { p.suffix = suffix; should_persist=true; }
                                ui.add_space(6.0);
                                ui.label(RichText::new("出力先フォルダ").size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,100)));
                                ui.horizontal(|ui| {
                                    let display = p.output_dir.as_deref().unwrap_or("デフォルト (compressed/)");
                                    ui.set_max_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(RichText::new(display).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,120)))
                                            .truncate()
                                            .selectable(false),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    if ui.button("フォルダ選択…").clicked() {
                                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                            p.output_dir = Some(path.display().to_string());
                                            should_persist = true;
                                        }
                                    }
                                    if p.output_dir.is_some() && ui.button("リセット").clicked() {
                                        p.output_dir = None;
                                        should_persist = true;
                                    }
                                });
                            });
                        });
                        ui.add_space(8.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let del_btn = egui::Button::new(RichText::new("🗑 削除").size(11.0).color(Color32::from_rgb(0xef,0x44,0x44))).fill(Color32::from_rgba_unmultiplied(239,68,68,20)).corner_radius(6);
                            if ui.add_sized([70.0,24.0], del_btn).clicked() {
                                should_remove = true;
                            }
                        });
                    }
                });

            // handle persist/remove/move outside frame
            if should_remove {
                let mut s = self.state.lock().unwrap();
                s.settings.profiles.retain(|x| x.id != p.id);
                let to_persist = s.settings.clone();
                drop(s);
                let _ = persist_settings(&to_persist);
                if self.expanded_profile_id.as_deref() == Some(&p.id) {
                    self.expanded_profile_id = None;
                }
                continue;
            }
            if let Some(dir) = move_dir {
                let mut s = self.state.lock().unwrap();
                let mut ids: Vec<String> = s.settings.profiles.iter().map(|x| x.id.clone()).collect();
                let pos = ids.iter().position(|x| x==&p.id).unwrap_or(index);
                let target = if dir=="up" { pos.saturating_sub(1) } else { (pos+1).min(ids.len()-1) };
                if pos != target {
                    ids.swap(pos, target);
                    let mut reordered = Vec::new();
                    for id in &ids {
                        if let Some(prof) = s.settings.profiles.iter().find(|x| &x.id==id) {
                            reordered.push(prof.clone());
                        }
                    }
                    s.settings.profiles = reordered;
                    let to_persist = s.settings.clone();
                    drop(s);
                    let _ = persist_settings(&to_persist);
                }
                continue;
            }
            if should_persist {
                let mut s = self.state.lock().unwrap();
                if let Some(existing) = s.settings.profiles.iter_mut().find(|x| x.id==p.id) {
                    *existing = p.clone();
                }
                let to_persist = s.settings.clone();
                drop(s);
                let _ = persist_settings(&to_persist);
            } else {
                // check if any field changed without should_persist flag (e.g., name edited)
                if p != profile {
                    let mut s = self.state.lock().unwrap();
                    if let Some(existing) = s.settings.profiles.iter_mut().find(|x| x.id==p.id) {
                        *existing = p.clone();
                    }
                    let to_persist = s.settings.clone();
                    drop(s);
                    let _ = persist_settings(&to_persist);
                }
            }
            ui.add_space(6.0);
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(RichText::new("アプリ設定").size(20.0).color(Color32::WHITE).strong());
        ui.add_space(12.0);
        let settings = self.state.lock().unwrap().settings.clone();
        let default_dir = crate::config::get_default_watch_dir().map(|p| p.display().to_string()).unwrap_or_else(|| "未設定".to_string());
        let is_watching = self.state.lock().unwrap().is_watching;
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.label(RichText::new("監視フォルダ").size(13.0).color(Color32::from_rgba_unmultiplied(255,255,255,180)).strong());
            ui.add_space(6.0);
            ui.set_max_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(settings.watch_dir.as_deref().unwrap_or(&default_dir)).size(12.0).color(Color32::from_rgba_unmultiplied(255,255,255,200)))
                    .truncate()
                    .selectable(false),
            );
            ui.label(RichText::new(if settings.watch_dir.is_some() { "カスタムパス" } else { "デフォルト (VRChat画像フォルダ)" }).size(10.0).color(Color32::from_rgba_unmultiplied(255,255,255,80)));
            ui.horizontal(|ui| {
                ui.label(RichText::new(if is_watching { "● 監視中" } else { "○ 停止中" }).size(10.0).color(if is_watching {Color32::from_rgb(16,185,129)} else {Color32::from_rgba_unmultiplied(255,255,255,80)}));
            });
            ui.add_space(8.0);
            let mut do_restart = false;
            ui.horizontal(|ui| {
                if ui.button("変更…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        let mut s = self.state.lock().unwrap();
                        s.settings.watch_dir = Some(path.display().to_string());
                        let to_persist = s.settings.clone();
                        drop(s);
                        let _ = persist_settings(&to_persist);
                        do_restart = true;
                    }
                }
                if settings.watch_dir.is_some() && ui.button("リセット").clicked() {
                    let mut s = self.state.lock().unwrap();
                    s.settings.watch_dir = None;
                    let to_persist = s.settings.clone();
                    drop(s);
                    let _ = persist_settings(&to_persist);
                    do_restart = true;
                }
            });
            if do_restart {
                // ponytail: 即時再起動、失敗してもログのみ
                restart_watcher(ctx.clone(), self.state.clone(), self.watcher.clone());
            }
        });
        ui.add_space(12.0);
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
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
        egui::Frame::new().fill(Color32::from_rgb(0x2d,0x2d,0x2d)).stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255,255,255,13))).corner_radius(8).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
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

fn format_label(fmt: &CompressionFormat) -> &'static str {
    match fmt {
        CompressionFormat::Jpeg => "JPEG",
        CompressionFormat::Webp => "WebP",
        CompressionFormat::Avif => "AVIF",
        CompressionFormat::JpegXl => "JPEG XL",
    }
}
fn format_colors(fmt: &CompressionFormat) -> (Color32, Color32) {
    match fmt {
        CompressionFormat::Jpeg => (
            Color32::from_rgba_unmultiplied(245, 158, 11, 25),
            Color32::from_rgb(245, 158, 11),
        ),
        CompressionFormat::Webp => (
            Color32::from_rgba_unmultiplied(14, 165, 233, 25),
            Color32::from_rgb(14, 165, 233),
        ),
        CompressionFormat::Avif => (
            Color32::from_rgba_unmultiplied(139, 92, 246, 25),
            Color32::from_rgb(139, 92, 246),
        ),
        CompressionFormat::JpegXl => (
            Color32::from_rgba_unmultiplied(16, 185, 129, 25),
            Color32::from_rgb(16, 185, 129),
        ),
    }
}
fn speed_label(v: u8) -> &'static str {
    match v {
        1..=2 => "最高品質",
        3..=4 => "高品質",
        5..=6 => "バランス",
        7..=8 => "高速",
        _ => "最速",
    }
}

fn toggle_switch(ui: &mut egui::Ui, enabled: &mut bool) -> bool {
    let desired_size = Vec2::new(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *enabled = !*enabled;
        response.mark_changed();
    }
    let bg = if *enabled {
        Color32::from_rgb(0x00, 0x78, 0xd4)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 30)
    };
    ui.painter().rect_filled(rect, 10.0, bg);
    let knob_x = if *enabled { rect.max.x - 9.0 } else { rect.min.x + 9.0 };
    let knob_center = egui::pos2(knob_x, rect.center().y);
    ui.painter().circle_filled(knob_center, 7.0, Color32::WHITE);
    response.changed()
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

fn restart_watcher(ctx: egui::Context, state: SharedState, watcher: SharedWatcher) {
    {
        let mut w = watcher.lock().unwrap();
        *w = None;
    }
    // ponytail: 単純にdropして再作成。inotifyのlimitはYAGNI
    setup_watcher(ctx, state, watcher);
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
