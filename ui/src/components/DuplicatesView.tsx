import { useState } from "react";
import { ArrowRightLeft, CopyCheck, ExternalLink, Play, Square, Trash2 } from "lucide-react";
import type { DuplicateGroup, DuplicateProgress, StagedItem } from "../types/lithos";
import { formatBytes, formatDate } from "../utils/format";

interface DuplicatesViewProps {
  hasScan: boolean;
  running: boolean;
  progress: DuplicateProgress | null;
  groups: DuplicateGroup[];
  onStart: (minBytes: number) => void;
  onCancel: () => void;
  onStageItems: (items: StagedItem[], openForMove?: boolean) => void;
  onQuickTrash: (items: StagedItem[]) => void;
  onRevealPath: (path: string) => void;
}

const SIZE_THRESHOLDS = [
  { label: "10 MB+", value: 10 * 1024 * 1024 },
  { label: "50 MB+", value: 50 * 1024 * 1024 },
  { label: "100 MB+", value: 100 * 1024 * 1024 },
  { label: "500 MB+", value: 500 * 1024 * 1024 },
];

export function DuplicatesView({
  hasScan,
  running,
  progress,
  groups,
  onStart,
  onCancel,
  onStageItems,
  onQuickTrash,
  onRevealPath,
}: DuplicatesViewProps) {
  const [minBytes, setMinBytes] = useState(10 * 1024 * 1024);

  if (!hasScan) {
    return (
      <div className="h-full flex items-center justify-center text-[13px] text-[#989da6]">
        Ejecuta primero un escaneo para buscar archivos duplicados con verificacion BLAKE3.
      </div>
    );
  }

  const totalReclaimable = groups.reduce((s, g) => s + g.reclaimable_bytes, 0);

  const selectAllCopiesExcept = (keep: "oldest" | "newest"): StagedItem[] => {
    const out: StagedItem[] = [];
    for (const g of groups) {
      if (g.files.length < 2) continue;
      const sorted = [...g.files].sort((a, b) => a.modified_at - b.modified_at);
      const toTake = keep === "oldest" ? sorted.slice(1) : sorted.slice(0, -1);
      for (const f of toTake) {
        out.push({
          path: f.full_path,
          name: f.name,
          allocated_size: f.allocated_size,
          is_dir: false,
        });
      }
    }
    return out;
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="px-6 py-4 border-b border-[#1f2228] bg-[#0a0b0d] flex flex-wrap items-center justify-between gap-4 shrink-0">
        <div>
          <h1 className="text-[18px] font-semibold text-[#f4f5f7] tracking-[-0.01em]">
            Duplicados exactos (BLAKE3)
          </h1>
          <p className="text-[12px] text-[#989da6] mt-0.5 tabular">
            {groups.length} grupos · {formatBytes(totalReclaimable)} recuperables conservando una copia
          </p>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={minBytes}
            onChange={(e) => setMinBytes(Number(e.target.value))}
            disabled={running}
            className="h-8 px-2.5 rounded-lg bg-black border border-[#2a2d35] text-[12px] text-[#f4f5f7]"
          >
            {SIZE_THRESHOLDS.map((t) => (
              <option key={t.value} value={t.value}>
                Tamano minimo: {t.label}
              </option>
            ))}
          </select>

          {running ? (
            <button
              type="button"
              onClick={onCancel}
              className="flex items-center gap-1.5 h-8 px-3 rounded-lg bg-[#dc2626] hover:bg-[#b91c1c] border border-[#ef4444] text-white text-[12px] font-medium"
            >
              <Square className="w-3.5 h-3.5" />
              <span>Cancelar</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={() => onStart(minBytes)}
              className="flex items-center gap-1.5 h-8 px-3.5 rounded-lg bg-[#0066ff] hover:bg-[#0052cc] border border-[#3385ff] text-white text-[12px] font-medium"
            >
              <Play className="w-3.5 h-3.5" />
              <span>Buscar duplicados</span>
            </button>
          )}
        </div>
      </div>

      {running && progress && (
        <div className="px-6 py-2.5 border-b border-[#1f2228] bg-[#060708] text-[12px] text-[#989da6] tabular shrink-0">
          Etapa: <strong className="text-[#f4f5f7]">{progress.stage}</strong> · {progress.processed}/
          {progress.candidates} candidatos procesados
        </div>
      )}

      {groups.length > 0 && (
        <div className="px-6 py-2 border-b border-[#1f2228] bg-[#060708] flex items-center gap-2 shrink-0">
          <span className="text-[11px] text-[#989da6]">Seleccion masiva segura:</span>
          <button
            type="button"
            onClick={() => onStageItems(selectAllCopiesExcept("oldest"))}
            className="h-6 px-2.5 rounded bg-black hover:bg-[#16181d] border border-[#2a2d35] text-[11px] text-[#f4f5f7]"
          >
            Anadir copias al lote (conservar mas antiguo)
          </button>
          <button
            type="button"
            onClick={() => onStageItems(selectAllCopiesExcept("newest"))}
            className="h-6 px-2.5 rounded bg-black hover:bg-[#16181d] border border-[#2a2d35] text-[11px] text-[#f4f5f7]"
          >
            Anadir copias al lote (conservar mas reciente)
          </button>
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-6 space-y-3">
        {groups.length === 0 && !running ? (
          <div className="flex flex-col items-center justify-center py-12 text-[13px] text-[#626770] gap-2">
            <CopyCheck className="w-7 h-7 opacity-40" />
            <span>Sin grupos de duplicados para el umbral seleccionado.</span>
          </div>
        ) : (
          groups.map((group) => (
            <div
              key={group.hash}
              className="rounded-xl bg-[#0f1014] border border-[#20232a] overflow-hidden"
            >
              <div className="px-4 py-2.5 border-b border-[#1f2228] flex items-center justify-between text-[12px]">
                <div className="flex items-center gap-2 min-w-0">
                  <span className="font-semibold text-[#f4f5f7] tabular">
                    {formatBytes(group.file_size)}
                  </span>
                  <span className="text-[#989da6] tabular">· {group.files.length} copias</span>
                  <span className="text-[11px] text-[#626770] font-mono truncate max-w-[180px]">
                    {group.hash.slice(0, 16)}
                  </span>
                </div>
                <span className="text-[#10b981] font-medium tabular">
                  Recuperable: {formatBytes(group.reclaimable_bytes)}
                </span>
              </div>

              <div className="divide-y divide-[#181a20]">
                {group.files.map((f, idx) => (
                  <div
                    key={f.id}
                    className="px-4 py-2 flex items-center justify-between gap-4 text-[12px] hover:bg-[#14161c]"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="text-[#f4f5f7] font-medium truncate">{f.name}</span>
                        {idx === 0 && (
                          <span className="px-1.5 py-0.2 rounded text-[9px] font-semibold bg-[#065f46] text-[#d1fae5]">
                            ORIGINAL MAS ANTIGUO
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-[#626770] truncate selectable-text">
                        {f.full_path}
                      </div>
                    </div>

                    <div className="text-[11px] text-[#989da6] tabular shrink-0">
                      {formatDate(f.modified_at)}
                    </div>

                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        type="button"
                        title="Configurar en lote"
                        onClick={() =>
                          onStageItems(
                            [
                              {
                                path: f.full_path,
                                name: f.name,
                                allocated_size: f.allocated_size,
                                is_dir: false,
                              },
                            ],
                            true
                          )
                        }
                        className="p-1 rounded hover:bg-[#0066ff] text-[#989da6] hover:text-white transition-colors"
                      >
                        <ArrowRightLeft className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        title="Mostrar en explorador"
                        onClick={() => onRevealPath(f.full_path)}
                        className="p-1 rounded hover:bg-[#1f2228] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
                      >
                        <ExternalLink className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        title="Enviar a Papelera"
                        onClick={() =>
                          onQuickTrash([
                            {
                              path: f.full_path,
                              name: f.name,
                              allocated_size: f.allocated_size,
                              is_dir: false,
                            },
                          ])
                        }
                        className="p-1 rounded hover:bg-[#dc2626] text-[#989da6] hover:text-white transition-colors"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
