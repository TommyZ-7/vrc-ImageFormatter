use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri::Manager;

/// 圧縮フォーマット
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CompressionFormat {
    Jpeg,
    JpegXl,
    Webp,
    Avif,
}

impl std::fmt::Display for CompressionFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompressionFormat::Jpeg => write!(f, "jpeg"),
            CompressionFormat::JpegXl => write!(f, "jxl"),
            CompressionFormat::Webp => write!(f, "webp"),
            CompressionFormat::Avif => write!(f, "avif"),
        }
    }
}

/// 圧縮プロファイル
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionProfile {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub format: CompressionFormat,
    pub quality: u8,
    pub lossless: bool,
    pub resize_enabled: bool,
    pub width: u32,
    pub height: u32,
    pub maintain_aspect: bool,
    pub output_dir: Option<String>,
    pub suffix: String,
    /// エンコード速度 (1=最遅/高品質 〜 10=最速/低品質)
    #[serde(default = "default_encode_speed")]
    pub encode_speed: u8,
}

fn default_encode_speed() -> u8 {
    6
}

impl Default for CompressionProfile {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: "新規プロファイル".to_string(),
            enabled: true,
            format: CompressionFormat::Webp,
            quality: 85,
            lossless: false,
            resize_enabled: false,
            width: 1920,
            height: 1080,
            maintain_aspect: true,
            output_dir: None,
            suffix: String::new(),
            encode_speed: 6,
        }
    }
}

/// 圧縮統計
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CompressionStats {
    pub total_compressed: u64,
    pub total_original_bytes: u64,
    pub total_compressed_bytes: u64,
    pub session_compressed: u64,
}

/// アプリ設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub watch_dir: Option<String>,
    pub profiles: Vec<CompressionProfile>,
    pub keep_original: bool,
    pub minimize_to_tray: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            watch_dir: None,
            profiles: Vec::new(),
            keep_original: true,
            minimize_to_tray: true,
        }
    }
}

/// デフォルトのVRChat画像フォルダ
pub fn get_default_watch_dir() -> Option<PathBuf> {
    std::env::var("USERPROFILE").ok().map(|home| {
        PathBuf::from(home).join("Pictures").join("VRChat")
    })
}

/// 有効な監視ディレクトリを取得
pub fn get_effective_watch_dir(settings: &AppSettings) -> Option<PathBuf> {
    settings
        .watch_dir
        .as_ref()
        .map(PathBuf::from)
        .or_else(get_default_watch_dir)
}

// ============ ファイルパス取得 ============

fn settings_path(app_handle: &AppHandle) -> Option<PathBuf> {
    app_handle
        .path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}

fn stats_path(app_handle: &AppHandle) -> Option<PathBuf> {
    app_handle
        .path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("stats.json"))
}

// ============ 設定ファイル読み書き ============

pub fn load_settings(app_handle: &AppHandle) -> Option<AppSettings> {
    let path = settings_path(app_handle)?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn persist_settings(app_handle: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let path = settings_path(app_handle).ok_or("settings path not found")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, payload).map_err(|e| e.to_string())?;
    Ok(())
}

// ============ 統計ファイル読み書き ============

pub fn load_stats(app_handle: &AppHandle) -> Option<CompressionStats> {
    let path = stats_path(app_handle)?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn persist_stats(app_handle: &AppHandle, stats: &CompressionStats) -> Result<(), String> {
    let path = stats_path(app_handle).ok_or("stats path not found")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = serde_json::to_string_pretty(stats).map_err(|e| e.to_string())?;
    fs::write(path, payload).map_err(|e| e.to_string())?;
    Ok(())
}
