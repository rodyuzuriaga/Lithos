import { useState } from "react";
import { ArrowRightLeft, ChevronDown, ChevronRight, ExternalLink, RefreshCw, Trash2 } from "lucide-react";
import type { AppCategory, AppFootprint, StagedItem } from "../types/lithos";
import { formatBytes } from "../utils/format";

interface AppsViewProps {
  apps: AppFootprint[];
  loading: boolean;
  onScanApps: () => void;
  onStageItems: (items: StagedItem[], openForMove?: boolean) => void;
  onQuickTrash: (items: StagedItem[]) => void;
  onRevealPath: (path: string) => void;
}

const CATEGORY_LABELS: Record<AppCategory, string> = {
  installed_app: "Aplicacion instalada",
  game_library: "Juego",
  virtual_disk: "Disco virtual",
  dev_cache: "Cache tecnica",
  ai_model_cache: "Modelos IA",
  app_data_residual: "Datos AppData / Soporte",
};

export function AppsView({
  apps,
  loading,
  onScanApps,
  onStageItems,
  onQuickTrash,
  onRevealPath,
}: AppsViewProps) {
  const [filterCat, setFilterCat] = useState<AppCategory | "all">("all");
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const visibleApps =
    filterCat === "all" ? apps : apps.filter((a) => a.category === filterCat);

  const totalBytes = visibleApps.reduce((s, a) => s + a.total_allocated_bytes, 0);

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="px-6 py-4 border-b border-[#1f2228] bg-[#0a0b0d] flex flex-wrap items-center justify-between gap-4 shrink-0">
        <div>
          <h1 className="text-[18px] font-semibold text-[#f4f5f7] tracking-[-0.01em]">
            Aplicaciones, discos virtuales y caches
          </h1>
          <p className="text-[12px] text-[#989da6] mt-0.5 tabular">
            {visibleApps.length} elementos detectados · {formatBytes(totalBytes)} medidos en disco
          </p>
        </div>

        <button
          type="button"
          onClick={onScanApps}
          disabled={loading}
          className="flex items-center gap-1.5 h-8 px-3.5 rounded-lg bg-[#0066ff] hover:bg-[#0052cc] border border-[#3385ff] text-white text-[12px] font-medium disabled:opacity-45 transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          <span>{apps.length === 0 ? "Analizar aplicaciones" : "Volver a medir"}</span>
        </button>
      </div>

      <div className="px-6 py-2 border-b border-[#1f2228] bg-[#060708] flex items-center gap-1.5 flex-wrap shrink-0">
        <button
          type="button"
          onClick={() => setFilterCat("all")}
          className={`h-6 px-2.5 rounded-md text-[11px] font-medium border transition-colors ${
            filterCat === "all"
              ? "bg-[#f4f5f7] text-black border-[#f4f5f7]"
              : "bg-black text-[#989da6] border-[#24272f] hover:text-[#f4f5f7]"
          }`}
        >
          Todas
        </button>
        {(Object.keys(CATEGORY_LABELS) as AppCategory[]).map((cat) => (
          <button
            key={cat}
            type="button"
            onClick={() => setFilterCat(cat)}
            className={`h-6 px-2.5 rounded-md text-[11px] font-medium border transition-colors ${
              filterCat === cat
                ? "bg-[#f4f5f7] text-black border-[#f4f5f7]"
                : "bg-black text-[#989da6] border-[#24272f] hover:text-[#f4f5f7]"
            }`}
          >
            {CATEGORY_LABELS[cat]}
          </button>
        ))}
      </div>

      <div className="flex-1 overflow-y-auto p-6 space-y-2">
        {loading && apps.length === 0 ? (
          <div className="text-[13px] text-[#989da6]">
            Midiendo directorios de aplicaciones, librerias de juegos, discos virtuales y caches...
          </div>
        ) : visibleApps.length === 0 ? (
          <div className="text-[13px] text-[#989da6]">
            Pulsa "Analizar aplicaciones" para calcular el peso real de los programas y caches del sistema.
          </div>
        ) : (
          visibleApps.map((app) => {
            const expanded = expandedId === app.id;
            return (
              <div
                key={app.id}
                className="rounded-xl bg-[#0f1014] border border-[#20232a] overflow-hidden"
              >
                <div
                  onClick={() => setExpandedId(expanded ? null : app.id)}
                  className="px-4 py-3 flex items-center justify-between gap-4 hover:bg-[#14161c] cursor-pointer"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    {expanded ? (
                      <ChevronDown className="w-4 h-4 text-[#989da6] shrink-0" />
                    ) : (
                      <ChevronRight className="w-4 h-4 text-[#989da6] shrink-0" />
                    )}
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-[13px] font-semibold text-[#f4f5f7] truncate">
                          {app.name}
                        </span>
                        <span className="px-1.5 py-0.2 rounded bg-[#1f2228] text-[10px] text-[#c8cdd5] shrink-0">
                          {CATEGORY_LABELS[app.category]}
                        </span>
                      </div>
                      <div className="text-[11px] text-[#626770] truncate">
                        {[app.publisher, app.version, app.install_path].filter(Boolean).join(" · ")}
                      </div>
                    </div>
                  </div>

                  <div className="text-[14px] font-semibold text-[#f4f5f7] tabular shrink-0">
                    {formatBytes(app.total_allocated_bytes)}
                  </div>
                </div>

                {expanded && (
                  <div className="border-t border-[#1f2228] bg-black divide-y divide-[#16181d]">
                    {app.data_paths.map((dp) => (
                      <div
                        key={dp.path}
                        className="px-4 py-2.5 pl-10 flex items-center justify-between gap-4 text-[12px]"
                      >
                        <div className="min-w-0">
                          <div className="text-[#f4f5f7] font-medium">{dp.label}</div>
                          <div className="text-[11px] text-[#626770] truncate selectable-text">
                            {dp.path}
                          </div>
                        </div>
                        <div className="flex items-center gap-3 shrink-0">
                          <span className="tabular text-[#989da6]">
                            {formatBytes(dp.allocated_bytes)}
                          </span>
                          <button
                            type="button"
                            title="Configurar en lote"
                            onClick={() =>
                              onStageItems(
                                [
                                  {
                                    path: dp.path,
                                    name: `${app.name} - ${dp.label}`,
                                    allocated_size: dp.allocated_bytes,
                                    is_dir: true,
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
                            title="Abrir en explorador del sistema"
                            onClick={() => onRevealPath(dp.path)}
                            className="p-1 rounded hover:bg-[#1f2228] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
                          >
                            <ExternalLink className="w-3.5 h-3.5" />
                          </button>
                          {dp.removable_cache && (
                            <button
                              type="button"
                              title="Enviar cache a papelera"
                              onClick={() =>
                                onQuickTrash([
                                  {
                                    path: dp.path,
                                    name: `${app.name} - ${dp.label}`,
                                    allocated_size: dp.allocated_bytes,
                                    is_dir: true,
                                  },
                                ])
                              }
                              className="p-1 rounded hover:bg-[#dc2626] text-[#989da6] hover:text-white transition-colors"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
