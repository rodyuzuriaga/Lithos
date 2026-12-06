import { ArrowRightLeft, ExternalLink, FolderSearch, Trash2 } from "lucide-react";
import type { HiddenAuditReport, NodeEntryDto, StagedItem } from "../types/lithos";
import { formatBytes, formatCount } from "../utils/format";

interface HiddenAuditViewProps {
  report: HiddenAuditReport | null;
  onInspectInExplorer: (nodeId: number) => void;
  onStageItems: (items: StagedItem[], openForMove?: boolean) => void;
  onQuickTrash: (items: StagedItem[]) => void;
  onRevealPath: (path: string) => void;
}

export function HiddenAuditView({
  report,
  onInspectInExplorer,
  onStageItems,
  onQuickTrash,
  onRevealPath,
}: HiddenAuditViewProps) {
  if (!report) {
    return (
      <div className="h-full flex items-center justify-center text-[13px] text-[#989da6]">
        Ejecuta un escaneo primero para auditar peso oculto, placeholders de nube y focos profundos.
      </div>
    );
  }

  const toStaged = (e: NodeEntryDto): StagedItem => ({
    path: e.full_path,
    name: e.name,
    allocated_size: e.allocated_size,
    is_dir: e.is_dir,
  });

  const renderSection = (title: string, subtitle: string, rows: NodeEntryDto[]) => (
    <section className="rounded-xl bg-[#0f1014] border border-[#20232a] overflow-hidden">
      <div className="px-4 py-3 border-b border-[#1f2228] flex items-center justify-between gap-4">
        <div>
          <h2 className="text-[14px] font-semibold text-[#f4f5f7]">{title}</h2>
          <p className="text-[11px] text-[#989da6]">{subtitle}</p>
        </div>
        <span className="text-[11px] text-[#626770] tabular">{rows.length} elementos</span>
      </div>
      {rows.length === 0 ? (
        <div className="p-4 text-[12px] text-[#626770]">
          Sin elementos detectados en esta categoria.
        </div>
      ) : (
        <div className="divide-y divide-[#181a20]">
          {rows.map((row) => (
            <div
              key={row.id}
              className="px-4 py-2.5 flex items-center justify-between gap-4 hover:bg-[#14161c] text-[12px]"
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="font-medium text-[#f4f5f7] truncate">{row.name}</span>
                  {row.labels.map((lbl) => (
                    <span
                      key={lbl}
                      className="px-1.5 py-0.2 rounded text-[9px] font-semibold bg-[#d97706] text-white"
                    >
                      {lbl}
                    </span>
                  ))}
                </div>
                <div className="text-[11px] text-[#626770] truncate selectable-text">
                  {row.full_path}
                </div>
              </div>

              <div className="text-right shrink-0 tabular">
                <div className="font-semibold text-[#f4f5f7]">
                  {formatBytes(row.allocated_size)}
                </div>
                <div className="text-[11px] text-[#989da6]">
                  {row.percent_of_root.toFixed(1)}% · {formatCount(row.file_count)} arch.
                </div>
              </div>

              <div className="flex items-center gap-1 shrink-0">
                {row.is_dir && (
                  <button
                    type="button"
                    title="Abrir en Explorador"
                    onClick={() => onInspectInExplorer(row.id)}
                    className="p-1.5 rounded hover:bg-[#1f2228] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
                  >
                    <FolderSearch className="w-3.5 h-3.5" />
                  </button>
                )}
                <button
                  type="button"
                  title="Configurar en lote"
                  onClick={() => onStageItems([toStaged(row)], true)}
                  className="p-1.5 rounded hover:bg-[#0066ff] text-[#989da6] hover:text-white transition-colors"
                >
                  <ArrowRightLeft className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  title="Mostrar en el explorador del sistema"
                  onClick={() => onRevealPath(row.full_path)}
                  className="p-1.5 rounded hover:bg-[#1f2228] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  title="Enviar a Papelera"
                  onClick={() => onQuickTrash([toStaged(row)])}
                  className="p-1.5 rounded hover:bg-[#dc2626] text-[#989da6] hover:text-white transition-colors"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );

  return (
    <div className="h-full overflow-y-auto p-6 space-y-6">
      <div>
        <h1 className="text-[18px] font-semibold text-[#f4f5f7] tracking-[-0.01em]">
          Auditoria de peso oculto y contabilidad real
        </h1>
        <p className="text-[12px] text-[#989da6] mt-0.5 selectable-text">{report.root_path}</p>
      </div>

      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <div className="p-4 rounded-xl bg-[#0f1014] border border-[#20232a]">
          <div className="text-[11px] text-[#989da6]">Espacio real en disco</div>
          <div className="text-[20px] font-semibold text-[#f4f5f7] tabular mt-1">
            {formatBytes(report.total_allocated)}
          </div>
          <div className="text-[11px] text-[#626770] tabular mt-1">
            Logico: {formatBytes(report.total_logical)}
          </div>
        </div>

        <div className="p-4 rounded-xl bg-[#0f1014] border border-[#d97706]">
          <div className="text-[11px] text-[#fbbf24]">Oculto y de sistema</div>
          <div className="text-[20px] font-semibold text-[#f4f5f7] tabular mt-1">
            {formatBytes(report.hidden_allocated)}
          </div>
          <div className="text-[11px] text-[#989da6] tabular mt-1">
            {report.total_allocated > 0
              ? `${((report.hidden_allocated / report.total_allocated) * 100).toFixed(1)}% del total`
              : "0%"}
          </div>
        </div>

        <div className="p-4 rounded-xl bg-[#0f1014] border border-[#20232a]">
          <div className="text-[11px] text-[#989da6]">Archivos solo en nube</div>
          <div className="text-[20px] font-semibold text-[#f4f5f7] tabular mt-1">
            {formatBytes(report.cloud_logical_bytes)}
          </div>
          <div className="text-[11px] text-[#626770] tabular mt-1">
            {formatCount(report.cloud_placeholder_count)} placeholders (0 B locales)
          </div>
        </div>

        <div className="p-4 rounded-xl bg-[#0f1014] border border-[#20232a]">
          <div className="text-[11px] text-[#989da6]">Hardlinks y sin acceso</div>
          <div className="text-[20px] font-semibold text-[#f4f5f7] tabular mt-1">
            {formatCount(report.access_denied_count)} bloqueos
          </div>
          <div className="text-[11px] text-[#626770] tabular mt-1">
            Hardlinks dedup: {formatBytes(report.hardlink_deduped_bytes)}
          </div>
        </div>
      </div>

      {report.volume_unaccounted_bytes !== null && report.volume_unaccounted_bytes > 0 && (
        <div className="p-4 rounded-xl bg-[#0f1014] border border-[#262932] text-[12px] text-[#989da6]">
          <strong className="text-[#f4f5f7]">Delta a nivel de volumen: </strong>
          El sistema reporta {formatBytes(report.volume_used_bytes ?? 0)} usados y el escaneo
          contabilizo {formatBytes(report.total_allocated)}. Diferencia de{" "}
          <strong className="text-[#f4f5f7] tabular">
            {formatBytes(report.volume_unaccounted_bytes)}
          </strong>{" "}
          atribuible a instantaneas VSS, System Volume Information o archivos protegidos del kernel.
        </div>
      )}

      {renderSection(
        "Subarboles y archivos ocultos o de sistema",
        "Elementos con atributo oculto o sistema que el explorador convencional suele esconder.",
        report.top_hidden_entries
      )}

      {renderSection(
        "Focos profundos de peso (carpetas concentradas)",
        "Carpetas enterradas varios niveles abajo donde se concentra un volumen significativo de datos.",
        report.deep_hotspots
      )}

      {renderSection(
        "Instaladores, archivos comprimidos e imagenes de disco",
        "Candidatos directos a eliminacion o traslado a disco secundario.",
        report.top_archives_installers
      )}
    </div>
  );
}
