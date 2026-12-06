import { Square } from "lucide-react";
import type { ScanProgress, ScanSummary } from "../types/lithos";
import { formatBytes, formatCount, formatDurationMs } from "../utils/format";

interface StatusBarProps {
  statusMessage: string | null;
  hoveredPath: string | null;
  scanning: boolean;
  scanProgress: ScanProgress | null;
  onCancelScan: () => void;
  summary: ScanSummary | null;
  stagedCount: number;
  stagedBytes: number;
}

export function StatusBar({
  statusMessage,
  hoveredPath,
  scanning,
  scanProgress,
  onCancelScan,
  summary,
  stagedCount,
  stagedBytes,
}: StatusBarProps) {
  return (
    <footer className="relative h-[26px] px-3 flex items-center justify-between gap-4 bg-black border-t border-[#1f2228] text-[11px] text-[#989da6] shrink-0 select-none overflow-hidden">
      {scanning && (
        <div className="absolute top-0 left-0 right-0 h-[1.5px] bg-[#16181d] overflow-hidden pointer-events-none">
          <div className="h-full w-1/3 lithos-brand-bar lithos-sweep" />
        </div>
      )}

      <div className="flex items-center gap-3 min-w-0 flex-1">
        {scanning && scanProgress ? (
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="text-[#f4f5f7] font-medium tabular shrink-0">
              Escaneando: {formatBytes(scanProgress.allocated_bytes)} ·{" "}
              {formatCount(scanProgress.scanned_files)} arch. ·{" "}
              {formatCount(scanProgress.scanned_dirs)} carpetas
            </span>
            <button
              type="button"
              onClick={onCancelScan}
              className="px-2 py-0.2 rounded bg-[#dc2626] hover:bg-[#b91c1c] border border-[#ef4444] text-[10px] font-medium text-white flex items-center gap-1 shrink-0 transition-colors"
            >
              <Square className="w-2.5 h-2.5" />
              <span>Detener</span>
            </button>
          </div>
        ) : statusMessage ? (
          <div className="flex items-center gap-1.5 text-[#f4f5f7] truncate">
            <span className="w-1.5 h-1.5 rounded-full bg-[#10b981] shrink-0" />
            <span className="truncate">{statusMessage}</span>
          </div>
        ) : hoveredPath ? (
          <span className="truncate text-[#f4f5f7]/90">{hoveredPath}</span>
        ) : summary ? (
          <span className="truncate tabular">
            {formatCount(summary.file_count)} archivos · {formatCount(summary.dir_count)} carpetas ·{" "}
            {formatBytes(summary.total_allocated)} reales ({formatDurationMs(summary.scan_duration_ms)})
          </span>
        ) : (
          <span>Listo para escanear</span>
        )}
      </div>

      <div className="flex items-center gap-3 shrink-0 tabular">
        {stagedCount > 0 && (
          <span className="text-[#47b3d9]">
            Lote: {stagedCount} ({formatBytes(stagedBytes)})
          </span>
        )}
        <span className="hidden lg:inline text-[#626770]">
          Mouse 4/5: Atras/Adelante · Space: Marcar · Ctrl+X: Lote · Ctrl+K: Buscar · ?
        </span>
      </div>
    </footer>
  );
}
