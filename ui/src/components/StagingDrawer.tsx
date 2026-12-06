import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FolderOpen,
  Pause,
  Play,
  ShieldCheck,
  Square,
  Trash2,
  X,
} from "lucide-react";
import type {
  CollisionPolicy,
  PreflightReport,
  StagedItem,
  TransferMode,
  TransferProgress,
  VolumeInfo,
} from "../types/lithos";
import { formatBytes, formatCount, formatEta } from "../utils/format";

interface StagingDrawerProps {
  open: boolean;
  onClose: () => void;
  items: StagedItem[];
  volumes: VolumeInfo[];
  onRemoveItem: (path: string) => void;
  onClear: () => void;
  destinationDir: string;
  onChangeDestination: (path: string) => void;
  onPickDestination: () => void;
  mode: TransferMode;
  onChangeMode: (mode: TransferMode) => void;
  collision: CollisionPolicy;
  onChangeCollision: (policy: CollisionPolicy) => void;
  verifyChecksum: boolean;
  onChangeVerifyChecksum: (val: boolean) => void;
  preflight: PreflightReport | null;
  preflightLoading: boolean;
  onRunPreflight: () => void;
  running: boolean;
  paused: boolean;
  progress: TransferProgress | null;
  onExecute: () => void;
  onTogglePause: () => void;
  onCancelTransfer: () => void;
}

