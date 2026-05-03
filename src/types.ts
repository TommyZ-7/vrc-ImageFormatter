// ============ 圧縮フォーマット ============
export type CompressionFormat = "Jpeg" | "JpegXl" | "Webp" | "Avif";

// ============ 圧縮プロファイル ============
export type CompressionProfile = {
  id: string;
  name: string;
  enabled: boolean;
  format: CompressionFormat;
  quality: number;
  lossless: boolean;
  resize_enabled: boolean;
  width: number;
  height: number;
  maintain_aspect: boolean;
  output_dir: string | null;
  suffix: string;
  encode_speed: number;
};

// ============ キューアイテム ============
export type QueueStatus = "Pending" | "Processing" | "Completed" | "Failed";

export type QueueItem = {
  id: string;
  source_path: string;
  profile_name: string;
  profile_id: string;
  format: string;
  status: QueueStatus;
  original_size: number;
  compressed_size: number | null;
  error: string | null;
};

// ============ 圧縮統計 ============
export type CompressionStats = {
  total_compressed: number;
  total_original_bytes: number;
  total_compressed_bytes: number;
  session_compressed: number;
};

// ============ アプリ設定 ============
export type AppSettings = {
  watch_dir: string | null;
  profiles: CompressionProfile[];
  keep_original: boolean;
  minimize_to_tray: boolean;
};

// ============ アプリスナップショット ============
export type AppSnapshot = {
  settings: AppSettings;
  queue: QueueItem[];
  completed: QueueItem[];
  stats: CompressionStats;
  is_watching: boolean;
};

// ============ ユーティリティ ============
export const FORMAT_LABELS: Record<CompressionFormat, string> = {
  Jpeg: "JPEG",
  JpegXl: "JPEG XL",
  Webp: "WebP",
  Avif: "AVIF",
};

export const FORMAT_OPTIONS: CompressionFormat[] = ["Jpeg", "Webp", "Avif", "JpegXl"];

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + " " + sizes[i];
}

export function compressionRatio(original: number, compressed: number): string {
  if (original === 0) return "0%";
  const ratio = ((1 - compressed / original) * 100).toFixed(1);
  return `${ratio}%`;
}
