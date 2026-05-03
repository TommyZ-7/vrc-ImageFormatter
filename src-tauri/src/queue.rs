use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

use crate::config::CompressionProfile;

/// キューアイテムのステータス
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum QueueStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

/// 圧縮キューアイテム
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: String,
    pub source_path: String,
    pub profile_name: String,
    pub profile_id: String,
    pub format: String,
    pub status: QueueStatus,
    pub original_size: u64,
    pub compressed_size: Option<u64>,
    pub error: Option<String>,
}

/// 圧縮キュー
#[derive(Debug, Default)]
pub struct CompressionQueue {
    pub items: VecDeque<QueueItem>,
    pub completed: Vec<QueueItem>,
    max_completed: usize,
}

impl CompressionQueue {
    pub fn new() -> Self {
        Self {
            items: VecDeque::new(),
            completed: Vec::new(),
            max_completed: 100,
        }
    }

    /// キューにアイテムを追加
    pub fn enqueue(&mut self, source_path: &str, profile: &CompressionProfile, original_size: u64) {
        let item = QueueItem {
            id: uuid::Uuid::new_v4().to_string(),
            source_path: source_path.to_string(),
            profile_name: profile.name.clone(),
            profile_id: profile.id.clone(),
            format: profile.format.to_string(),
            status: QueueStatus::Pending,
            original_size,
            compressed_size: None,
            error: None,
        };
        self.items.push_back(item);
    }

    /// 次の未処理アイテムを取得
    pub fn next_pending(&mut self) -> Option<&mut QueueItem> {
        self.items.iter_mut().find(|item| item.status == QueueStatus::Pending)
    }

    /// アイテムのステータスを更新
    pub fn update_status(&mut self, id: &str, status: QueueStatus, compressed_size: Option<u64>, error: Option<String>) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.status = status.clone();
            item.compressed_size = compressed_size;
            item.error = error;

            // 完了または失敗の場合、completedリストに移動
            if status == QueueStatus::Completed || status == QueueStatus::Failed {
                let completed_item = item.clone();
                self.completed.insert(0, completed_item);
                if self.completed.len() > self.max_completed {
                    self.completed.truncate(self.max_completed);
                }
            }
        }

        // 完了/失敗アイテムをキューから削除
        self.items.retain(|i| i.status == QueueStatus::Pending || i.status == QueueStatus::Processing);
    }

    /// 特定のソースパスに対する全アイテムが完了しているか確認
    pub fn all_completed_for_source(&self, source_path: &str) -> bool {
        let pending_in_queue = self.items.iter().any(|i| i.source_path == source_path);
        !pending_in_queue
    }

    /// キューをクリア（Pendingのみ）
    pub fn clear_pending(&mut self) {
        self.items.retain(|i| i.status == QueueStatus::Processing);
    }

    /// 現在のキューアイテム一覧
    pub fn get_queue_items(&self) -> Vec<QueueItem> {
        self.items.iter().cloned().collect()
    }

    /// 最近の完了アイテム一覧
    pub fn get_completed_items(&self) -> Vec<QueueItem> {
        self.completed.clone()
    }
}
