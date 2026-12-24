import { CircleCheck, TriangleAlert, X } from "lucide-react";
import { appName, stateLabel } from "../lib/format";
import type { RestoreOutcome, WindowEntry } from "../lib/tauri";

interface Props {
  windows: WindowEntry[];
  outcomes: RestoreOutcome[] | undefined;
  highlightedId: number | null;
  disabled: boolean;
  onHighlight: (id: number | null) => void;
  onRemove: (id: number) => void;
}

export function WindowList(props: Props) {
  const { windows, outcomes, highlightedId, disabled, onHighlight, onRemove } = props;
  return (
    <ul className="flex flex-col gap-1">
      {windows.map((window) => {
        const name = appName(window.processName);
        const state = stateLabel(window);
        const outcome = outcomes?.find((o) => o.windowId === window.id);
        return (
          <li
            key={window.id}
            onPointerEnter={() => onHighlight(window.id)}
            onPointerLeave={() => onHighlight(null)}
            className={`flex items-center gap-3 rounded-md border border-black/20 px-3 py-2 ${
              window.id === highlightedId ? "bg-card-hover" : "bg-card"
            }`}
          >
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline gap-2 text-sm">
                <span className="shrink-0" title={window.exePath}>
                  {name}
                </span>
                <span className="truncate text-xs text-muted" title={window.title}>
                  {window.title}
                </span>
              </div>
              {outcome?.message && (
                <p className="mt-0.5 flex items-start gap-1.5 text-xs text-warn">
                  <TriangleAlert className="mt-0.5 size-3 shrink-0" aria-hidden />
                  {outcome.message}
                </p>
              )}
            </div>
            {state && <span className="shrink-0 text-xs text-muted">{state}</span>}
            {outcome && !outcome.message && (
              <span className="flex shrink-0 items-center gap-1 text-xs text-ok">
                <CircleCheck className="size-3.5" aria-hidden />
                {outcome.status === "launched" ? "Gestartet" : "Positioniert"}
              </span>
            )}
            <button
              type="button"
              disabled={disabled}
              onClick={() => onRemove(window.id)}
              aria-label={`${name} aus dem Profil entfernen`}
              title="Aus dem Profil entfernen"
              className="shrink-0 rounded p-1.5 text-muted hover:bg-white/10 hover:text-ink disabled:opacity-40"
            >
              <X className="size-4" aria-hidden />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
