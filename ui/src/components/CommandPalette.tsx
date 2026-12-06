import { useEffect, useRef, useState } from "react";
import { File as FileIcon, Folder, Search, X } from "lucide-react";
import { searchArena } from "../api/lithos";
import type { SearchHit } from "../types/lithos";
import { formatBytes } from "../utils/format";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onJumpToNode: (nodeId: number) => void;
}

export function CommandPalette({ open, onClose, onJumpToNode }: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [loading, setLoading] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setActiveIdx(0);
    setTimeout(() => inputRef.current?.focus(), 20);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const handle = setTimeout(async () => {
      setLoading(true);
      try {
        const res = await searchArena({ query: query.trim() || ">100mb", limit: 60 });
        setHits(res);
        setActiveIdx(0);
      } catch {
        setHits([]);
      } finally {
        setLoading(false);
      }
    }, 120);
    return () => clearTimeout(handle);
  }, [open, query]);

  if (!open) return null;

  const selectHit = (h: SearchHit) => {
    const target = h.is_dir ? h.id : h.parent_id ?? 0;
    onJumpToNode(target);
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-start justify-center pt-[10vh] px-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-[680px] rounded-xl glass-popover overflow-hidden flex flex-col max-h-[70vh]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 h-12 border-b border-white/[0.08] flex items-center gap-3">
          <Search className="w-4 h-4 text-[#47b3d9] shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setActiveIdx((i) => Math.min(hits.length - 1, i + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setActiveIdx((i) => Math.max(0, i - 1));
              } else if (e.key === "Enter" && hits[activeIdx]) {
                e.preventDefault();
                selectHit(hits[activeIdx]);
              }
            }}
            placeholder="Buscar rutas o filtros (>1gb, ext:iso, hidden:true)..."
            className="flex-1 bg-transparent text-[13px] text-[#f4f5f7] placeholder:text-[#626770] outline-none"
          />
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded text-[#989da6] hover:text-[#f4f5f7]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-white/[0.045]">
          {loading ? (
            <div className="p-4 text-[12px] text-[#989da6]">Consultando indice en memoria...</div>
          ) : hits.length === 0 ? (
            <div className="p-6 text-center text-[12px] text-[#626770]">
              Sin coincidencias para la consulta actual.
            </div>
          ) : (
            hits.map((h, idx) => (
              <button
                key={h.id}
                type="button"
                onClick={() => selectHit(h)}
                onMouseEnter={() => setActiveIdx(idx)}
                className={`w-full px-4 py-2.5 flex items-center justify-between gap-4 text-left text-[12px] ${
                  idx === activeIdx ? "bg-[#0066ff]/20" : "hover:bg-[#14161c]"
                }`}
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  {h.is_dir ? (
                    <Folder className="w-4 h-4 text-[#a8b3c4] shrink-0" />
                  ) : (
                    <FileIcon className="w-4 h-4 text-[#989da6] shrink-0" />
                  )}
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-medium text-[#f4f5f7] truncate">{h.name}</span>
                      {h.labels.slice(0, 2).map((lbl) => (
                        <span
                          key={lbl}
                          className="px-1.5 py-0.2 rounded text-[9px] font-semibold bg-white/[0.07] text-[#989da6]"
                        >
                          {lbl}
                        </span>
                      ))}
                    </div>
                    <div className="text-[11px] text-[#626770] truncate">{h.relative_path}</div>
                  </div>
                </div>
                <span className="tabular font-semibold text-[#f4f5f7] shrink-0">
                  {formatBytes(h.allocated_size)}
                </span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
