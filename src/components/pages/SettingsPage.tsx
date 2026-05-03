import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useEffect, useState } from "react";
import {
  FolderOpen,
  RotateCcw,
  MonitorUp,
  Eye,
} from "lucide-react";
import { AppSettings } from "../../types";

type SettingsPageProps = {
  settings: AppSettings;
  onSettingsUpdate: (settings: AppSettings) => void;
};

export function SettingsPage({ settings, onSettingsUpdate }: SettingsPageProps) {
  const [autoStartEnabled, setAutoStartEnabled] = useState(false);
  const [defaultWatchDir, setDefaultWatchDir] = useState<string | null>(null);

  useEffect(() => {
    isEnabled().then(setAutoStartEnabled).catch(() => {});
    invoke("get_default_watch_dir_cmd").then((dir) =>
      setDefaultWatchDir(dir as string | null)
    );
  }, []);

  const handleChooseWatchDir = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") {
      const updated = (await invoke("set_watch_dir", { watchDir: dir })) as AppSettings;
      onSettingsUpdate(updated);
    }
  };

  const handleResetWatchDir = async () => {
    const updated = (await invoke("set_watch_dir", { watchDir: null })) as AppSettings;
    onSettingsUpdate(updated);
  };

  const handleToggleAutoStart = async () => {
    if (autoStartEnabled) {
      await disable();
      setAutoStartEnabled(false);
    } else {
      await enable();
      setAutoStartEnabled(true);
    }
  };

  const handleToggleKeepOriginal = async () => {
    const updated = (await invoke("set_keep_original", {
      keep: !settings.keep_original,
    })) as AppSettings;
    onSettingsUpdate(updated);
  };

  const handleToggleMinimizeToTray = async () => {
    const updated = (await invoke("set_minimize_to_tray", {
      enabled: !settings.minimize_to_tray,
    })) as AppSettings;
    onSettingsUpdate(updated);
  };

  return (
    <div className="space-y-6 max-w-3xl">
      <h1 className="text-xl font-semibold">アプリ設定</h1>

      {/* 監視フォルダ */}
      <SettingSection title="監視フォルダ" icon={<FolderOpen size={16} />}>
        <div className="space-y-3">
          <div className="flex items-center justify-between">
            <div>
              <div className="text-sm text-white/80">
                {settings.watch_dir || defaultWatchDir || "未設定"}
              </div>
              <div className="text-xs text-white/30 mt-0.5">
                {settings.watch_dir
                  ? "カスタムパス"
                  : "デフォルト (VRChat画像フォルダ)"}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button
                onClick={handleChooseWatchDir}
                className="flex items-center gap-1.5 px-3 py-1.5 bg-white/5 hover:bg-white/10 text-white/70 text-xs rounded-md transition-colors cursor-pointer"
              >
                <FolderOpen size={13} />
                変更
              </button>
              {settings.watch_dir && (
                <button
                  onClick={handleResetWatchDir}
                  className="flex items-center gap-1.5 px-3 py-1.5 bg-white/5 hover:bg-white/10 text-white/70 text-xs rounded-md transition-colors cursor-pointer"
                >
                  <RotateCcw size={13} />
                  リセット
                </button>
              )}
            </div>
          </div>
        </div>
      </SettingSection>

      {/* 一般設定 */}
      <SettingSection title="一般" icon={<MonitorUp size={16} />}>
        <div className="space-y-4">
          <SettingToggle
            label="Windows起動時に自動起動"
            description="PCの起動時にアプリを自動的に開始します"
            enabled={autoStartEnabled}
            onChange={handleToggleAutoStart}
          />
          <SettingToggle
            label="閉じる時にトレイに最小化"
            description="ウィンドウを閉じてもバックグラウンドで動作を継続します"
            enabled={settings.minimize_to_tray}
            onChange={handleToggleMinimizeToTray}
          />
        </div>
      </SettingSection>

      {/* 画像設定 */}
      <SettingSection title="画像処理" icon={<Eye size={16} />}>
        <div className="space-y-4">
          <SettingToggle
            label="元画像を保持する"
            description="圧縮後に元のPNG画像を残します。オフにすると元画像は削除されます"
            enabled={settings.keep_original}
            onChange={handleToggleKeepOriginal}
          />
        </div>
      </SettingSection>
    </div>
  );
}

function SettingSection({
  title,
  icon,
  children,
}: {
  title: string;
  icon: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <div className="bg-[#2d2d2d] rounded-lg border border-white/5">
      <div className="flex items-center gap-2 px-4 py-3 border-b border-white/5">
        <span className="text-white/40">{icon}</span>
        <h2 className="text-sm font-medium text-white/70">{title}</h2>
      </div>
      <div className="px-4 py-4">{children}</div>
    </div>
  );
}

function SettingToggle({
  label,
  description,
  enabled,
  onChange,
}: {
  label: string;
  description: string;
  enabled: boolean;
  onChange: () => void;
}) {
  return (
    <div className="flex items-center justify-between">
      <div>
        <div className="text-sm text-white/80">{label}</div>
        <div className="text-xs text-white/30 mt-0.5">{description}</div>
      </div>
      <button
        onClick={onChange}
        className={`w-9 h-5 rounded-full transition-colors duration-200 shrink-0 cursor-pointer ${
          enabled ? "bg-[#0078d4]" : "bg-white/15"
        }`}
      >
        <div
          className={`w-3.5 h-3.5 bg-white rounded-full transition-transform duration-200 mx-0.5 ${
            enabled ? "translate-x-4" : "translate-x-0"
          }`}
        />
      </button>
    </div>
  );
}
