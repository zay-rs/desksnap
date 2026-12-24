import { useLayoutEffect, useRef, useState } from "react";
import { appName, stateLabel } from "../lib/format";
import type { MonitorInfo, Rect, WindowEntry } from "../lib/tauri";

const MAX_HEIGHT = 280;
/** Rand um die Monitore in Bildschirm-Pixeln. */
const PADDING = 6;

interface Props {
  monitors: MonitorInfo[];
  windows: WindowEntry[];
  highlightedId: number | null;
  onHighlight: (id: number | null) => void;
}

/** Maßstabsgetreue Vorschau. Gezeichnet wird in Bildschirm-Pixeln, damit Schrift immer lesbar bleibt. */
export function MonitorMap({ monitors, windows, highlightedId, onHighlight }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);

  useLayoutEffect(() => {
    const element = container.current!;
    const measure = () => setWidth(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const bounds = union(monitors);
  const scale = Math.max(
    0,
    Math.min((width - 2 * PADDING) / bounds.width, (MAX_HEIGHT - 2 * PADDING) / bounds.height),
  );
  const project = (rect: Rect): Rect => ({
    x: (rect.x - bounds.x) * scale + PADDING,
    y: (rect.y - bounds.y) * scale + PADDING,
    width: rect.width * scale,
    height: rect.height * scale,
  });

  return (
    <div ref={container} className="flex flex-col items-center gap-2">
      {scale > 0 && (
        <svg
          role="img"
          aria-label={`Vorschau mit ${monitors.length} Monitoren und ${windows.length} Fenstern`}
          width={bounds.width * scale + 2 * PADDING}
          height={bounds.height * scale + 2 * PADDING}
        >
          {monitors.map((monitor) => (
            <rect
              key={monitor.name}
              {...project(monitor)}
              rx={6}
              className="fill-base stroke-white/35"
              strokeWidth={2}
            />
          ))}
          {paintOrder(windows, highlightedId).map((window) => (
            <WindowShape
              key={window.id}
              window={window}
              area={project(visibleRect(window, monitors))}
              highlighted={window.id === highlightedId}
              onHighlight={onHighlight}
            />
          ))}
        </svg>
      )}
      <ul className="flex flex-wrap justify-center gap-x-6 text-xs text-muted">
        {[...monitors]
          .sort((a, b) => a.x - b.x || a.y - b.y)
          .map((monitor) => (
            <li key={monitor.name}>
              {monitor.width} × {monitor.height}
              {monitor.isPrimary && " (Hauptmonitor)"}
            </li>
          ))}
      </ul>
    </div>
  );
}

interface WindowShapeProps {
  window: WindowEntry;
  area: Rect;
  highlighted: boolean;
  onHighlight: (id: number | null) => void;
}

function WindowShape({ window, area, highlighted, onHighlight }: WindowShapeProps) {
  const name = appName(window.processName);
  const { x, y, width, height } = window.rect;
  const state = stateLabel(window);
  const fill = highlighted
    ? "fill-[#17506c] stroke-accent"
    : window.isMinimized
      ? "fill-base/60 stroke-white/40"
      : "fill-[#2f4653] stroke-[#7fb4cf]";
  return (
    <g
      data-window-id={window.id}
      onPointerEnter={() => onHighlight(window.id)}
      onPointerLeave={() => onHighlight(null)}
    >
      <title>
        {`${name}${state ? ` (${state.toLowerCase()})` : ""}\n${window.title}\n${width} × ${height} bei ${x}, ${y}`}
      </title>
      <rect
        {...area}
        rx={3}
        className={fill}
        strokeWidth={highlighted ? 2 : 1}
        strokeDasharray={window.isMinimized ? "4 3" : undefined}
      />
      {area.width > 28 && area.height > 16 && (
        <foreignObject {...area} className="pointer-events-none">
          <div className="truncate px-1.5 py-0.5 text-[11px] leading-4">{name}</div>
        </foreignObject>
      )}
    </g>
  );
}

/** SVG malt der Reihe nach: Minimierte zuerst, dann von hinten nach vorne, Hervorgehobenes zuletzt. */
function paintOrder(windows: WindowEntry[], highlightedId: number | null) {
  const layer = (window: WindowEntry) =>
    window.id === highlightedId ? 2 : window.isMinimized ? 0 : 1;
  return [...windows].reverse().sort((a, b) => layer(a) - layer(b));
}

/** Maximierte Fenster ragen technisch einige Pixel über ihren Monitor hinaus. */
function visibleRect({ rect, isMaximized, isMinimized }: WindowEntry, monitors: MonitorInfo[]): Rect {
  if (!isMaximized || isMinimized) return rect;
  const centerX = rect.x + rect.width / 2;
  const centerY = rect.y + rect.height / 2;
  const monitor = monitors.find(
    (m) =>
      centerX >= m.x && centerX < m.x + m.width && centerY >= m.y && centerY < m.y + m.height,
  );
  if (!monitor) return rect;
  const x = Math.max(rect.x, monitor.x);
  const y = Math.max(rect.y, monitor.y);
  return {
    x,
    y,
    width: Math.min(rect.x + rect.width, monitor.x + monitor.width) - x,
    height: Math.min(rect.y + rect.height, monitor.y + monitor.height) - y,
  };
}

function union(rects: Rect[]): Rect {
  const x = Math.min(...rects.map((r) => r.x));
  const y = Math.min(...rects.map((r) => r.y));
  return {
    x,
    y,
    width: Math.max(...rects.map((r) => r.x + r.width)) - x,
    height: Math.max(...rects.map((r) => r.y + r.height)) - y,
  };
}
