import { useEffect, useRef } from "react";
import {
  ArrowRightLeft,
  Copy,
  ExternalLink,
  FolderOpen,
  ListPlus,
  Trash2,
} from "lucide-react";

export interface ContextMenuTarget {
  x: number;
  y: number;
  id: number | null;
  name: string;
  fullPath: string;
  allocatedSize: number;
  isDir: boolean;
}

interface ContextMenuProps {
  target: ContextMenuTarget | null;
  onClose: () => void;
  onOpenDir: (id: number) => void;
  onStage: (target: ContextMenuTarget) => void;
  onMoveToOtherDisk: (target: ContextMenuTarget) => void;
  onCopyPath: (path: string) => void;
  onReveal: (path: string) => void;
  onTrash: (target: ContextMenuTarget) => void;
}

export function ContextMenu({
  target,
  onClose,
  onOpenDir,
  onStage,
  onMoveToOtherDisk,
  onCopyPath,
  onReveal,
  onTrash,
}: ContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!target) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const onDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
    };
  }, [target, onClose]);

  if (!target) return null;

  const left = Math.min(target.x, window.innerWidth - 260);
  const top = Math.min(target.y, window.innerHeight - 255);

  return (
    <div
      ref={menuRef}
      style={{ left: Math.max(8, left), top: Math.max(8, top) }}
      className="fixed z-50 w-62 rounded-xl glass-popover p-1.5 text-[12px]"
    >
      <div className="px-2.5 py-1.5 border-b border-[#1f2228] mb-1">
        <div className="font-medium text-[#f4f5f7] truncate">{target.name}</div>
      </div>

      {target.isDir && target.id !== null && (
        <button
          type="button"
          onClick={() => {
            onOpenDir(target.id!);
            onClose();
          }}
          className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-[#f4f5f7] hover:bg-[#1a1d24] text-left"
        >
          <span className="flex items-center gap-2">
            <FolderOpen className="w-3.5 h-3.5 text-[#c8cdd5]" />
            <span>Abrir carpeta</span>
          </span>
          <span className="text-[10px] text-[#626770]">Enter</span>
        </button>
      )}

      <button
        type="button"
        onClick={() => {
          onMoveToOtherDisk(target);
          onClose();
        }}
        className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-[#f4f5f7] hover:bg-[#0066ff] hover:text-white text-left transition-colors"
      >
        <span className="flex items-center gap-2">
          <ArrowRightLeft className="w-3.5 h-3.5" />
          <span>Configurar en lote</span>
        </span>
        <span className="text-[10px] opacity-70">Ctrl+X</span>
      </button>

      <button
        type="button"
        onClick={() => {
          onStage(target);
          onClose();
        }}
        className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-[#f4f5f7] hover:bg-[#1a1d24] text-left"
      >
        <ListPlus className="w-3.5 h-3.5 text-[#989da6]" />
        <span>Anadir al lote</span>
      </button>

      <div className="my-1 border-t border-[#1f2228]" />

      <button
        type="button"
        onClick={() => {
          onCopyPath(target.fullPath);
          onClose();
        }}
        className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-[#f4f5f7] hover:bg-[#1a1d24] text-left"
      >
        <span className="flex items-center gap-2">
          <Copy className="w-3.5 h-3.5 text-[#989da6]" />
          <span>Copiar ruta completa</span>
        </span>
        <span className="text-[10px] text-[#626770]">Ctrl+Shift+C</span>
      </button>

      <button
        type="button"
        onClick={() => {
          onReveal(target.fullPath);
          onClose();
        }}
        className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-[#f4f5f7] hover:bg-[#1a1d24] text-left"
      >
        <ExternalLink className="w-3.5 h-3.5 text-[#989da6]" />
        <span>Mostrar en el explorador</span>
      </button>

      <div className="my-1 border-t border-[#1f2228]" />

      <button
        type="button"
        onClick={() => {
          onTrash(target);
          onClose();
        }}
        className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-[#fca5a5] hover:bg-[#dc2626] hover:text-white text-left transition-colors"
      >
        <span className="flex items-center gap-2">
          <Trash2 className="w-3.5 h-3.5" />
          <span>Enviar a Papelera</span>
        </span>
        <span className="text-[10px] opacity-75">Supr</span>
      </button>
    </div>
  );
}
