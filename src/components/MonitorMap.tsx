import { useLayoutEffect, useRef, useState } from "react";
import { appName, stateLabel } from "../lib/format";
import type { MonitorInfo, Rect, WindowEntry } from "../lib/tauri";

const MAX_HEIGHT = 280;
/** Rand um die Monitore in Bildschirm-Pixeln. */
const PADDING = 6;
/** Kleinere Überstände auf einen Nachbarmonitor werden nicht gezeichnet (Desktop-Pixel). */
const MIN_PART_SIZE = 16;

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
    <div ref={container} className="flex flex-col items-center gap-3">
      {scale > 0 && (
        <svg
          role="img"
          aria-label={`Vorschau mit ${monitors.length} Monitoren und ${windows.length} Fenstern`}
          width={bounds.width * scale + 2 * PADDING}
          height={bounds.height * scale + 2 * PADDING}
        >
          <defs>
            <Gradient id="glass-screen" from="rgb(120 170 230 / 0.16)" to="rgb(120 170 230 / 0.03)" />
            <Gradient id="glass-window" from="rgb(110 205 255 / 0.5)" to="rgb(70 150 225 / 0.2)" />
            <Gradient id="glass-active" from="rgb(150 222 255 / 0.8)" to="rgb(70 175 245 / 0.5)" />
          </defs>
          {monitors.map((monitor) => (
            <rect
              key={monitor.name}
              {...project(monitor)}
              rx={8}
              fill="url(#glass-screen)"
              className="stroke-white/40"
              strokeWidth={1.5}
            />
          ))}
          {paintOrder(windows, highlightedId).map((window) => (
            <WindowShape
              key={window.id}
              window={window}
              parts={visibleParts(window, monitors).map(project)}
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
  parts: Rect[];
  highlighted: boolean;
  onHighlight: (id: number | null) => void;
}

function Gradient({ id, from, to }: { id: string; from: string; to: string }) {
  return (
    <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor={from} />
      <stop offset="1" stopColor={to} />
    </linearGradient>
  );
}

function WindowShape({ window, parts, highlighted, onHighlight }: WindowShapeProps) {
  const name = appName(window.processName);
  const { x, y, width, height } = window.rect;
  const label = parts[0];
  const state = stateLabel(window);
  const look = highlighted
    ? { fill: "url(#glass-active)", stroke: "stroke-white" }
    : window.isMinimized
      ? { fill: "rgb(255 255 255 / 0.05)", stroke: "stroke-white/45" }
      : { fill: "url(#glass-window)", stroke: "stroke-[#8fd6ff]" };
  return (
    <g
      data-window-id={window.id}
      className={highlighted ? "drop-shadow-[0_0_10px_rgba(92,200,255,0.75)]" : undefined}
      onPointerEnter={() => onHighlight(window.id)}
      onPointerLeave={() => onHighlight(null)}
    >
      <title>
        {`${name}${state ? ` (${state.toLowerCase()})` : ""}\n${window.title}\n${width} × ${height} bei ${x}, ${y}`}
      </title>
      {parts.map((part, i) => (
        <g key={i}>
          {/* Deckend, damit verdeckte Fenster und ihre Namen nicht durchscheinen. */}
          <rect {...part} rx={5} fill="rgb(14 24 37)" />
          <rect
            {...part}
            rx={5}
            fill={look.fill}
            className={look.stroke}
            strokeWidth={highlighted ? 1.5 : 1}
            strokeDasharray={window.isMinimized ? "4 3" : undefined}
          />
        </g>
      ))}
      {label && label.width > 28 && label.height > 16 && (
        <foreignObject {...label} className="pointer-events-none">
          <div className="truncate px-2 py-1 text-[11px] leading-4 font-semibold text-white [text-shadow:0_1px_2px_rgb(0_0_0/0.7)]">{name}</div>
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

/**
 * Schneidet ein Fenster auf die Monitore zu, größter Teil zuerst. Ein Fenster über zwei
 * Monitoren ergibt zwei Teile; schmale Streifen durch unsichtbare Ränder entfallen.
 */
function visibleParts({ rect, visibleRect }: WindowEntry, monitors: MonitorInfo[]): Rect[] {
  const parts = monitors
    .map((monitor) => intersect(visibleRect ?? rect, monitor))
    .filter((part) => part.width > 0 && part.height > 0)
    .sort((a, b) => b.width * b.height - a.width * a.height);
  return parts.filter(
    (part, i) => i === 0 || (part.width >= MIN_PART_SIZE && part.height >= MIN_PART_SIZE),
  );
}

function intersect(a: Rect, b: Rect): Rect {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  return {
    x,
    y,
    width: Math.min(a.x + a.width, b.x + b.width) - x,
    height: Math.min(a.y + a.height, b.y + b.height) - y,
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
