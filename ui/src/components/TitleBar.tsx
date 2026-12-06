import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ArrowRightLeft,
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Keyboard,
  Maximize2,
  Minimize2,
  Minus,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import type { ScanOptions, ScanSummary } from "../types/lithos";
import { formatBytes } from "../utils/format";
import { ScanOptionsPopover } from "./ScanOptionsPopover";

interface TitleBarProps {
  scanning: boolean;
  scanPathLabel: string | null;
  summary: ScanSummary | null;
  scanOptions: ScanOptions;
  onChangeScanOptions: (opts: ScanOptions) => void;
  canGoBack: boolean;
  canGoForward: boolean;
  canGoUp: boolean;
  onGoBack: () => void;
  onGoForward: () => void;
  onGoUp: () => void;
  onRescan: () => void;
  onOpenSearch: () => void;
  onOpenShortcuts: () => void;
  stagedCount: number;
  drawerOpen: boolean;
  onToggleDrawer: () => void;
}

export function TitleBar({
  scanning,
  scanPathLabel,
  summary,
  scanOptions,
  onChangeScanOptions,
  canGoBack,
  canGoForward,
  canGoUp,
  onGoBack,
  onGoForward,
  onGoUp,
  onRescan,
  onOpenSearch,
  onOpenShortcuts,
  stagedCount,
  drawerOpen,
  onToggleDrawer,
}: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let active = true;
    const win = getCurrentWindow();
    void win.isMaximized().then((m) => {
      if (active) setMaximized(m);
    });
    const unlistenPromise = win.onResized(async () => {
      const m = await win.isMaximized();
      if (active) setMaximized(m);
    });
    return () => {
      active = false;
      void unlistenPromise.then((fn) => fn());
    };
  }, []);

  const handleDragMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button, input, select")) return;
    if (e.detail === 2) {
      void getCurrentWindow().toggleMaximize();
    } else {
      void getCurrentWindow().startDragging();
    }
  };

  return (
    <header
      onMouseDown={handleDragMouseDown}
      className="h-10 px-3 flex items-center justify-between gap-3 bg-black border-b border-[#1f2228] shrink-0 select-none"
    >
      <div className="flex items-center gap-2.5 min-w-0 flex-1">
        <div className="flex items-center gap-2 pl-0.5 pr-1 shrink-0">
          <img
            src="/lithos.svg"
            alt="Lithos"
            className="w-[18px] h-[18px] rounded-[4px] shrink-0"
          />
          <span className="text-[12.5px] font-bold tracking-[0.12em] text-[#f4f5f7]">
            LITHOS
          </span>
        </div>

        <div className="flex items-center gap-0.5 px-1 py-0.5 rounded-md bg-[#0d0e11] border border-[#24272f] shrink-0">
          <button
            type="button"
            disabled={!canGoBack}
            onClick={onGoBack}
            title="Atras (Boton lateral 4 o Alt+Izquierda)"
            className="p-1 rounded text-[#c8cdd5] hover:text-white hover:bg-[#1b1e25] disabled:opacity-25 disabled:pointer-events-none transition-colors duration-[120ms]"
          >
            <ChevronLeft className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            disabled={!canGoForward}
            onClick={onGoForward}
            title="Adelante (Boton lateral 5 o Alt+Derecha)"
            className="p-1 rounded text-[#c8cdd5] hover:text-white hover:bg-[#1b1e25] disabled:opacity-25 disabled:pointer-events-none transition-colors duration-[120ms]"
          >
            <ChevronRight className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            disabled={!canGoUp}
            onClick={onGoUp}
            title="Subir a carpeta padre (Alt+Arriba o Backspace)"
            className="p-1 rounded text-[#c8cdd5] hover:text-white hover:bg-[#1b1e25] disabled:opacity-25 disabled:pointer-events-none transition-colors duration-[120ms]"
          >
            <ArrowUp className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <div className="hidden md:flex items-center justify-center flex-1 max-w-[440px]">
        {summary && !scanning ? (
          <button
            type="button"
            onClick={onOpenSearch}
            title="Paleta de busqueda global (Ctrl+K)"
            className="w-full h-7 px-3 rounded-lg bg-[#0d0e11] border border-[#24272f] hover:border-[#3a3f4a] hover:bg-[#14161b] flex items-center justify-between gap-3 text-[11.5px] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
          >
            <span className="flex items-center gap-2 min-w-0">
              <Search className="w-3.5 h-3.5 text-[#626770] shrink-0" />
              <span className="truncate">{summary.root_path}</span>
              <span className="text-[#626770] tabular shrink-0">
                ({formatBytes(summary.total_allocated)})
              </span>
            </span>
            <kbd className="text-[10px] text-[#989da6] bg-black px-1.5 py-0.2 rounded border border-[#24272f] shrink-0">
              Ctrl+K
            </kbd>
          </button>
        ) : scanning && scanPathLabel ? (
          <div className="px-3 h-6 rounded-md bg-[#0d0e11] border border-[#24272f] flex items-center text-[11px] text-[#989da6] truncate max-w-full">
            <span className="truncate">Analizando: {scanPathLabel}</span>
          </div>
        ) : null}
      </div>

      <div className="flex items-center gap-1.5 flex-1 justify-end shrink-0">
        {summary && !scanning && (
          <button
            type="button"
            onClick={onRescan}
            title="Volver a escanear ruta actual (Ctrl+R)"
            className="p-1.5 rounded-md bg-black border border-[#2a2d35] text-[#c8cdd5] hover:text-white hover:bg-[#16181d] hover:border-[#3f4450] transition-colors"
          >
            <RefreshCw className="w-3.5 h-3.5" />
          </button>
        )}

        <ScanOptionsPopover
          options={scanOptions}
          disabled={scanning}
          onChangeOptions={onChangeScanOptions}
        />

        <button
          type="button"
          onClick={onOpenShortcuts}
          title="Atajos de teclado y raton (?)"
          className="p-1.5 rounded-md bg-black border border-[#2a2d35] text-[#c8cdd5] hover:text-white hover:bg-[#16181d] hover:border-[#3f4450] transition-colors"
        >
          <Keyboard className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={onToggleDrawer}
          title="Lote de operaciones (Ctrl+J)"
          className={`flex items-center gap-1.5 h-6 px-2.5 rounded-md border text-[11px] font-medium transition-colors ${
            drawerOpen
              ? "bg-[#0066ff] border-[#3385ff] text-white"
              : "bg-black border-[#2a2d35] text-[#f4f5f7] hover:bg-[#16181d] hover:border-[#3f4450]"
          }`}
        >
          <ArrowRightLeft className="w-3 h-3" />
          <span className="tabular">{stagedCount}</span>
        </button>

        <div className="w-px h-4 bg-[#1f2228] mx-0.5" />

        <div className="flex items-center gap-0.5">
          <button
            type="button"
            onClick={() => void getCurrentWindow().minimize()}
            title="Minimizar"
            className="w-7 h-7 flex items-center justify-center rounded text-[#989da6] hover:text-white hover:bg-[#1a1d24] transition-colors"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().toggleMaximize()}
            title={maximized ? "Restaurar" : "Maximizar"}
            className="w-7 h-7 flex items-center justify-center rounded text-[#989da6] hover:text-white hover:bg-[#1a1d24] transition-colors"
          >
            {maximized ? (
              <Minimize2 className="w-3 h-3" />
            ) : (
              <Maximize2 className="w-3 h-3" />
            )}
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().close()}
            title="Cerrar"
            className="w-7 h-7 flex items-center justify-center rounded text-[#989da6] hover:text-white hover:bg-[#dc2626] transition-colors"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
}
