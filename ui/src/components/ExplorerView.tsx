import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowDown,
  ArrowRightLeft,
  ArrowUp,
  ChevronRight,
  ExternalLink,
  File as FileIcon,
  Folder,
  LayoutGrid,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type {
  DirectoryPage,
  FilterKind,
  NodeEntryDto,
  SortField,
  StagedItem,
  TreemapItem,
} from "../types/lithos";
import { formatBytes, formatCount, formatDate } from "../utils/format";
import { ContextMenu, type ContextMenuTarget } from "./ContextMenu";
import { TreemapCanvas } from "./TreemapCanvas";

interface ExplorerViewProps {
  page: DirectoryPage | null;
  treemapItems: TreemapItem[];
  sort: SortField;
  desc: boolean;
  filter: FilterKind;
  onNavigateNode: (nodeId: number) => void;
  onChangeSort: (field: SortField) => void;
  onChangeFilter: (filter: FilterKind) => void;
  onStageItems: (items: StagedItem[], openForMove?: boolean) => void;
  onQuickTrash: (items: StagedItem[]) => void;
  onRevealPath: (path: string) => void;
  onCopyPath: (path: string) => void;
  onHoverPath: (path: string | null) => void;
}

const FILTER_OPTIONS: Array<{ id: FilterKind; label: string }> = [
  { id: "all", label: "Todos" },
  { id: "hidden_or_system", label: "Ocultos y sistema" },
  { id: "heavy_folders", label: "Carpetas >500 MB" },
  { id: "installers_and_archives", label: "Instaladores y archivos" },
  { id: "local_only", label: "Solo locales" },
  { id: "dev_caches", label: "Caches dev" },
  { id: "access_denied", label: "Sin acceso" },
];

