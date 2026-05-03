import { Home, SlidersHorizontal, Settings, Info } from "lucide-react";

type SidebarProps = {
  currentPage: string;
  onPageChange: (page: string) => void;
};

const navItems = [
  { id: "home", label: "ホーム", icon: Home },
  { id: "compression", label: "圧縮設定", icon: SlidersHorizontal },
  { id: "settings", label: "アプリ設定", icon: Settings },
  { id: "about", label: "このアプリについて", icon: Info },
];

export function Sidebar({ currentPage, onPageChange }: SidebarProps) {
  return (
    <aside className="flex flex-col w-48 shrink-0 bg-[#202020] border-r border-white/5">
      <nav className="flex flex-col gap-0.5 p-2 mt-1">
        {navItems.map((item) => {
          const isActive = currentPage === item.id;
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              id={`nav-${item.id}`}
              onClick={() => onPageChange(item.id)}
              className={`
                flex items-center gap-3 px-3 py-2.5 rounded-md text-sm font-medium
                transition-all duration-150 cursor-pointer
                ${
                  isActive
                    ? "bg-white/10 text-white"
                    : "text-white/50 hover:text-white/80 hover:bg-white/5"
                }
              `}
            >
              <Icon
                size={18}
                className={`shrink-0 ${isActive ? "text-[#0078d4]" : ""}`}
              />
              <span>{item.label}</span>
            </button>
          );
        })}
      </nav>

      {/* Bottom accent line */}
      <div className="mt-auto p-3">
        <div className="h-px bg-gradient-to-r from-transparent via-white/10 to-transparent" />
      </div>
    </aside>
  );
}
