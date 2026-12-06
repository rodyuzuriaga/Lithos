import { useEffect, useRef, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import type { ScanOptions } from "../types/lithos";

interface ScanOptionsPopoverProps {
  options: ScanOptions;
  disabled: boolean;
  onChangeOptions: (opts: ScanOptions) => void;
}

export function ScanOptionsPopover({
  options,
  disabled,
  onChangeOptions,
}: ScanOptionsPopoverProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
    };
  }, [open]);

  const toggle = (key: keyof ScanOptions) => {
    onChangeOptions({ ...options, [key]: !options[key] });
  };

  return (
    <div ref={rootRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        title="Opciones de escaneo"
        className={`p-1.5 rounded-md border transition-colors ${
          open
            ? "bg-[#0066ff] border-[#3385ff] text-white"
            : "bg-black border-[#2a2d35] text-[#c8cdd5] hover:text-white hover:bg-[#16181d] hover:border-[#3f4450]"
        }`}
      >
        <SlidersHorizontal className="w-3.5 h-3.5" />
      </button>

      {open && (
        <div className="absolute right-0 top-9 z-50 w-80 rounded-xl glass-popover p-3 space-y-2.5 text-[12px]">
          <div className="pb-2 border-b border-white/[0.07]">
            <div className="text-[12px] font-semibold text-[#f4f5f7]">
              Parametros de escaneo
            </div>
            <div className="text-[11px] text-[#989da6]">
              Ajusta como Lithos contabiliza el espacio fisico en disco.
            </div>
          </div>

          <label
            className={`flex items-start gap-2.5 p-2 rounded-lg hover:bg-white/[0.04] cursor-pointer ${
              disabled ? "opacity-50 pointer-events-none" : ""
            }`}
          >
            <input
              type="checkbox"
              checked={options.dedupe_hardlinks}
              disabled={disabled}
              onChange={() => toggle("dedupe_hardlinks")}
              className="mt-0.5 accent-[#0066ff]"
            />
            <div className="min-w-0">
              <div className="font-medium text-[#f4f5f7]">
                Evitar duplicar peso de enlaces duros (hardlinks)
              </div>
              <div className="text-[11px] text-[#989da6] leading-snug mt-0.5">
                No suma dos veces archivos que comparten los mismos bloques fisicos en disco
                (WinSxS, pnpm, librerias de juegos).
              </div>
            </div>
          </label>

          <label
            className={`flex items-start gap-2.5 p-2 rounded-lg hover:bg-white/[0.04] cursor-pointer ${
              disabled ? "opacity-50 pointer-events-none" : ""
            }`}
          >
            <input
              type="checkbox"
              checked={options.stay_on_filesystem}
              disabled={disabled}
              onChange={() => toggle("stay_on_filesystem")}
              className="mt-0.5 accent-[#0066ff]"
            />
            <div className="min-w-0">
              <div className="font-medium text-[#f4f5f7]">
                Mantener escaneo en el mismo volumen
              </div>
              <div className="text-[11px] text-[#989da6] leading-snug mt-0.5">
                Evita cruzar hacia otros discos o particiones montadas dentro de una subcarpeta.
              </div>
            </div>
          </label>

          <label
            className={`flex items-start gap-2.5 p-2 rounded-lg hover:bg-white/[0.04] cursor-pointer ${
              disabled ? "opacity-50 pointer-events-none" : ""
            }`}
          >
            <input
              type="checkbox"
              checked={options.skip_virtual_fs}
              disabled={disabled}
              onChange={() => toggle("skip_virtual_fs")}
              className="mt-0.5 accent-[#0066ff]"
            />
            <div className="min-w-0">
              <div className="font-medium text-[#f4f5f7]">
                Omitir rutas virtuales del sistema
              </div>
              <div className="text-[11px] text-[#989da6] leading-snug mt-0.5">
                Ignora sistemas de archivos virtuales en memoria (/proc, /sys, /dev en Linux).
              </div>
            </div>
          </label>
        </div>
      )}
    </div>
  );
}
