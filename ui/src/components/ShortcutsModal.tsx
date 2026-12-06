import { X } from "lucide-react";

interface ShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const GROUPS = [
  {
    title: "Navegacion rapida (Raton y Teclado)",
    items: [
      ["Boton lateral 4 / Alt + Izquierda", "Retroceder en el historial"],
      ["Boton lateral 5 / Alt + Derecha", "Avanzar en el historial"],
      ["Alt + Arriba / Backspace", "Subir a la carpeta padre"],
      ["Enter / Doble clic", "Entrar en carpeta o mostrar archivo"],
      ["Ctrl + 1 .. 6", "Cambiar entre vistas principales"],
    ],
  },
  {
    title: "Explorador y seleccion masiva",
    items: [
      ["Flechas Arriba/Abajo o J/K", "Mover foco por filas"],
      ["Espacio", "Marcar o desmarcar fila enfocada"],
      ["Shift + Clic", "Seleccionar rango de filas"],
      ["Ctrl + A", "Seleccionar todos los elementos visibles"],
      ["Ctrl + X", "Configurar seleccion o fila en el lote"],
      ["Supr (Delete)", "Enviar seleccion o fila a la Papelera"],
      ["Ctrl + Shift + C", "Copiar ruta completa al portapapeles"],
      ["Clic derecho", "Menu contextual de acciones"],
    ],
  },
  {
    title: "Interfaz y busqueda",
    items: [
      ["Ctrl + K", "Paleta de busqueda global (>1gb, ext:iso, hidden:true)"],
      ["Ctrl + B", "Contraer o expandir barra lateral"],
      ["Ctrl + J", "Abrir o cerrar lote de operaciones"],
      ["Ctrl + R / F5", "Re-escanear ruta actual"],
      ["?", "Abrir o cerrar esta referencia de atajos"],
    ],
  },
];

export function ShortcutsModal({ open, onClose }: ShortcutsModalProps) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-[660px] rounded-xl glass-popover overflow-hidden flex flex-col max-h-[82vh]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 h-11 border-b border-white/[0.08] flex items-center justify-between shrink-0">
          <h2 className="text-[13px] font-semibold text-[#f4f5f7]">
            Atajos de teclado y botones laterales del raton
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded text-[#989da6] hover:text-[#f4f5f7] hover:bg-white/[0.07]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-5">
          {GROUPS.map((g) => (
            <section key={g.title} className="space-y-2">
              <h3 className="text-[11px] font-semibold uppercase tracking-[0.04em] text-[#47b3d9]">
                {g.title}
              </h3>
              <div className="rounded-lg border border-white/[0.08] bg-white/[0.025] divide-y divide-white/[0.05]">
                {g.items.map(([key, desc]) => (
                  <div
                    key={key}
                    className="px-3 py-2 flex items-center justify-between gap-4 text-[12px]"
                  >
                    <span className="text-[#989da6]">{desc}</span>
                    <kbd className="px-2 py-0.5 rounded bg-[#18191d] border border-white/[0.11] text-[11px] text-[#f4f5f7] font-mono shrink-0">
                      {key}
                    </kbd>
                  </div>
                ))}
              </div>
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}
