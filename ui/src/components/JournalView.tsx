import { RefreshCw, RotateCcw } from "lucide-react";
import type { JournalEntry } from "../types/lithos";
import { formatBytes, formatCount, formatTimestampIso } from "../utils/format";

interface JournalViewProps {
  entries: JournalEntry[];
  loading: boolean;
  onRefresh: () => void;
  onUndo: (jobId: string) => void;
}

const MODE_NAMES: Record<string, string> = {
  move: "Mover a otro disco / carpeta",
  move_with_link: "Mover + Enlace",
  copy: "Copiar",
  trash: "Papelera",
  permanent_delete: "Eliminacion definitiva",
};

export function JournalView({
  entries,
  loading,
  onRefresh,
  onUndo,
}: JournalViewProps) {
  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="px-6 py-4 border-b border-[#1f2228] bg-[#0a0b0d] flex items-center justify-between gap-4 shrink-0">
        <div>
          <h1 className="text-[18px] font-semibold text-[#f4f5f7] tracking-[-0.01em]">
            Historial de operaciones y reversibilidad
          </h1>
          <p className="text-[12px] text-[#989da6] mt-0.5">
            Registro transaccional local de movimientos, enlaces creados y eliminaciones.
          </p>
        </div>

        <button
          type="button"
          onClick={onRefresh}
          disabled={loading}
          className="flex items-center gap-1.5 h-8 px-3 rounded-lg bg-black border border-[#2a2d35] hover:bg-[#16181d] hover:border-[#3f4450] text-[12px] font-medium text-[#f4f5f7] transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          <span>Actualizar</span>
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-6 space-y-3">
        {entries.length === 0 ? (
          <div className="text-[13px] text-[#626770]">
            Aun no se han ejecutado operaciones de transferencia o limpieza.
          </div>
        ) : (
          entries.map((entry) => {
            const canUndo =
              !entry.reverted &&
              entry.state === "completed" &&
              (entry.mode === "move" || entry.mode === "move_with_link");

            return (
              <div
                key={entry.job_id}
                className="p-4 rounded-xl bg-[#0f1014] border border-[#20232a] space-y-2.5"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5">
                    <span className="text-[13px] font-semibold text-[#f4f5f7]">
                      {MODE_NAMES[entry.mode] ?? entry.mode}
                    </span>
                    <span className="px-2 py-0.5 rounded bg-[#1f2228] text-[10px] font-medium text-[#c8cdd5] uppercase">
                      {entry.state}
                    </span>
                    {entry.verify_checksum && (
                      <span className="px-2 py-0.5 rounded bg-[#065f46] text-[10px] font-medium text-[#d1fae5]">
                        BLAKE3
                      </span>
                    )}
                    {entry.reverted && (
                      <span className="px-2 py-0.5 rounded bg-[#92400e] text-[10px] font-medium text-[#fef3c7]">
                        REVERTIDO
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-3 text-[12px] tabular">
                    <span className="text-[#989da6]">
                      {formatBytes(entry.total_bytes)} · {formatCount(entry.total_files)} arch.
                    </span>
                    <span className="text-[#626770]">{formatTimestampIso(entry.timestamp)}</span>
                    {canUndo && (
                      <button
                        type="button"
                        onClick={() => onUndo(entry.job_id)}
                        className="flex items-center gap-1 h-7 px-2.5 rounded-md bg-black hover:bg-[#1a1d24] border border-[#2a2d35] text-[11px] font-medium text-[#f4f5f7] transition-colors"
                      >
                        <RotateCcw className="w-3 h-3" />
                        <span>Revertir</span>
                      </button>
                    )}
                  </div>
                </div>

                <div className="space-y-1 text-[11px] text-[#989da6]">
                  {entry.items.map((it, idx) => (
                    <div key={idx} className="truncate selectable-text">
                      <span className="text-[#f4f5f7]">{it.source_path}</span>
                      {it.dest_path && <span> → {it.dest_path}</span>}
                    </div>
                  ))}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
