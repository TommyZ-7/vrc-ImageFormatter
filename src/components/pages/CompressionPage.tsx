import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Plus,
  Trash2,
  ChevronDown,
  ChevronUp,
  ArrowUp,
  ArrowDown,
  FolderOpen,
  RotateCcw,
  Image,
  Zap,
  Maximize2,
  FileOutput,
} from "lucide-react";
import {
  AppSettings,
  CompressionProfile,
  CompressionFormat,
  FORMAT_LABELS,
  FORMAT_OPTIONS,
} from "../../types";

type CompressionPageProps = {
  settings: AppSettings;
  onSettingsUpdate: (settings: AppSettings) => void;
};

export function CompressionPage({ settings, onSettingsUpdate }: CompressionPageProps) {
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const handleAddProfile = async () => {
    const updated = (await invoke("add_profile")) as AppSettings;
    onSettingsUpdate(updated);
    const newProfile = updated.profiles[updated.profiles.length - 1];
    if (newProfile) setExpandedId(newProfile.id);
  };

  const handleUpdateProfile = async (profile: CompressionProfile) => {
    const updated = (await invoke("update_profile", { profile })) as AppSettings;
    onSettingsUpdate(updated);
  };

  const handleRemoveProfile = async (profileId: string) => {
    const updated = (await invoke("remove_profile", { profileId })) as AppSettings;
    onSettingsUpdate(updated);
    if (expandedId === profileId) setExpandedId(null);
  };

  const handleToggleProfile = async (profileId: string) => {
    const updated = (await invoke("toggle_profile", { profileId })) as AppSettings;
    onSettingsUpdate(updated);
  };

  const handleMoveProfile = async (index: number, direction: "up" | "down") => {
    const ids = settings.profiles.map((p) => p.id);
    const targetIndex = direction === "up" ? index - 1 : index + 1;
    if (targetIndex < 0 || targetIndex >= ids.length) return;
    [ids[index], ids[targetIndex]] = [ids[targetIndex], ids[index]];
    const updated = (await invoke("reorder_profiles", { profileIds: ids })) as AppSettings;
    onSettingsUpdate(updated);
  };

  return (
    <div className="space-y-5 max-w-4xl">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold">圧縮設定</h1>
          <p className="text-xs text-white/40 mt-1">
            新規画像に対して上から順にリストの圧縮処理を実行します
          </p>
        </div>
        <button
          id="btn-add-profile"
          onClick={handleAddProfile}
          className="flex items-center gap-2 px-4 py-2 bg-[#0078d4] hover:bg-[#1a86d9] text-white text-sm font-medium rounded-lg transition-all duration-200 cursor-pointer hover:shadow-lg hover:shadow-blue-500/20"
        >
          <Plus size={16} />
          プロファイル追加
        </button>
      </div>

      {settings.profiles.length === 0 ? (
        <div className="bg-[#2d2d2d]/80 backdrop-blur-sm rounded-xl p-14 text-center border border-dashed border-white/10">
          <div className="w-12 h-12 rounded-full bg-white/5 flex items-center justify-center mx-auto mb-4">
            <Image size={22} className="text-white/30" />
          </div>
          <p className="text-white/40 text-sm mb-4">
            圧縮プロファイルがありません
          </p>
          <button
            onClick={handleAddProfile}
            className="text-[#0078d4] hover:text-[#1a86d9] text-sm font-medium cursor-pointer transition-colors"
          >
            最初のプロファイルを追加 →
          </button>
        </div>
      ) : (
        <div className="space-y-2">
          {settings.profiles.map((profile, index) => (
            <ProfileCard
              key={profile.id}
              profile={profile}
              index={index}
              totalCount={settings.profiles.length}
              isExpanded={expandedId === profile.id}
              onToggleExpand={() =>
                setExpandedId(expandedId === profile.id ? null : profile.id)
              }
              onUpdate={handleUpdateProfile}
              onRemove={() => handleRemoveProfile(profile.id)}
              onToggleEnabled={() => handleToggleProfile(profile.id)}
              onMove={(dir) => handleMoveProfile(index, dir)}
            />
          ))}
        </div>
      )}
    </div>
  );
}

