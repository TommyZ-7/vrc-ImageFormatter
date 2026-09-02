pub mod compressor;
pub mod config;
pub mod queue;
pub mod app;

use config::{AppSettings, CompressionStats};
use queue::CompressionQueue;

use std::sync::{Arc, Mutex};
use notify::RecommendedWatcher;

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
