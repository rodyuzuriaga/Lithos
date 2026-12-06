import { useEffect, useMemo, useRef, useState } from "react";
import type { TreemapItem } from "../types/lithos";
import { formatBytes } from "../utils/format";

interface TreemapCanvasProps {
  items: TreemapItem[];
  selectedId: number | null;
  onSelect: (item: TreemapItem) => void;
  onDrillDown: (nodeId: number) => void;
  onHoverPath?: (path: string | null) => void;
  onContextMenuItem?: (item: TreemapItem, x: number, y: number) => void;
}

interface LayoutRect {
  item: TreemapItem;
  x: number;
  y: number;
  w: number;
  h: number;
}

const CATEGORY_COLORS: Record<string, string> = {
  folder: "#131b26",
  hidden: "#36240e",
  virtual_disk: "#261830",
  dev_cache: "#102429",
  package: "#292116",
  file: "#15161a",
  other: "#0e0f12",
};

function squarify(
  items: TreemapItem[],
  x: number,
  y: number,
  w: number,
  h: number
): LayoutRect[] {
  const valid = items.filter((i) => i.allocated_size > 0);
  if (valid.length === 0 || w <= 1 || h <= 1) return [];

  const totalValue = valid.reduce((acc, i) => acc + i.allocated_size, 0);
  if (totalValue <= 0) return [];

  const totalArea = w * h;
  const scaled = valid.map((item) => ({
    item,
    area: (item.allocated_size / totalValue) * totalArea,
  }));

  const rects: LayoutRect[] = [];
  let cx = x;
  let cy = y;
  let cw = w;
  let ch = h;
  let row: typeof scaled = [];

  const worstAspect = (r: typeof scaled, shortSide: number) => {
    if (r.length === 0 || shortSide <= 0) return Infinity;
    const sum = r.reduce((s, e) => s + e.area, 0);
    let maxA = 0;
    let minA = Infinity;
    for (const e of r) {
      if (e.area > maxA) maxA = e.area;
      if (e.area < minA) minA = e.area;
    }
    if (minA <= 0) return Infinity;
    const s2 = sum * sum;
    const w2 = shortSide * shortSide;
    return Math.max((w2 * maxA) / s2, s2 / (w2 * minA));
  };

  const layoutRow = (r: typeof scaled) => {
    const sum = r.reduce((s, e) => s + e.area, 0);
    if (sum <= 0) return;
    if (cw >= ch) {
      const rowW = sum / ch;
      let ry = cy;
      for (const e of r) {
        const rh = e.area / rowW;
        rects.push({ item: e.item, x: cx, y: ry, w: rowW, h: rh });
        ry += rh;
      }
      cx += rowW;
      cw -= rowW;
    } else {
      const rowH = sum / cw;
      let rx = cx;
      for (const e of r) {
        const rw = e.area / rowH;
        rects.push({ item: e.item, x: rx, y: cy, w: rw, h: rowH });
        rx += rw;
      }
      cy += rowH;
      ch -= rowH;
    }
  };

  for (const entry of scaled) {
    const shortSide = Math.min(cw, ch);
    const nextRow = [...row, entry];
    if (row.length === 0 || worstAspect(nextRow, shortSide) <= worstAspect(row, shortSide)) {
      row = nextRow;
    } else {
      layoutRow(row);
      row = [entry];
    }
  }
  if (row.length > 0) {
    layoutRow(row);
  }

  return rects;
}