// ─── Format Badge Colors ────────────────────────
const FORMAT_COLORS: Record<CompressionFormat, { bg: string; text: string; border: string }> = {
  Jpeg: { bg: "bg-amber-500/10", text: "text-amber-400", border: "border-amber-500/20" },
  Webp: { bg: "bg-sky-500/10", text: "text-sky-400", border: "border-sky-500/20" },
  Avif: { bg: "bg-violet-500/10", text: "text-violet-400", border: "border-violet-500/20" },
  JpegXl: { bg: "bg-emerald-500/10", text: "text-emerald-400", border: "border-emerald-500/20" },
};

// ─── Speed Labels ───────────────────────────────
const SPEED_LABEL = (v: number) => {
  if (v <= 2) return "最高品質";
  if (v <= 4) return "高品質";
  if (v <= 6) return "バランス";
  if (v <= 8) return "高速";
  return "最速";
};

type ProfileCardProps = {
  profile: CompressionProfile;
  index: number;
  totalCount: number;
  isExpanded: boolean;
  onToggleExpand: () => void;
  onUpdate: (profile: CompressionProfile) => void;
  onRemove: () => void;
  onToggleEnabled: () => void;
  onMove: (direction: "up" | "down") => void;
};

function ProfileCard({
  profile,
  index,
  totalCount,
  isExpanded,
  onToggleExpand,
  onUpdate,
  onRemove,
  onToggleEnabled,
  onMove,
}: ProfileCardProps) {
  const handleFieldChange = (field: Partial<CompressionProfile>) => {
    onUpdate({ ...profile, ...field });
  };

  const handleChooseOutputDir = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") {
      handleFieldChange({ output_dir: dir });
    }
  };

  const fmtColor = FORMAT_COLORS[profile.format];
  const hasSpeedSetting = profile.format === "Avif" || profile.format === "JpegXl";

  return (
    <div
      className={`rounded-xl border transition-all duration-300 overflow-hidden ${
        profile.enabled
          ? "bg-[#1e1e1e]/80 border-white/[0.06] hover:border-white/10"
          : "bg-[#1e1e1e]/40 border-white/[0.04] opacity-60"
      }`}
    >
      {/* ── Header ── */}
      <div className="flex items-center gap-2.5 px-4 py-3">
        {/* Move buttons */}
        <div className="flex flex-col gap-0.5 shrink-0">
          <button
            onClick={() => onMove("up")}
            disabled={index === 0}
            className="p-0.5 text-white/20 hover:text-white/50 disabled:opacity-20 cursor-pointer disabled:cursor-default transition-colors"
          >
            <ArrowUp size={11} />
          </button>
          <button
            onClick={() => onMove("down")}
            disabled={index === totalCount - 1}
            className="p-0.5 text-white/20 hover:text-white/50 disabled:opacity-20 cursor-pointer disabled:cursor-default transition-colors"
          >
            <ArrowDown size={11} />
          </button>
        </div>

        {/* Enable toggle */}
        <ToggleSwitch enabled={profile.enabled} onChange={() => onToggleEnabled()} />

        {/* Profile info */}
        <div
          className="flex-1 min-w-0 cursor-pointer select-none"
          onClick={onToggleExpand}
        >
          <div className="flex items-center gap-2">
            <span className="text-sm font-medium truncate">{profile.name}</span>
            <span
              className={`text-[10px] px-2 py-0.5 rounded-full border font-medium ${fmtColor.bg} ${fmtColor.text} ${fmtColor.border}`}
            >
              {FORMAT_LABELS[profile.format]}
            </span>
            {profile.lossless && (
              <span className="text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 font-medium">
                Lossless
              </span>
            )}
          </div>
          <div className="text-[11px] text-white/25 mt-0.5 flex items-center gap-1.5">
            {!profile.lossless && <span>Q{profile.quality}</span>}
            {hasSpeedSetting && <span>• S{profile.encode_speed}</span>}
            {profile.resize_enabled && <span>• {profile.width}×{profile.height}</span>}
            {profile.suffix && <span>• {profile.suffix}</span>}
          </div>
        </div>

        <button
          onClick={onToggleExpand}
          className={`p-1.5 rounded-md text-white/30 hover:text-white/60 hover:bg-white/5 cursor-pointer transition-all duration-200 ${
            isExpanded ? "rotate-0" : ""
          }`}
        >
          {isExpanded ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
        </button>
      </div>

      {/* ── Expanded Settings ── */}
      {isExpanded && (
        <div className="border-t border-white/[0.04] px-4 pt-4 pb-5">
          {/* Row 1: Name + Format */}
          <div className="grid grid-cols-2 gap-4 mb-4">
            <SettingGroup icon={<Image size={13} />} title="基本">
              <FieldLabel label="プロファイル名" />
              <input
                type="text"
                value={profile.name}
                onChange={(e) => handleFieldChange({ name: e.target.value })}
                onBlur={() => onUpdate(profile)}
                className="w-full bg-[#141414] border border-white/[0.06] rounded-lg px-3 py-2 text-sm text-white focus:border-[#0078d4] outline-none transition-colors"
              />
              <FieldLabel label="フォーマット" className="mt-3" />
              <div className="flex gap-1.5">
                {FORMAT_OPTIONS.map((fmt) => {
                  const c = FORMAT_COLORS[fmt];
                  const active = profile.format === fmt;
                  return (
                    <button
                      key={fmt}
                      onClick={() => handleFieldChange({ format: fmt })}
                      className={`flex-1 py-1.5 text-xs rounded-lg border transition-all duration-200 cursor-pointer font-medium ${
                        active
                          ? `${c.bg} ${c.text} ${c.border}`
                          : "border-white/[0.06] text-white/30 hover:border-white/10 hover:text-white/50"
                      }`}
                    >
                      {FORMAT_LABELS[fmt]}
                    </button>
                  );
                })}
              </div>
            </SettingGroup>

            <SettingGroup icon={<Zap size={13} />} title="エンコード">
              {/* Lossless toggle */}
              {profile.format !== "Jpeg" && (
                <div className="flex items-center justify-between mb-3">
                  <FieldLabel label="ロスレス" className="!mb-0" />
                  <ToggleSwitch
                    enabled={profile.lossless}
                    onChange={(v) => handleFieldChange({ lossless: v })}
                  />
                </div>
              )}

              {/* Quality slider */}
              {!profile.lossless && (
                <div className="mb-3">
                  <FieldLabel label={`品質: ${profile.quality}`} />
                  <div className="flex items-center gap-2">
                    <input
                      type="range"
                      min={1}
                      max={100}
                      value={profile.quality}
                      onChange={(e) =>
                        handleFieldChange({ quality: parseInt(e.target.value) })
                      }
                      className="flex-1 accent-[#0078d4]"
                    />
                    <input
                      type="number"
                      min={1}
                      max={100}
                      value={profile.quality}
                      onChange={(e) => {
                        const v = Math.max(1, Math.min(100, parseInt(e.target.value) || 1));
                        handleFieldChange({ quality: v });
                      }}
                      className="bg-[#141414] border border-white/[0.06] rounded-lg px-2 py-1 text-xs text-white w-14 text-center outline-none focus:border-[#0078d4]"
                    />
                  </div>
                </div>
              )}

              {/* Speed slider */}
              {hasSpeedSetting && (
                <div>
                  <FieldLabel label={`速度: ${profile.encode_speed} — ${SPEED_LABEL(profile.encode_speed)}`} />
                  <div className="flex items-center gap-2">
                    <span className="text-[10px] text-white/20 shrink-0">品質</span>
                    <input
                      type="range"
                      min={1}
                      max={10}
                      value={profile.encode_speed}
                      onChange={(e) =>
                        handleFieldChange({ encode_speed: parseInt(e.target.value) })
                      }
                      className="flex-1 accent-[#0078d4]"
                    />
                    <span className="text-[10px] text-white/20 shrink-0">速度</span>
                    <input
                      type="number"
                      min={1}
                      max={10}
                      value={profile.encode_speed}
                      onChange={(e) => {
                        const v = Math.max(1, Math.min(10, parseInt(e.target.value) || 1));
                        handleFieldChange({ encode_speed: v });
                      }}
                      className="bg-[#141414] border border-white/[0.06] rounded-lg px-2 py-1 text-xs text-white w-11 text-center outline-none focus:border-[#0078d4]"
                    />
                  </div>
                </div>
              )}

              {/* Placeholder when no encode options visible */}
              {profile.format === "Jpeg" && profile.lossless && (
                <p className="text-xs text-white/20 italic">JPEG にはロスレスオプションがありません</p>
              )}
            </SettingGroup>
          </div>

          {/* Row 2: Resize + Output */}
          <div className="grid grid-cols-2 gap-4">
            <SettingGroup icon={<Maximize2 size={13} />} title="リサイズ">
              <div className="flex items-center justify-between mb-3">
                <FieldLabel label="有効" className="!mb-0" />
                <ToggleSwitch
                  enabled={profile.resize_enabled}
                  onChange={(v) => handleFieldChange({ resize_enabled: v })}
                />
              </div>
              {profile.resize_enabled && (
                <>
                  <div className="flex items-center justify-between mb-1.5">
                    <FieldLabel label="解像度" className="!mb-0" />
                    <div className="flex items-center gap-1.5">
                      <button
                        onClick={() => handleFieldChange({ width: 1280, height: 720 })}
                        className="px-1.5 py-0.5 text-[9px] rounded bg-white/5 border border-white/10 text-white/50 hover:bg-white/10 hover:text-white/80 transition-colors cursor-pointer"
                      >
                        HD
                      </button>
                      <button
                        onClick={() => handleFieldChange({ width: 1920, height: 1080 })}
                        className="px-1.5 py-0.5 text-[9px] rounded bg-white/5 border border-white/10 text-white/50 hover:bg-white/10 hover:text-white/80 transition-colors cursor-pointer"
                      >
                        FHD
                      </button>
                      <button
                        onClick={() => handleFieldChange({ width: 2560, height: 1440 })}
                        className="px-1.5 py-0.5 text-[9px] rounded bg-white/5 border border-white/10 text-white/50 hover:bg-white/10 hover:text-white/80 transition-colors cursor-pointer"
                      >
                        2K
                      </button>
                      <button
                        onClick={() => handleFieldChange({ width: 3840, height: 2160 })}
                        className="px-1.5 py-0.5 text-[9px] rounded bg-white/5 border border-white/10 text-white/50 hover:bg-white/10 hover:text-white/80 transition-colors cursor-pointer"
                      >
                        4K
                      </button>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 mb-3">
                    <input
                      type="number"
                      value={profile.width}
                      onChange={(e) =>
                        handleFieldChange({ width: parseInt(e.target.value) || 1 })
                      }
                      onBlur={() => onUpdate(profile)}
                      className="bg-[#141414] border border-white/[0.06] rounded-lg px-2 py-1.5 text-xs text-white w-20 text-center outline-none focus:border-[#0078d4]"
                    />
                    <span className="text-white/20 text-xs">×</span>
                    <input
                      type="number"
                      value={profile.height}
                      onChange={(e) =>
                        handleFieldChange({ height: parseInt(e.target.value) || 1 })
                      }
                      onBlur={() => onUpdate(profile)}
                      className="bg-[#141414] border border-white/[0.06] rounded-lg px-2 py-1.5 text-xs text-white w-20 text-center outline-none focus:border-[#0078d4]"
                    />
                  </div>
                  <div className="flex items-center justify-between">
                    <FieldLabel label="アスペクト比維持" className="!mb-0" />
                    <ToggleSwitch
                      enabled={profile.maintain_aspect}
                      onChange={(v) => handleFieldChange({ maintain_aspect: v })}
                    />
                  </div>
                </>
              )}
            </SettingGroup>

            <SettingGroup icon={<FileOutput size={13} />} title="出力">
              <FieldLabel label="サフィックス" />
              <input
                type="text"
                value={profile.suffix}
                onChange={(e) => handleFieldChange({ suffix: e.target.value })}
                onBlur={() => onUpdate(profile)}
                placeholder="例: _compressed"
                className="w-full bg-[#141414] border border-white/[0.06] rounded-lg px-3 py-2 text-sm text-white focus:border-[#0078d4] outline-none transition-colors placeholder:text-white/15 mb-3"
              />
              <FieldLabel label="出力先フォルダ" />
              <div className="flex items-center gap-2">
                <div className="flex-1 bg-[#141414] border border-white/[0.06] rounded-lg px-3 py-2 text-xs text-white/35 truncate">
                  {profile.output_dir || "デフォルト (compressed/)"}
                </div>
                <button
                  onClick={handleChooseOutputDir}
                  className="p-2 rounded-lg text-white/30 hover:text-white/60 hover:bg-white/5 cursor-pointer transition-colors"
                  title="フォルダを選択"
                >
                  <FolderOpen size={14} />
                </button>
                {profile.output_dir && (
                  <button
                    onClick={() => handleFieldChange({ output_dir: null })}
                    className="p-2 rounded-lg text-white/30 hover:text-white/60 hover:bg-white/5 cursor-pointer transition-colors"
                    title="デフォルトに戻す"
                  >
                    <RotateCcw size={14} />
                  </button>
                )}
              </div>
            </SettingGroup>
          </div>

          {/* Delete */}
          <div className="mt-4 pt-3 border-t border-white/[0.04] flex justify-end">
            <button
              onClick={onRemove}
              className="flex items-center gap-1.5 px-3 py-1.5 text-red-400/70 hover:text-red-400 hover:bg-red-500/10 text-xs rounded-lg cursor-pointer transition-all duration-200"
            >
              <Trash2 size={12} />
              削除
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

// ─── Sub-components ─────────────────────────────

function SettingGroup({
  icon,
  title,
  children,
}: {
  icon: React.ReactNode;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <div className="bg-[#141414]/50 rounded-xl border border-white/[0.04] p-3.5">
      <div className="flex items-center gap-1.5 mb-3">
        <span className="text-white/25">{icon}</span>
        <span className="text-[11px] font-semibold text-white/35 uppercase tracking-wider">
          {title}
        </span>
      </div>
      {children}
    </div>
  );
}

function FieldLabel({ label, className = "" }: { label: string; className?: string }) {
  return (
    <div className={`text-[11px] text-white/40 mb-1.5 ${className}`}>{label}</div>
  );
}

function ToggleSwitch({
  enabled,
  onChange,
}: {
  enabled: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      onClick={() => onChange(!enabled)}
      className={`w-9 h-5 rounded-full transition-all duration-200 cursor-pointer shrink-0 ${
        enabled ? "bg-[#0078d4] shadow-sm shadow-blue-500/30" : "bg-white/10"
      }`}
    >
      <div
        className={`w-3.5 h-3.5 bg-white rounded-full transition-transform duration-200 mx-0.5 ${
          enabled ? "translate-x-4" : "translate-x-0"
        }`}
      />
    </button>
  );
}
