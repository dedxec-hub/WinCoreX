import { Monitor, Trash2, Power, Activity, Settings, HardDrive, type LucideIcon } from "lucide-react";
import { cn } from "../lib/utils";
import { useI18n } from "../lib/i18n";

export type PageId = "home" | "cleanup" | "memory" | "startup" | "processes" | "settings";

export interface NavItem {
  id: PageId;
  icon: LucideIcon;
  labelKey: string;
}

export const PAGE_GROUPS: { labelKey: string; items: NavItem[] }[] = [
  {
    labelKey: "nav.group.system",
    items: [
      { id: "home", icon: Monitor, labelKey: "nav.home" },
      { id: "cleanup", icon: Trash2, labelKey: "nav.temizleme" },
      { id: "memory", icon: HardDrive, labelKey: "nav.bellek_temizleme" },
      { id: "startup", icon: Power, labelKey: "nav.baslangic" },
      { id: "processes", icon: Activity, labelKey: "nav.islemler" },
    ],
  },
  {
    labelKey: "nav.group.app",
    items: [{ id: "settings", icon: Settings, labelKey: "nav.settings" }],
  },
];

export interface SidebarProps {
  activePage: PageId;
  onNavigate: (page: PageId) => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
}

export function Sidebar({ activePage, onNavigate, collapsed, onToggleCollapsed }: SidebarProps) {
  const { t } = useI18n();

  return (
    <aside
      className={cn(
        "relative z-10 flex flex-col border-r border-[var(--border)] bg-[var(--rail)]",
        collapsed ? "w-14 flex-none" : "w-[150px]",
      )}
    >
      <div className="flex h-10 items-center justify-between px-2">
        <button
          onClick={onToggleCollapsed}
          className="p-1.5 rounded-md hover:bg-[var(--border)] text-[var(--text-soft)]"
          title={collapsed ? "Menüyü geniştlet" : "Menüyü daralt"}
          aria-label={collapsed ? "Menüyü geniştlet" : "Menüyü daralt"}
        >
          <Settings size={14} className="text-[var(--text-soft)]" />
        </button>
      </div>

      <nav className="flex-1 flex-col px-1.5 py-2 overflow-y-auto">
        {PAGE_GROUPS.map((group) => (
          <div key={group.labelKey} className="mb-2">
            {!collapsed && (
              <span className="px-2 text-[9px] font-semibold text-[var(--faint)] uppercase tracking-wider mb-1">
                {t(group.labelKey)}
              </span>
            )}
            {group.items.map((item) => {
              const active = activePage === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => onNavigate(item.id)}
                  className={cn(
                    "flex w-full items-center gap-2.5 px-2.5 py-2 rounded-lg text-start transition-colors",
                    active
                      ? "bg-accent text-[var(--bg)] shadow-[0_0_0_1px_rgba(45,212,191,0.2)]"
                      : "text-[var(--text-soft)] hover:bg-[var(--panel-2)] hover:text-[var(--text)]",
                  )}
                  type="button"
                >
                  <div className="shrink-0 h-5 w-5 flex items-center justify-center">
                    <item.icon size={14} className={cn("text-[var(--text-soft)]", active ? "text-[var(--bg)]" : "")} />
                  </div>
                  {!collapsed && (
                    <span className="min-w-0 truncate text-[12px] font-medium leading-none">
                      {t(item.labelKey)}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        ))}
      </nav>

    </aside>
  );
}