use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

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
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
// ponytail: HOMEフォールバックでLinux対応。ProtonパスやXDGはYAGNI、必要になればdirsクレートで拡張
pub fn get_default_watch_dir() -> Option<PathBuf> {
    if let Ok(home) = std::env::var("USERPROFILE") {
        return Some(PathBuf::from(home).join("Pictures").join("VRChat"));
    }
    if let Ok(home) = std::env::var("HOME") {
        return Some(PathBuf::from(home).join("Pictures").join("VRChat"));
    }
    dirs::picture_dir().map(|p| p.join("VRChat"))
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

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("vrc-image-formatter").join("settings.json"))
}

fn stats_path() -> Option<PathBuf> {
    dirs::data_dir()
        .or_else(dirs::config_dir)
        .map(|dir| dir.join("vrc-image-formatter").join("stats.json"))
}

// ============ 設定ファイル読み書き ============

pub fn load_settings() -> Option<AppSettings> {
    let path = settings_path()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn persist_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path().ok_or("settings path not found")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, payload).map_err(|e| e.to_string())?;
    Ok(())
}

// ============ 統計ファイル読み書き ============

pub fn load_stats() -> Option<CompressionStats> {
    let path = stats_path()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn persist_stats(stats: &CompressionStats) -> Result<(), String> {
    let path = stats_path().ok_or("stats path not found")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = serde_json::to_string_pretty(stats).map_err(|e| e.to_string())?;
    fs::write(path, payload).map_err(|e| e.to_string())?;
    Ok(())
}
