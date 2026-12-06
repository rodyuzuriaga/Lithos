import { FolderOpen, HardDrive, Play, RefreshCw, Square } from "lucide-react";
import type { QuickTarget, ScanProgress, VolumeInfo } from "../types/lithos";
import { formatBytes, formatCount } from "../utils/format";

interface VolumesViewProps {
  volumes: VolumeInfo[];
  targets: QuickTarget[];
  loading: boolean;
  scanning: boolean;
  scanProgress: ScanProgress | null;
  onRefresh: () => void;
  onScanPath: (path: string) => void;
  onCancelScan: () => void;
  onPickFolder: () => void;
}

const KIND_LABELS: Record<string, string> = {
  ssd: "SSD",
  hdd: "HDD",
  removable: "Extraible",
  network: "Red",
  unknown: "Volumen",
};

export function VolumesView({
  volumes,
  targets,
  loading,
  scanning,
  scanProgress,
  onRefresh,
  onScanPath,
  onCancelScan,
  onPickFolder,
}: VolumesViewProps) {
  return (
    <div className="h-full overflow-y-auto p-6 space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-[18px] font-semibold text-[#f4f5f7] tracking-[-0.01em]">
            Volumenes y destinos de analisis
          </h1>
          <p className="text-[12px] text-[#989da6] mt-0.5">
            Inspeccion directa de unidades montadas, carpetas de usuario y directorios de aplicaciones.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onRefresh}
            disabled={loading}
            className="flex items-center gap-1.5 h-8 px-3 rounded-lg bg-black border border-[#2a2d35] hover:bg-[#16181d] hover:border-[#3f4450] text-[12px] font-medium text-[#f4f5f7] transition-colors whitespace-nowrap"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Actualizar discos</span>
          </button>
          <button
            type="button"
            onClick={onPickFolder}
            disabled={scanning}
            className="flex items-center gap-1.5 h-8 px-3.5 rounded-lg bg-[#0066ff] hover:bg-[#0052cc] border border-[#3385ff] text-white text-[12px] font-medium disabled:opacity-45 transition-colors whitespace-nowrap"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            <span>Examinar carpeta</span>
          </button>
        </div>
      </div>

      {scanning && scanProgress && (
        <section className="p-4 rounded-xl bg-[#0f1014] border border-[#262932] space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="text-[13px] font-medium text-[#f4f5f7] tabular">
              Escaneo en curso: {formatBytes(scanProgress.allocated_bytes)} asignados
            </div>
            <div className="flex items-center gap-3">
              <span className="text-[12px] text-[#989da6] tabular">
                {formatCount(scanProgress.scanned_files)} archivos ·{" "}
                {formatCount(scanProgress.scanned_dirs)} carpetas
              </span>
              <button
                type="button"
                onClick={onCancelScan}
                className="flex items-center gap-1.5 h-6 px-2.5 rounded-md bg-[#dc2626] hover:bg-[#b91c1c] border border-[#ef4444] text-[11px] font-medium text-white transition-colors"
              >
                <Square className="w-2.5 h-2.5" />
                <span>Detener</span>
              </button>
            </div>
          </div>
          <div className="text-[11px] text-[#626770] truncate">{scanProgress.current_path}</div>
          {scanProgress.top_entries.length > 0 && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2 pt-1">
              {scanProgress.top_entries.slice(0, 6).map((item) => (
                <div
                  key={item.name}
                  className="flex items-center justify-between px-3 py-1.5 rounded-md bg-black border border-[#1f2228] text-[12px]"
                >
                  <span className="truncate text-[#f4f5f7] mr-2">{item.name}</span>
                  <span className="tabular text-[#989da6] shrink-0">
                    {formatBytes(item.allocated_bytes)}
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      <section className="space-y-3">
        <h2 className="text-[11.5px] font-semibold text-[#989da6] uppercase tracking-[0.06em]">
          Unidades de almacenamiento
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(265px,1fr))] gap-3">
          {volumes.map((vol) => {
            const pct =
              vol.total_bytes > 0 ? Math.min(100, (vol.used_bytes / vol.total_bytes) * 100) : 0;
            const barColor =
              pct >= 90 ? "bg-[#dc2626]" : pct >= 70 ? "bg-[#d97706]" : "lithos-brand-bar";
            const pctTextColor =
              pct >= 90 ? "text-[#f87171]" : pct >= 70 ? "text-[#fbbf24]" : "text-[#f4f5f7]";

            return (
              <div
                key={vol.mount_point}
                className="p-4 rounded-xl bg-[#0f1014] border border-[#20232a] hover:border-[#323640] transition-colors flex flex-col justify-between gap-4"
              >
                <div className="space-y-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-center gap-2.5 min-w-0">
                      <div className="w-8 h-8 rounded-lg bg-black border border-[#24272f] flex items-center justify-center shrink-0">
                        <HardDrive className="w-4 h-4 text-[#c8cdd5]" />
                      </div>
                      <div className="min-w-0">
                        <div className="text-[14px] font-semibold text-[#f4f5f7] truncate">
                          {vol.mount_point}{" "}
                          {vol.name !== vol.mount_point && (
                            <span className="font-normal text-[#989da6]">({vol.name})</span>
                          )}
                        </div>
                        <div className="text-[11px] text-[#626770] uppercase tracking-[0.03em]">
                          {KIND_LABELS[vol.kind] ?? vol.kind} · {vol.fs_type || "FS"}
                        </div>
                      </div>
                    </div>
                    <span className={`text-[12px] font-semibold tabular shrink-0 ${pctTextColor}`}>
                      {pct.toFixed(1)}%
                    </span>
                  </div>

                  <div className="w-full h-1.5 rounded-full bg-[#1a1d24] overflow-hidden">
                    <div
                      className={`h-full rounded-full transition-all duration-[280ms] ${barColor}`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>

                  <div className="flex items-center justify-between gap-2 text-[12px] tabular">
                    <span className="text-[#989da6] whitespace-nowrap">
                      Usado: <strong className="text-[#f4f5f7]">{formatBytes(vol.used_bytes)}</strong>
                    </span>
                    <span className="text-[#989da6] whitespace-nowrap">
                      Libre: <strong className="text-[#d4d8df]">{formatBytes(vol.available_bytes)}</strong>
                    </span>
                  </div>
                </div>

                <div className="flex items-center justify-between gap-2 pt-2.5 border-t border-[#1f2228]">
                  <span className="text-[11px] text-[#626770] tabular whitespace-nowrap">
                    Total {formatBytes(vol.total_bytes)}
                  </span>
                  <button
                    type="button"
                    disabled={scanning}
                    onClick={() => onScanPath(vol.mount_point)}
                    className="flex items-center gap-1.5 h-7 px-3 rounded-md bg-black hover:bg-[#1a1d24] border border-[#2a2d35] hover:border-[#3f4450] text-[12px] font-medium text-[#f4f5f7] disabled:opacity-45 transition-colors whitespace-nowrap shrink-0"
                  >
                    <Play className="w-3 h-3" />
                    <span>Escanear</span>
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="text-[11.5px] font-semibold text-[#989da6] uppercase tracking-[0.06em]">
          Ubicaciones frecuentes
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(265px,1fr))] gap-2.5">
          {targets.map((t) => (
            <button
              key={t.id}
              type="button"
              disabled={scanning}
              onClick={() => onScanPath(t.path)}
              className="group flex items-center justify-between gap-3 p-3 rounded-lg bg-[#0f1014] border border-[#20232a] hover:border-[#323640] hover:bg-[#15171d] text-left disabled:opacity-45 transition-colors"
            >
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-[#f4f5f7] truncate">{t.label}</div>
                <div className="text-[11px] text-[#626770] truncate">{t.path}</div>
              </div>
              <span className="text-[11px] font-medium text-[#989da6] group-hover:text-[#47b3d9] transition-colors shrink-0">
                Escanear
              </span>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