export function TreemapCanvas({
  items,
  selectedId,
  onSelect,
  onDrillDown,
  onHoverPath,
  onContextMenuItem,
}: TreemapCanvasProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [hovered, setHovered] = useState<LayoutRect | null>(null);
  const [pointer, setPointer] = useState({ x: 0, y: 0 });

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setSize({
          width: Math.floor(entry.contentRect.width),
          height: Math.floor(entry.contentRect.height),
        });
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const rects = useMemo(
    () => squarify(items, 2, 2, Math.max(0, size.width - 4), Math.max(0, size.height - 4)),
    [items, size.width, size.height]
  );

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || size.width <= 0 || size.height <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(size.width * dpr);
    canvas.height = Math.floor(size.height * dpr);

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, size.width, size.height);
    ctx.fillStyle = "#0b0c0e";
    ctx.fillRect(0, 0, size.width, size.height);

    for (const r of rects) {
      const gap = 1;
      const rx = r.x + gap;
      const ry = r.y + gap;
      const rw = Math.max(0, r.w - gap * 2);
      const rh = Math.max(0, r.h - gap * 2);
      if (rw < 1 || rh < 1) continue;

      const isSelected = selectedId !== null && r.item.id === selectedId;
      const isHovered = hovered?.item === r.item;

      ctx.fillStyle = CATEGORY_COLORS[r.item.category] ?? "#17181b";
      ctx.fillRect(rx, ry, rw, rh);

      if (isHovered || isSelected) {
        ctx.fillStyle = isSelected
          ? "rgba(0, 102, 255, 0.22)"
          : "rgba(255, 255, 255, 0.07)";
        ctx.fillRect(rx, ry, rw, rh);
      }

      ctx.strokeStyle = isSelected
        ? "#47b3d9"
        : isHovered
        ? "rgba(255, 255, 255, 0.36)"
        : "rgba(255, 255, 255, 0.09)";
      ctx.lineWidth = isSelected ? 1.5 : 1;
      ctx.strokeRect(rx + 0.5, ry + 0.5, Math.max(0, rw - 1), Math.max(0, rh - 1));

      if (rw >= 64 && rh >= 26) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(rx + 4, ry + 3, rw - 8, rh - 6);
        ctx.clip();

        ctx.fillStyle = "#f4f5f7";
        ctx.font = "500 11px Inter, sans-serif";
        ctx.fillText(r.item.name, rx + 6, ry + 15);

        if (rh >= 40) {
          ctx.fillStyle = "#989da6";
          ctx.font = "400 10px Inter, sans-serif";
          ctx.fillText(formatBytes(r.item.allocated_size), rx + 6, ry + 30);
        }
        ctx.restore();
      }
    }
  }, [rects, size.width, size.height, selectedId, hovered]);

  const hitTest = (clientX: number, clientY: number): LayoutRect | null => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const box = canvas.getBoundingClientRect();
    const px = clientX - box.left;
    const py = clientY - box.top;
    return rects.find((r) => px >= r.x && px <= r.x + r.w && py >= r.y && py <= r.y + r.h) ?? null;
  };

  return (
    <div ref={containerRef} className="relative w-full h-full bg-[#0b0c0e] overflow-hidden">
      <canvas
        ref={canvasRef}
        className="block w-full h-full cursor-pointer"
        onMouseMove={(e) => {
          const hit = hitTest(e.clientX, e.clientY);
          setHovered(hit);
          setPointer({ x: e.clientX, y: e.clientY });
          onHoverPath?.(hit && hit.item.full_path ? hit.item.full_path : null);
        }}
        onMouseLeave={() => {
          setHovered(null);
          onHoverPath?.(null);
        }}
        onClick={(e) => {
          const hit = hitTest(e.clientX, e.clientY);
          if (hit) onSelect(hit.item);
        }}
        onDoubleClick={(e) => {
          const hit = hitTest(e.clientX, e.clientY);
          if (hit && hit.item.is_dir && hit.item.id !== null) {
            onDrillDown(hit.item.id);
          }
        }}
        onContextMenu={(e) => {
          e.preventDefault();
          const hit = hitTest(e.clientX, e.clientY);
          if (hit && !hit.item.is_aggregate_other && hit.item.full_path) {
            onSelect(hit.item);
            onContextMenuItem?.(hit.item, e.clientX, e.clientY);
          }
        }}
      />

      {hovered && (
        <div
          className="fixed z-50 pointer-events-none px-2.5 py-1.5 rounded-lg glass-popover text-[11px] max-w-[260px]"
          style={{
            left: Math.min(window.innerWidth - 270, pointer.x + 12),
            top: Math.min(window.innerHeight - 80, pointer.y + 12),
          }}
        >
          <div className="font-medium text-[#f4f5f7] truncate">{hovered.item.name}</div>
          <div className="text-[#989da6] tabular">
            {formatBytes(hovered.item.allocated_size)} ({hovered.item.percent_of_parent.toFixed(1)}%)
          </div>
          {hovered.item.hidden_allocated_size > 0 && (
            <div className="text-[#fbbf24] tabular">
              Oculto: {formatBytes(hovered.item.hidden_allocated_size)}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
