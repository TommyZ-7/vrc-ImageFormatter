import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

const appWindow = getCurrentWindow();

export function TitleBar() {
  return (
    <div
      data-tauri-drag-region
      className="flex items-center justify-between h-8 bg-[#1a1a1a] select-none shrink-0"
      style={{ borderBottom: "1px solid rgba(255,255,255,0.05)" }}
      onPointerDown={(e) => {
        if (e.buttons === 1) {
          appWindow.startDragging();
        }
      }}
    >
      <div className="flex items-center gap-2 pl-3 pointer-events-none">
        <span className="text-xs font-semibold text-white/70">
          VRC Image Formatter
        </span>
      </div>

      <div className="flex h-full">
        <button
          id="btn-minimize"
          onClick={() => appWindow.minimize()}
          className="flex items-center justify-center w-11 h-full text-white/60 hover:bg-white/10 transition-colors duration-150"
        >
          <Minus size={14} />
        </button>
        <button
          id="btn-maximize"
          onClick={() => appWindow.toggleMaximize()}
          className="flex items-center justify-center w-11 h-full text-white/60 hover:bg-white/10 transition-colors duration-150"
        >
          <Square size={11} />
        </button>
        <button
          id="btn-close"
          onClick={() => appWindow.hide()}
          className="flex items-center justify-center w-11 h-full text-white/60 hover:bg-red-500/80 hover:text-white transition-colors duration-150"
        >
          <X size={14} />
        </button>
      </div>
    </div>
  );
}
