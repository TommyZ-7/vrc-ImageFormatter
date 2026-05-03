import {
  ImageDown,
  HardDrive,
  TrendingDown,
  Zap,
  Clock,
  CheckCircle2,
  XCircle,
  Loader2,
} from "lucide-react";
import { AppSnapshot, QueueItem, formatBytes, compressionRatio } from "../../types";

type HomePageProps = {
  snapshot: AppSnapshot;
};

export function HomePage({ snapshot }: HomePageProps) {
  const { stats, queue, completed, is_watching } = snapshot;

  const savedBytes = stats.total_original_bytes - stats.total_compressed_bytes;
  const avgRatio =
    stats.total_original_bytes > 0
      ? compressionRatio(stats.total_original_bytes, stats.total_compressed_bytes)
      : "—";

  return (
    <div className="space-y-6 max-w-4xl">
      <div className="flex items-center justify-between">
        <h1 className="text-xl font-semibold">ホーム</h1>
        <div className="flex items-center gap-2">
          <span
            className={`inline-block w-2 h-2 rounded-full ${
              is_watching ? "bg-emerald-400 animate-pulse" : "bg-white/20"
            }`}
          />
          <span className="text-xs text-white/50">
            {is_watching ? "監視中" : "停止中"}
          </span>
        </div>
      </div>

      {/* 統計カード */}
      <div className="grid grid-cols-4 gap-3">
        <StatCard
          icon={<ImageDown size={20} />}
          label="総圧縮数"
          value={stats.total_compressed.toString()}
          accent="#0078d4"
        />
        <StatCard
          icon={<Zap size={20} />}
          label="今回のセッション"
          value={stats.session_compressed.toString()}
          accent="#8b5cf6"
        />
        <StatCard
          icon={<HardDrive size={20} />}
          label="節約容量"
          value={formatBytes(savedBytes > 0 ? savedBytes : 0)}
          accent="#10b981"
        />
        <StatCard
          icon={<TrendingDown size={20} />}
          label="平均圧縮率"
          value={avgRatio}
          accent="#f59e0b"
        />
      </div>

      {/* キューリスト */}
      <div>
        <h2 className="text-sm font-medium text-white/60 mb-3 flex items-center gap-2">
          <Clock size={14} />
          処理キュー
          {queue.length > 0 && (
            <span className="bg-[#0078d4]/20 text-[#0078d4] text-xs px-2 py-0.5 rounded-full">
              {queue.length}
            </span>
          )}
        </h2>
        {queue.length === 0 ? (
          <div className="bg-[#2d2d2d] rounded-lg p-8 text-center text-white/30 text-sm">
            処理待ちのアイテムはありません
          </div>
        ) : (
          <div className="space-y-1.5">
            {queue.map((item) => (
              <QueueItemRow key={item.id} item={item} />
            ))}
          </div>
        )}
      </div>

      {/* 最近の処理結果 */}
      <div>
        <h2 className="text-sm font-medium text-white/60 mb-3 flex items-center gap-2">
          <CheckCircle2 size={14} />
          最近の処理結果
        </h2>
        {completed.length === 0 ? (
          <div className="bg-[#2d2d2d] rounded-lg p-8 text-center text-white/30 text-sm">
            処理結果はまだありません
          </div>
        ) : (
          <div className="space-y-1.5">
            {completed.slice(0, 20).map((item) => (
              <QueueItemRow key={item.id} item={item} />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function StatCard({
  icon,
  label,
  value,
  accent,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  accent: string;
}) {
  return (
    <div className="bg-[#2d2d2d] rounded-lg p-4 border border-white/5 hover:border-white/10 transition-colors">
      <div className="flex items-center gap-2 mb-2">
        <div style={{ color: accent }}>{icon}</div>
        <span className="text-xs text-white/50">{label}</span>
      </div>
      <div className="text-2xl font-bold tracking-tight">{value}</div>
    </div>
  );
}

function QueueItemRow({ item }: { item: QueueItem }) {
  const filename = item.source_path.split(/[\\/]/).pop() || item.source_path;

  return (
    <div className="flex items-center gap-3 bg-[#2d2d2d] rounded-lg px-4 py-2.5 border border-white/5">
      <StatusIcon status={item.status} />
      <div className="flex-1 min-w-0">
        <div className="text-sm text-white/90 truncate">{filename}</div>
        <div className="text-xs text-white/40">
          {item.profile_name} • {item.format.toUpperCase()}
        </div>
      </div>
      <div className="text-right shrink-0">
        {item.status === "Completed" && item.compressed_size != null ? (
          <div>
            <div className="text-xs text-emerald-400">
              {compressionRatio(item.original_size, item.compressed_size)}
            </div>
            <div className="text-xs text-white/30">
              {formatBytes(item.original_size)} → {formatBytes(item.compressed_size)}
            </div>
          </div>
        ) : item.status === "Failed" ? (
          <div className="text-xs text-red-400 max-w-[200px] truncate">
            {item.error || "エラー"}
          </div>
        ) : (
          <div className="text-xs text-white/30">{formatBytes(item.original_size)}</div>
        )}
      </div>
    </div>
  );
}

function StatusIcon({ status }: { status: string }) {
  switch (status) {
    case "Processing":
      return <Loader2 size={16} className="text-[#0078d4] animate-spin" />;
    case "Completed":
      return <CheckCircle2 size={16} className="text-emerald-400" />;
    case "Failed":
      return <XCircle size={16} className="text-red-400" />;
    default:
      return <Clock size={16} className="text-white/30" />;
  }
}