export function StagingDrawer({
  open,
  onClose,
  items,
  volumes,
  onRemoveItem,
  onClear,
  destinationDir,
  onChangeDestination,
  onPickDestination,
  mode,
  onChangeMode,
  collision,
  onChangeCollision,
  verifyChecksum,
  onChangeVerifyChecksum,
  preflight,
  preflightLoading,
  onRunPreflight,
  running,
  paused,
  progress,
  onExecute,
  onTogglePause,
  onCancelTransfer,
}: StagingDrawerProps) {
  const [confirmPermanent, setConfirmPermanent] = useState(false);

  if (!open) return null;

  const totalStagedBytes = items.reduce((s, i) => s + i.allocated_size, 0);
  const needsDest = mode === "move" || mode === "move_with_link" || mode === "copy";
  const pct =
    progress && progress.total_bytes > 0
      ? Math.min(100, (progress.completed_bytes / progress.total_bytes) * 100)
      : 0;

  return (
    <aside className="w-[400px] max-w-[92vw] h-full rounded-xl glass-panel flex flex-col shrink-0 overflow-hidden">
      <div className="h-11 px-4 border-b border-[#1f2228] flex items-center justify-between shrink-0">
        <div>
          <h2 className="text-[13px] font-semibold text-[#f4f5f7]">
            Lote de operaciones ({items.length})
          </h2>
          <div className="text-[11px] text-[#989da6] tabular">
            Total seleccionado: {formatBytes(totalStagedBytes)}
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          {items.length > 0 && !running && (
            <button
              type="button"
              onClick={onClear}
              className="px-2 py-1 rounded text-[11px] text-[#989da6] hover:text-[#f4f5f7] hover:bg-[#1a1d24]"
            >
              Vaciar
            </button>
          )}
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded text-[#989da6] hover:text-[#f4f5f7] hover:bg-[#1a1d24]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-3 space-y-3">
        {items.length === 0 ? (
          <div className="p-6 rounded-lg border border-dashed border-[#262932] text-center text-[12px] text-[#626770]">
            Selecciona carpetas o archivos en el Explorador, Auditoria o Duplicados para
            moverlos a otro disco o eliminarlos de forma segura.
          </div>
        ) : (
          <div className="space-y-1.5">
            {items.map((item) => (
              <div
                key={item.path}
                className="px-2.5 py-2 rounded-lg bg-[#0f1014] border border-[#20232a] flex items-center justify-between gap-2 text-[12px]"
              >
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-[#f4f5f7] truncate">{item.name}</div>
                  <div className="text-[10px] text-[#626770] truncate selectable-text">
                    {item.path}
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <span className="tabular text-[#989da6] text-[11px]">
                    {formatBytes(item.allocated_size)}
                  </span>
                  {!running && (
                    <button
                      type="button"
                      onClick={() => onRemoveItem(item.path)}
                      className="p-1 rounded text-[#626770] hover:text-[#f87171]"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}

        <div className="p-3 rounded-xl bg-[#0f1014] border border-[#20232a] space-y-3">
          <div>
            <label className="block text-[11px] font-medium text-[#989da6] mb-1">
              Operacion
            </label>
            <select
              value={mode}
              disabled={running}
              onChange={(e) => {
                setConfirmPermanent(false);
                onChangeMode(e.target.value as TransferMode);
              }}
              className="w-full h-8 px-2.5 rounded-md bg-black border border-[#2a2d35] text-[12px] text-[#f4f5f7]"
            >
              <option value="move">Mover a otro disco / carpeta</option>
              <option value="move_with_link">Mover + Enlace simbolico / Junction</option>
              <option value="copy">Copiar (conservar original)</option>
              <option value="trash">Enviar a la Papelera</option>
              <option value="permanent_delete">Eliminar permanentemente</option>
            </select>
          </div>

          {needsDest && (
            <>
              <div>
                <label className="block text-[11px] font-medium text-[#989da6] mb-1">
                  Carpeta o disco de destino
                </label>
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={destinationDir}
                    disabled={running}
                    onChange={(e) => onChangeDestination(e.target.value)}
                    placeholder="Selecciona ruta en tu SSD destino"
                    className="flex-1 h-8 px-2.5 rounded-md bg-black border border-[#2a2d35] focus:border-[#0066ff] text-[12px] text-[#f4f5f7] placeholder:text-[#626770] outline-none"
                  />
                  <button
                    type="button"
                    disabled={running}
                    onClick={onPickDestination}
                    className="h-8 px-2.5 rounded-md bg-black hover:bg-[#16181d] border border-[#2a2d35] hover:border-[#3f4450] text-[#f4f5f7] transition-colors"
                  >
                    <FolderOpen className="w-4 h-4" />
                  </button>
                </div>

                {volumes.length > 0 && (
                  <div className="flex flex-wrap gap-1 mt-1.5">
                    {volumes.map((v) => (
                      <button
                        key={v.mount_point}
                        type="button"
                        disabled={running}
                        onClick={() => onChangeDestination(v.mount_point)}
                        className="px-2 py-0.5 rounded bg-black hover:bg-[#1a1d24] border border-[#262932] hover:border-[#3f4450] text-[10px] text-[#c8cdd5] hover:text-white tabular transition-colors"
                      >
                        {v.mount_point} ({formatBytes(v.available_bytes)} libres)
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="block text-[11px] font-medium text-[#989da6] mb-1">
                    Si ya existe
                  </label>
                  <select
                    value={collision}
                    disabled={running}
                    onChange={(e) => onChangeCollision(e.target.value as CollisionPolicy)}
                    className="w-full h-8 px-2 rounded-md bg-black border border-[#2a2d35] text-[12px] text-[#f4f5f7]"
                  >
                    <option value="rename">Renombrar</option>
                    <option value="skip">Omitir</option>
                    <option value="overwrite">Reemplazar</option>
                  </select>
                </div>

                <div className="flex items-end pb-1">
                  <label className="flex items-center gap-2 text-[11px] text-[#f4f5f7] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={verifyChecksum}
                      disabled={running}
                      onChange={(e) => onChangeVerifyChecksum(e.target.checked)}
                      className="accent-[#0066ff]"
                    />
                    <span>Verificar BLAKE3</span>
                  </label>
                </div>
              </div>
            </>
          )}

          {mode === "permanent_delete" && (
            <label className="flex items-start gap-2 p-2.5 rounded-lg bg-[#220a0a] border border-[#dc2626] text-[11px] text-[#fca5a5] cursor-pointer">
              <input
                type="checkbox"
                checked={confirmPermanent}
                disabled={running}
                onChange={(e) => setConfirmPermanent(e.target.checked)}
                className="mt-0.5 accent-[#dc2626]"
              />
              <span>
                Confirmo la eliminacion permanente sin pasar por Papelera de{" "}
                {formatBytes(totalStagedBytes)}.
              </span>
            </label>
          )}
        </div>

        {preflight && (
          <div className="p-3 rounded-xl bg-[#0f1014] border border-[#262932] space-y-2 text-[12px]">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-1.5 font-semibold">
                {preflight.can_proceed ? (
                  <>
                    <CheckCircle2 className="w-4 h-4 text-[#10b981]" />
                    <span className="text-[#34d399]">Validacion aprobada</span>
                  </>
                ) : (
                  <>
                    <AlertTriangle className="w-4 h-4 text-[#ef4444]" />
                    <span className="text-[#f87171]">Operacion bloqueada</span>
                  </>
                )}
              </div>
              <span className="text-[11px] text-[#989da6] tabular">
                {formatCount(preflight.total_files)} archivos · {formatBytes(preflight.total_bytes)}
              </span>
            </div>

            {needsDest && preflight.dest_volume && (
              <div className="text-[11px] text-[#989da6] space-y-0.5 tabular">
                <div>
                  Modo fisico:{" "}
                  <strong className="text-[#f4f5f7]">
                    {preflight.same_volume && mode !== "copy"
                      ? "Renombrado atomico en mismo volumen"
                      : "Copia transaccional entre discos"}
                  </strong>
                </div>
                <div>
                  Destino libre: {formatBytes(preflight.dest_available_before)} →{" "}
                  <strong className="text-[#f4f5f7]">
                    {formatBytes(Math.max(0, preflight.dest_available_after))}
                  </strong>
                </div>
              </div>
            )}

            {preflight.errors.map((err, i) => (
              <div
                key={i}
                className="p-2 rounded bg-[#220a0a] border border-[#dc2626] text-[11px] text-[#fca5a5]"
              >
                {err}
              </div>
            ))}

            {preflight.warnings.map((w, i) => (
              <div
                key={i}
                className="p-2 rounded bg-[#1f1606] border border-[#d97706] text-[11px] text-[#fcd34d]"
              >
                {w}
              </div>
            ))}
          </div>
        )}

        {progress && (
          <div className="p-3 rounded-xl bg-[#0f1014] border border-[#0066ff] space-y-2 text-[12px]">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-[#f4f5f7] uppercase text-[11px]">
                Estado: {progress.state}
              </span>
              <span className="tabular text-[#989da6] text-[11px]">
                {formatBytes(progress.bytes_per_sec)}/s · ETA {formatEta(progress.eta_seconds)}
              </span>
            </div>

            <div className="w-full h-1.5 rounded-full bg-[#1a1d24] overflow-hidden">
              <div
                className="h-full lithos-brand-bar transition-all duration-[120ms]"
                style={{ width: `${pct}%` }}
              />
            </div>

            <div className="flex items-center justify-between text-[11px] text-[#989da6] tabular">
              <span>
                {formatBytes(progress.completed_bytes)} / {formatBytes(progress.total_bytes)}
              </span>
              <span>
                {formatCount(progress.completed_files)} / {formatCount(progress.total_files)} arch.
              </span>
            </div>

            {progress.current_item && (
              <div className="text-[10px] text-[#626770] truncate">{progress.current_item}</div>
            )}

            {progress.errors.length > 0 && (
              <div className="text-[11px] text-[#fca5a5] space-y-1">
                {progress.errors.slice(0, 3).map((e, idx) => (
                  <div key={idx} className="truncate">
                    {e}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      <div className="p-3 border-t border-[#1f2228] bg-black space-y-2 shrink-0">
        {running ? (
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={onTogglePause}
              className="flex items-center justify-center gap-1.5 h-8 rounded-lg bg-black hover:bg-[#16181d] border border-[#2a2d35] text-[12px] font-medium text-[#f4f5f7] transition-colors"
            >
              {paused ? <Play className="w-3.5 h-3.5" /> : <Pause className="w-3.5 h-3.5" />}
              <span>{paused ? "Reanudar" : "Pausar"}</span>
            </button>
            <button
              type="button"
              onClick={onCancelTransfer}
              className="flex items-center justify-center gap-1.5 h-8 rounded-lg bg-[#dc2626] hover:bg-[#b91c1c] border border-[#ef4444] text-[12px] font-medium text-white transition-colors"
            >
              <Square className="w-3.5 h-3.5" />
              <span>Cancelar</span>
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              disabled={items.length === 0 || preflightLoading}
              onClick={onRunPreflight}
              className="flex items-center justify-center gap-1.5 h-8 rounded-lg bg-black hover:bg-[#16181d] border border-[#2a2d35] hover:border-[#3f4450] text-[12px] font-medium text-[#f4f5f7] disabled:opacity-35 transition-colors"
            >
              <ShieldCheck className="w-3.5 h-3.5" />
              <span>{preflightLoading ? "Validando..." : "Validar"}</span>
            </button>

            <button
              type="button"
              disabled={
                items.length === 0 ||
                (needsDest && !destinationDir.trim()) ||
                (mode === "permanent_delete" && !confirmPermanent) ||
                (preflight !== null && !preflight.can_proceed)
              }
              onClick={onExecute}
              className={`flex items-center justify-center gap-1.5 h-8 rounded-lg text-[12px] font-medium text-white border disabled:opacity-35 transition-colors ${
                mode === "permanent_delete" || mode === "trash"
                  ? "bg-[#dc2626] hover:bg-[#b91c1c] border-[#ef4444]"
                  : "bg-[#0066ff] hover:bg-[#0052cc] border-[#3385ff]"
              }`}
            >
              {mode === "trash" || mode === "permanent_delete" ? (
                <Trash2 className="w-3.5 h-3.5" />
              ) : (
                <Play className="w-3.5 h-3.5" />
              )}
              <span>Ejecutar</span>
            </button>
          </div>
        )}
      </div>
    </aside>
  );
}
