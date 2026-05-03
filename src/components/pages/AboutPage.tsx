import { Heart } from "lucide-react";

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

        <h3 className="text-sm font-medium text-white/50 mb-3">使用技術</h3>
        <div className="grid grid-cols-2 gap-2">
          <TechItem name="Tauri v2" description="デスクトップアプリフレームワーク" />
          <TechItem name="React" description="UIフレームワーク" />
          <TechItem name="Rust" description="バックエンド処理" />
          <TechItem name="TailwindCSS v4" description="スタイリング" />
          <TechItem name="image (crate)" description="画像処理・JPEG" />
          <TechItem name="webp (crate)" description="WebPエンコード" />
          <TechItem name="ravif (crate)" description="AVIFエンコード" />
          <TechItem name="notify (crate)" description="ファイル監視" />
        </div>

        <div className="h-px bg-white/5 my-4" />

        <div className="flex items-center gap-1.5 text-xs text-white/30">
          <span>Made with</span>
          <Heart size={12} className="text-red-400" fill="currentColor" />
          <span>for VRChat community</span>
        </div>
      </div>
    </div>
  );
}

function TechItem({ name, description }: { name: string; description: string }) {
  return (
    <div className="bg-[#1a1a1a] rounded-md px-3 py-2">
      <div className="text-xs font-medium text-white/70">{name}</div>
      <div className="text-xs text-white/30">{description}</div>
    </div>
  );
}
