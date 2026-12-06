import {
  AppWindow,
  ArrowRightLeft,
  CopyCheck,
  EyeOff,
  FolderTree,
  HardDrive,
  History,
  PanelLeftClose,
  PanelLeftOpen,
} from "lucide-react";
import type { NavPage } from "../types/lithos";
import { formatBytes } from "../utils/format";

interface SidebarProps {
  currentPage: NavPage;
  onNavigate: (page: NavPage) => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  hasScan: boolean;
  scanning: boolean;
  stagedCount: number;
  stagedBytes: number;
  drawerOpen: boolean;
  onToggleDrawer: () => void;
}

const NAV_ITEMS: Array<{
  id: NavPage;
  label: string;
  shortcut: string;
  icon: typeof HardDrive;
  requiresScan?: boolean;
}> = [
  { id: "volumes", label: "Volumenes", shortcut: "1", icon: HardDrive },
  { id: "explorer", label: "Explorador", shortcut: "2", icon: FolderTree, requiresScan: true },
  { id: "hidden_audit", label: "Peso oculto", shortcut: "3", icon: EyeOff, requiresScan: true },
  { id: "apps", label: "Aplicaciones", shortcut: "4", icon: AppWindow },
  { id: "duplicates", label: "Duplicados", shortcut: "5", icon: CopyCheck, requiresScan: true },
  { id: "journal", label: "Historial", shortcut: "6", icon: History },
];

export function Sidebar({
  currentPage,
  onNavigate,
  collapsed,
  onToggleCollapse,
  hasScan,
  scanning,
  stagedCount,
  stagedBytes,
  drawerOpen,
  onToggleDrawer,
}: SidebarProps) {
  return (
    <aside
      className="flex flex-col rounded-xl glass-panel shrink-0 transition-[width] duration-[180ms] ease-[cubic-bezier(0.22,1,0.36,1)] overflow-hidden"
      style={{ width: collapsed ? 56 : 214 }}
    >
      <div className="flex items-center justify-between h-10 px-2.5 border-b border-[#1f2228]">
        {!collapsed && (
          <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[#989da6] pl-1">
            Navegacion
          </span>
        )}
        <button
          type="button"
          onClick={onToggleCollapse}
          title={collapsed ? "Expandir panel (Ctrl+B)" : "Contraer panel (Ctrl+B)"}
          className="p-1.5 rounded-md text-[#989da6] hover:text-[#f4f5f7] hover:bg-[#1a1d24] transition-colors duration-[120ms]"
        >
          {collapsed ? <PanelLeftOpen className="w-4 h-4" /> : <PanelLeftClose className="w-4 h-4" />}
        </button>
      </div>

      <nav className="flex-1 py-2.5 px-2 space-y-1">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = item.id === currentPage;
          const disabled = Boolean(item.requiresScan && !hasScan && !scanning);
          return (
            <button
              key={item.id}
              type="button"
              disabled={disabled}
              onClick={() => onNavigate(item.id)}
              title={collapsed ? `${item.label} (Ctrl+${item.shortcut})` : undefined}
              className={`relative w-full h-9 flex items-center justify-between gap-2 px-2.5 rounded-lg text-[12.5px] font-medium transition-colors duration-[120ms] overflow-hidden ${
                active
                  ? "bg-[#17191f] border border-[#2d313a] text-[#f4f5f7]"
                  : disabled
                  ? "text-[#626770]/50 border border-transparent cursor-not-allowed"
                  : "text-[#989da6] border border-transparent hover:text-[#f4f5f7] hover:bg-[#12141a]"
              }`}
            >
              {active && (
                <span className="absolute left-0 top-2 bottom-2 w-[2.5px] rounded-r lithos-brand-rail" />
              )}
              <span className="flex items-center gap-2.5 min-w-0">
                <Icon className={`w-4 h-4 shrink-0 ${active ? "text-[#f4f5f7]" : ""}`} />
                {!collapsed && <span className="truncate">{item.label}</span>}
              </span>
              {!collapsed && (
                <span className="text-[10px] text-[#626770] font-mono shrink-0">
                  ^{item.shortcut}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="p-2 border-t border-[#1f2228]">
        <button
          type="button"
          onClick={onToggleDrawer}
          title="Lote de operaciones (Ctrl+J)"
          className={`w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg border text-left transition-colors duration-[120ms] ${
            drawerOpen
              ? "bg-[#0066ff] border-[#3385ff] text-white"
              : "bg-black border-[#2a2d35] text-[#f4f5f7] hover:bg-[#16181d] hover:border-[#3f4450]"
          }`}
        >
          <div className="flex items-center gap-2 min-w-0">
            <ArrowRightLeft
              className={`w-4 h-4 shrink-0 ${
                drawerOpen ? "text-white" : stagedCount > 0 ? "text-[#47b3d9]" : "text-[#c8cdd5]"
              }`}
            />
            {!collapsed && (
              <div className="min-w-0">
                <div className="text-[12px] font-medium truncate">
                  Lote ({stagedCount})
                </div>
                <div
                  className={`text-[11px] tabular truncate ${
                    drawerOpen ? "text-white/85" : "text-[#989da6]"
                  }`}
                >
                  {formatBytes(stagedBytes)}
                </div>
              </div>
            )}
          </div>
        </button>
      </div>
    </aside>
  );
}