export function ExplorerView({
  page,
  treemapItems,
  sort,
  desc,
  filter,
  onNavigateNode,
  onChangeSort,
  onChangeFilter,
  onStageItems,
  onQuickTrash,
  onRevealPath,
  onCopyPath,
  onHoverPath,
}: ExplorerViewProps) {
  const parentRef = useRef<HTMLDivElement>(null);
  const splitRef = useRef<HTMLDivElement>(null);
  const localFilterRef = useRef<HTMLInputElement>(null);

  const [localQuery, setLocalQuery] = useState("");
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [focusedId, setFocusedId] = useState<number | null>(null);
  const [anchorIdx, setAnchorIdx] = useState<number | null>(null);
  const [showTreemap, setShowTreemap] = useState(true);
  const [treemapWidthPct, setTreemapWidthPct] = useState<number>(() => {
    const saved = Number(localStorage.getItem("lithos.treemapWidthPct"));
    return Number.isFinite(saved) && saved >= 22 && saved <= 65 ? saved : 40;
  });
  const [draggingSplit, setDraggingSplit] = useState(false);
  const [contextTarget, setContextTarget] = useState<ContextMenuTarget | null>(null);

  useEffect(() => {
    setLocalQuery("");
    setSelectedIds(new Set());
    setAnchorIdx(null);
    const first = page?.items[0]?.id ?? null;
    setFocusedId(first);
  }, [page?.current.id]);

  const items = useMemo(() => {
    const base = page?.items ?? [];
    const q = localQuery.trim().toLowerCase();
    if (!q) return base;
    return base.filter((item) => item.name.toLowerCase().includes(q));
  }, [page?.items, localQuery]);

  const rowVirtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 36,
    overscan: 14,
  });

  const maxSizeInPage = useMemo(() => {
    let m = 0;
    for (const item of items) {
      if (item.allocated_size > m) m = item.allocated_size;
    }
    return m || 1;
  }, [items]);

  const selectedEntries = useMemo(
    () => items.filter((item) => selectedIds.has(item.id)),
    [items, selectedIds]
  );

  const focusedItem = useMemo(
    () => items.find((i) => i.id === focusedId) ?? null,
    [items, focusedId]
  );

  const toStaged = (entry: NodeEntryDto): StagedItem => ({
    path: entry.full_path,
    name: entry.name,
    allocated_size: entry.allocated_size,
    is_dir: entry.is_dir,
  });

  useEffect(() => {
    if (!draggingSplit) return;
    const onMove = (e: MouseEvent) => {
      const box = splitRef.current?.getBoundingClientRect();
      if (!box || box.width <= 0) return;
      const rightPct = ((box.right - e.clientX) / box.width) * 100;
      const clamped = Math.max(22, Math.min(62, rightPct));
      setTreemapWidthPct(clamped);
      localStorage.setItem("lithos.treemapWidthPct", String(Math.round(clamped)));
    };
    const onUp = () => setDraggingSplit(false);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [draggingSplit]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT";
      if (inInput) return;
      if (!page) return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        localFilterRef.current?.focus();
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setSelectedIds(new Set(items.map((i) => i.id)));
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "c") {
        if (focusedItem) {
          e.preventDefault();
          onCopyPath(focusedItem.full_path);
        }
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "x") {
        const batch = selectedEntries.length > 0 ? selectedEntries : focusedItem ? [focusedItem] : [];
        if (batch.length > 0) {
          e.preventDefault();
          onStageItems(batch.map(toStaged), true);
          setSelectedIds(new Set());
        }
        return;
      }

      if (e.key === "Delete") {
        const batch = selectedEntries.length > 0 ? selectedEntries : focusedItem ? [focusedItem] : [];
        if (batch.length > 0) {
          e.preventDefault();
          onQuickTrash(batch.map(toStaged));
          setSelectedIds(new Set());
        }
        return;
      }

      if (e.key === "Backspace" && page.current.parent_id !== null) {
        e.preventDefault();
        onNavigateNode(page.current.parent_id);
        return;
      }

      if (items.length === 0) return;
      const curIdx = items.findIndex((i) => i.id === focusedId);

      if (e.key === "ArrowDown" || e.key === "j") {
        e.preventDefault();
        const nextIdx = curIdx < 0 ? 0 : Math.min(items.length - 1, curIdx + 1);
        setFocusedId(items[nextIdx].id);
        rowVirtualizer.scrollToIndex(nextIdx, { align: "auto" });
        return;
      }

      if (e.key === "ArrowUp" || e.key === "k") {
        e.preventDefault();
        const prevIdx = curIdx < 0 ? 0 : Math.max(0, curIdx - 1);
        setFocusedId(items[prevIdx].id);
        rowVirtualizer.scrollToIndex(prevIdx, { align: "auto" });
        return;
      }

      if (e.key === " " && focusedItem) {
        e.preventDefault();
        setSelectedIds((prev) => {
          const next = new Set(prev);
          if (next.has(focusedItem.id)) next.delete(focusedItem.id);
          else next.add(focusedItem.id);
          return next;
        });
        return;
      }

      if (e.key === "Enter" && focusedItem) {
        e.preventDefault();
        if (focusedItem.is_dir) {
          onNavigateNode(focusedItem.id);
        } else {
          onRevealPath(focusedItem.full_path);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    page,
    items,
    focusedId,
    focusedItem,
    selectedEntries,
    onNavigateNode,
    onStageItems,
    onQuickTrash,
    onRevealPath,
    onCopyPath,
    rowVirtualizer,
  ]);

  const handleRowClick = (idx: number, item: NodeEntryDto, e: React.MouseEvent) => {
    setFocusedId(item.id);
    if (e.shiftKey && anchorIdx !== null) {
      const start = Math.min(anchorIdx, idx);
      const end = Math.max(anchorIdx, idx);
      setSelectedIds((prev) => {
        const next = new Set(prev);
        for (let i = start; i <= end; i++) {
          next.add(items[i].id);
        }
        return next;
      });
    } else {
      setAnchorIdx(idx);
    }
  };

  const toggleSelect = (idx: number, id: number, shiftKey: boolean) => {
    if (shiftKey && anchorIdx !== null) {
      const start = Math.min(anchorIdx, idx);
      const end = Math.max(anchorIdx, idx);
      setSelectedIds((prev) => {
        const next = new Set(prev);
        for (let i = start; i <= end; i++) {
          next.add(items[i].id);
        }
        return next;
      });
      return;
    }
    setAnchorIdx(idx);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleSelectAll = () => {
    if (selectedIds.size === items.length && items.length > 0) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(items.map((i) => i.id)));
    }
  };

  const renderSortIcon = (field: SortField) => {
    if (sort !== field) return null;
    return desc ? (
      <ArrowDown className="w-3 h-3 inline ml-1 text-[#47b3d9]" />
    ) : (
      <ArrowUp className="w-3 h-3 inline ml-1 text-[#47b3d9]" />
    );
  };

  if (!page) {
    return (
      <div className="h-full flex items-center justify-center text-[13px] text-[#989da6]">
        Ejecuta un escaneo desde Volumenes para inspeccionar el arbol de directorios.
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="px-3.5 py-2 border-b border-[#1f2228] bg-[#0a0b0d] flex flex-wrap items-center justify-between gap-2 shrink-0">
        <div className="flex items-center gap-0.5 min-w-0 flex-wrap flex-1">
          {page.breadcrumbs.map((bc, idx) => (
            <div key={bc.id} className="flex items-center gap-0.5 min-w-0">
              {idx > 0 && <ChevronRight className="w-3.5 h-3.5 text-[#626770] shrink-0" />}
              <button
                type="button"
                onClick={() => onNavigateNode(bc.id)}
                className={`px-2 py-0.5 rounded-md text-[12px] truncate max-w-[200px] transition-colors ${
                  idx === page.breadcrumbs.length - 1
                    ? "bg-[#181a20] border border-[#2d313a] text-[#f4f5f7] font-medium"
                    : "text-[#989da6] hover:text-[#f4f5f7] hover:bg-[#16181d] border border-transparent"
                }`}
              >
                {bc.name}
              </button>
            </div>
          ))}
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <div className="relative flex items-center">
            <Search className="w-3 h-3 text-[#626770] absolute left-2.5 pointer-events-none" />
            <input
              ref={localFilterRef}
              type="text"
              value={localQuery}
              onChange={(e) => setLocalQuery(e.target.value)}
              placeholder="Filtrar... (Ctrl+F)"
              className="h-7 w-48 pl-7 pr-6 rounded-md bg-black border border-[#2a2d35] focus:border-[#0066ff] text-[11.5px] text-[#f4f5f7] placeholder:text-[#626770] outline-none"
            />
            {localQuery && (
              <button
                type="button"
                onClick={() => setLocalQuery("")}
                className="absolute right-1.5 text-[#626770] hover:text-[#f4f5f7]"
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>

          <span className="text-[11px] text-[#989da6] tabular hidden sm:inline">
            {formatCount(items.length)}/{formatCount(page.total_matching)} ·{" "}
            {formatBytes(page.current.allocated_size)}
          </span>

          <button
            type="button"
            onClick={() => setShowTreemap((v) => !v)}
            className={`flex items-center gap-1.5 h-7 px-2.5 rounded-md border text-[11.5px] font-medium transition-colors ${
              showTreemap
                ? "bg-[#0066ff] border-[#3385ff] text-white"
                : "bg-black border-[#2a2d35] text-[#f4f5f7] hover:bg-[#16181d] hover:border-[#3f4450]"
            }`}
          >
            <LayoutGrid className="w-3.5 h-3.5" />
            <span>Mapa</span>
          </button>
        </div>
      </div>

      <div className="px-3.5 py-2 border-b border-[#1f2228] bg-[#060708] flex flex-wrap items-center justify-between gap-2 shrink-0">
        <div className="flex items-center gap-1 flex-wrap">
          {FILTER_OPTIONS.map((f) => (
            <button
              key={f.id}
              type="button"
              onClick={() => onChangeFilter(f.id)}
              className={`h-6 px-2.5 rounded-md text-[11px] font-medium border transition-colors ${
                filter === f.id
                  ? "bg-[#f4f5f7] text-black border-[#f4f5f7]"
                  : "bg-black text-[#989da6] border-[#24272f] hover:text-[#f4f5f7] hover:border-[#3a3f4a]"
              }`}
            >
              {f.label}
            </button>
          ))}
        </div>

        {selectedEntries.length > 0 && (
          <div className="flex items-center gap-2">
            <span className="text-[11.5px] text-[#f4f5f7] tabular">
              {selectedEntries.length}{" "}
              {selectedEntries.length === 1 ? "seleccionado" : "seleccionados"} (
              {formatBytes(selectedEntries.reduce((s, e) => s + e.allocated_size, 0))})
            </span>
            <button
              type="button"
              onClick={() => {
                onStageItems(selectedEntries.map(toStaged), true);
                setSelectedIds(new Set());
              }}
              className="flex items-center gap-1.5 h-6 px-3 rounded-md bg-[#0066ff] hover:bg-[#0052cc] border border-[#3385ff] text-white text-[11px] font-medium transition-colors"
            >
              <ArrowRightLeft className="w-3 h-3" />
              <span>Preparar lote</span>
            </button>
            <button
              type="button"
              onClick={() => {
                onQuickTrash(selectedEntries.map(toStaged));
                setSelectedIds(new Set());
              }}
              className="flex items-center gap-1.5 h-6 px-3 rounded-md bg-[#dc2626] hover:bg-[#b91c1c] border border-[#ef4444] text-white text-[11px] font-medium transition-colors"
            >
              <Trash2 className="w-3 h-3" />
              <span>Papelera</span>
            </button>
          </div>
        )}
      </div>

      <div ref={splitRef} className="flex-1 flex flex-col lg:flex-row min-h-0 overflow-hidden">
        <div className="flex-1 flex flex-col min-w-0 min-h-0">
          <div className="grid grid-cols-[28px_minmax(180px,1.8fr)_100px_96px_64px_76px_88px_104px] items-center gap-2 px-3 h-8 border-b border-[#1f2228] bg-[#0a0b0d] text-[11px] font-medium text-[#989da6] shrink-0">
            <div>
              <input
                type="checkbox"
                checked={items.length > 0 && selectedIds.size === items.length}
                onChange={toggleSelectAll}
                className="accent-[#0066ff]"
              />
            </div>
            <button
              type="button"
              onClick={() => onChangeSort("name")}
              className="text-left hover:text-[#f4f5f7] truncate"
            >
              Nombre {renderSortIcon("name")}
            </button>
            <div>Proporcion</div>
            <button
              type="button"
              onClick={() => onChangeSort("allocated_size")}
              className="text-right hover:text-[#f4f5f7]"
            >
              En disco {renderSortIcon("allocated_size")}
            </button>
            <div className="text-right">%</div>
            <button
              type="button"
              onClick={() => onChangeSort("file_count")}
              className="text-right hover:text-[#f4f5f7]"
            >
              Archivos {renderSortIcon("file_count")}
            </button>
            <button
              type="button"
              onClick={() => onChangeSort("modified_at")}
              className="text-right hover:text-[#f4f5f7]"
            >
              Modificado {renderSortIcon("modified_at")}
            </button>
            <div className="text-right">Acciones</div>
          </div>

          <div
            ref={parentRef}
            onMouseLeave={() => onHoverPath(null)}
            className="flex-1 overflow-y-auto"
          >
            {items.length === 0 ? (
              <div className="p-8 text-center text-[12px] text-[#626770]">
                Ningun elemento coincide con el filtro activo en esta carpeta.
              </div>
            ) : (
              <div
                style={{
                  height: `${rowVirtualizer.getTotalSize()}px`,
                  width: "100%",
                  position: "relative",
                }}
              >
                {rowVirtualizer.getVirtualItems().map((vRow) => {
                  const item = items[vRow.index];
                  const isChecked = selectedIds.has(item.id);
                  const isFocused = focusedId === item.id;
                  const barPct = Math.min(100, (item.allocated_size / maxSizeInPage) * 100);
                  const logicalDiff =
                    item.logical_size > 0 &&
                    Math.abs(item.logical_size - item.allocated_size) > 4096;
                  const isHiddenItem =
                    item.labels.includes("OCULTO") || item.labels.includes("SISTEMA");

                  return (
                    <div
                      key={item.id}
                      onMouseEnter={() => onHoverPath(item.full_path)}
                      onClick={(e) => handleRowClick(vRow.index, item, e)}
                      onDoubleClick={() => {
                        if (item.is_dir) onNavigateNode(item.id);
                      }}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        setFocusedId(item.id);
                        setContextTarget({
                          x: e.clientX,
                          y: e.clientY,
                          id: item.id,
                          name: item.name,
                          fullPath: item.full_path,
                          allocatedSize: item.allocated_size,
                          isDir: item.is_dir,
                        });
                      }}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        height: `${vRow.size}px`,
                        transform: `translateY(${vRow.start}px)`,
                      }}
                      className={`grid grid-cols-[28px_minmax(180px,1.8fr)_100px_96px_64px_76px_88px_104px] items-center gap-2 px-3 border-b border-[#16181d] text-[12px] cursor-default transition-colors ${
                        isFocused
                          ? "bg-[#111824] border-l-2 border-l-[#47b3d9]"
                          : isChecked
                          ? "bg-[#12141a]"
                          : "hover:bg-[#111318]"
                      }`}
                    >
                      <div onClick={(e) => e.stopPropagation()}>
                        <input
                          type="checkbox"
                          checked={isChecked}
                          onChange={(e) => {
                            const shift = (e.nativeEvent as MouseEvent).shiftKey;
                            toggleSelect(vRow.index, item.id, shift);
                          }}
                          className="accent-[#0066ff]"
                        />
                      </div>

                      <div className="flex items-center gap-2 min-w-0">
                        {item.is_dir ? (
                          <Folder
                            className={`w-4 h-4 shrink-0 ${
                              isHiddenItem ? "text-[#f59e0b]" : "text-[#a8b3c4]"
                            }`}
                          />
                        ) : (
                          <FileIcon className="w-4 h-4 text-[#78808c] shrink-0" />
                        )}
                        <span className="truncate text-[#f4f5f7] font-medium">{item.name}</span>
                        {item.labels.slice(0, 2).map((lbl) => (
                          <span
                            key={lbl}
                            className={`px-1.5 py-0.2 rounded text-[9px] font-semibold tracking-wide shrink-0 ${
                              lbl === "OCULTO" || lbl === "SISTEMA"
                                ? "bg-[#d97706] text-white"
                                : lbl === "SIN ACCESO"
                                ? "bg-[#dc2626] text-white"
                                : "bg-[#1f2228] text-[#c8cdd5]"
                            }`}
                          >
                            {lbl}
                          </span>
                        ))}
                      </div>

                      <div className="flex items-center">
                        <div className="w-full h-1.5 rounded-full bg-[#1a1d24] overflow-hidden">
                          <div
                            className={`h-full rounded-full ${
                              item.hidden_allocated_size > item.allocated_size * 0.5
                                ? "bg-[#d97706]"
                                : "lithos-brand-bar"
                            }`}
                            style={{ width: `${barPct}%` }}
                          />
                        </div>
                      </div>

                      <div
                        className="text-right tabular font-medium text-[#f4f5f7]"
                        title={
                          logicalDiff
                            ? `Tamano logico: ${formatBytes(item.logical_size)}`
                            : undefined
                        }
                      >
                        {formatBytes(item.allocated_size)}
                      </div>

                      <div className="text-right tabular text-[#989da6]">
                        {item.percent_of_parent.toFixed(1)}%
                      </div>

                      <div className="text-right tabular text-[#989da6]">
                        {item.is_dir ? formatCount(item.file_count) : "-"}
                      </div>

                      <div className="text-right tabular text-[#626770]">
                        {formatDate(item.modified_at)}
                      </div>

                      <div
                        className="flex items-center justify-end gap-1"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <button
                          type="button"
                          title="Configurar en lote (Ctrl+X)"
                          onClick={() => onStageItems([toStaged(item)], true)}
                          className="p-1 rounded hover:bg-[#0066ff] text-[#989da6] hover:text-white transition-colors"
                        >
                          <ArrowRightLeft className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Mostrar en el explorador del sistema"
                          onClick={() => onRevealPath(item.full_path)}
                          className="p-1 rounded hover:bg-[#1f2228] text-[#989da6] hover:text-[#f4f5f7] transition-colors"
                        >
                          <ExternalLink className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Enviar a Papelera (Supr)"
                          onClick={() => onQuickTrash([toStaged(item)])}
                          className="p-1 rounded hover:bg-[#dc2626] text-[#989da6] hover:text-white transition-colors"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {showTreemap && (
          <>
            <div
              onMouseDown={() => setDraggingSplit(true)}
              title="Arrastra para ajustar ancho del mapa"
              className="hidden lg:block w-1.5 cursor-col-resize bg-[#16181d] hover:bg-[#47b3d9] transition-colors shrink-0"
            />
            <div
              className="h-[240px] lg:h-auto border-t lg:border-t-0 border-[#1f2228] shrink-0"
              style={{
                width: window.innerWidth >= 1024 ? `${treemapWidthPct}%` : "100%",
              }}
            >
              <TreemapCanvas
                items={treemapItems}
                selectedId={focusedId}
                onSelect={(tm) => {
                  if (tm.id !== null) setFocusedId(tm.id);
                }}
                onDrillDown={onNavigateNode}
                onHoverPath={onHoverPath}
                onContextMenuItem={(tm, x, y) => {
                  setContextTarget({
                    x,
                    y,
                    id: tm.id,
                    name: tm.name,
                    fullPath: tm.full_path,
                    allocatedSize: tm.allocated_size,
                    isDir: tm.is_dir,
                  });
                }}
              />
            </div>
          </>
        )}
      </div>

      <ContextMenu
        target={contextTarget}
        onClose={() => setContextTarget(null)}
        onOpenDir={onNavigateNode}
        onStage={(t) =>
          onStageItems([
            {
              path: t.fullPath,
              name: t.name,
              allocated_size: t.allocatedSize,
              is_dir: t.isDir,
            },
          ])
        }
        onMoveToOtherDisk={(t) =>
          onStageItems(
            [
              {
                path: t.fullPath,
                name: t.name,
                allocated_size: t.allocatedSize,
                is_dir: t.isDir,
              },
            ],
            true
          )
        }
        onCopyPath={onCopyPath}
        onReveal={onRevealPath}
        onTrash={(t) =>
          onQuickTrash([
            {
              path: t.fullPath,
              name: t.name,
              allocated_size: t.allocatedSize,
              is_dir: t.isDir,
            },
          ])
        }
      />
    </div>
  );
}
