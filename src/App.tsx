import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";
import { TitleBar, Sidebar, PageContainer } from "./components/layout";
import {
  HomePage,
  CompressionPage,
  SettingsPage,
  AboutPage,
} from "./components/pages";
import { AppSnapshot, AppSettings } from "./types";

const defaultSnapshot: AppSnapshot = {
  settings: {
    watch_dir: null,
    profiles: [],
    keep_original: true,
    minimize_to_tray: true,
  },
  queue: [],
  completed: [],
  stats: {
    total_compressed: 0,
    total_original_bytes: 0,
    total_compressed_bytes: 0,
    session_compressed: 0,
  },
  is_watching: false,
};

function App() {
  const [currentPage, setCurrentPage] = useState("home");
  const [snapshot, setSnapshot] = useState<AppSnapshot>(defaultSnapshot);

  useEffect(() => {
    let unlistenState: (() => void) | undefined;

    const init = async () => {
      // 初期状態を取得
      const data = (await invoke("get_state")) as AppSnapshot;
      setSnapshot(data);

      // 状態更新イベントをリッスン
      unlistenState = await listen("state_updated", (event) => {
        setSnapshot(event.payload as AppSnapshot);
      });
    };

    init();

    return () => {
      unlistenState?.();
    };
  }, []);

  const handleSettingsUpdate = (settings: AppSettings) => {
    setSnapshot((prev) => ({ ...prev, settings }));
  };

  const renderPage = () => {
    switch (currentPage) {
      case "home":
        return <HomePage snapshot={snapshot} />;
      case "compression":
        return (
          <CompressionPage
            settings={snapshot.settings}
            onSettingsUpdate={handleSettingsUpdate}
          />
        );
      case "settings":
        return (
          <SettingsPage
            settings={snapshot.settings}
            onSettingsUpdate={handleSettingsUpdate}
          />
        );
      case "about":
        return <AboutPage />;
      default:
        return null;
    }
  };

  return (
    <div className="flex flex-col h-full bg-[#1a1a1a]">
      <TitleBar />
      <div className="flex flex-1 overflow-hidden">
        <Sidebar currentPage={currentPage} onPageChange={setCurrentPage} />
        <PageContainer currentPage={currentPage}>{renderPage()}</PageContainer>
      </div>
    </div>
  );
}

export default App;
