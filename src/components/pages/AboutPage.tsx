

export function AboutPage() {
  return (
    <div className="space-y-6 max-w-3xl">
      <h1 className="text-xl font-semibold">このアプリについて</h1>

      <div className="bg-[#2d2d2d] rounded-lg border border-white/5 p-6">
        <div className="flex items-center gap-4 mb-6">
          <div className="w-14 h-14 bg-gradient-to-br from-[#0078d4] to-[#00b4d8] rounded-xl flex items-center justify-center shadow-lg shadow-[#0078d4]/20">
            <span className="text-2xl font-bold text-white">IF</span>
          </div>
          <div>
            <h2 className="text-lg font-semibold">VRC Image Formatter</h2>
            <p className="text-xs text-white/40">バージョン 0.1.0</p>
          </div>
        </div>

        <p className="text-sm text-white/60 leading-relaxed mb-6">
          VRChatの画像フォルダを自動的に監視し、新しい画像が撮影された際に
          設定したプロファイルに基づいて自動圧縮を行うツールです。
          JPEG、WebP、AVIFなど複数のフォーマットに対応し、
          1つの画像に対して複数の圧縮設定を同時に適用できます。
        </p>

        <div className="h-px bg-white/5 my-4" />

        <div>
          <h3 className="text-sm font-medium text-white/60 mb-2">開発者</h3>
          <a
            href="https://x.com/TommyZ794685"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 text-sm text-[#0078d4] hover:text-[#1a86d9] transition-colors"
          >
            TommyZ7
          </a>
        </div>
      </div>
    </div>
  );
}
