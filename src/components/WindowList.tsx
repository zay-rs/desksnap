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
    <ul className="flex flex-col gap-1.5">
      {windows.map((window) => {
        const name = appName(window.processName);
        const state = stateLabel(window);
        const outcome = outcomes?.find((o) => o.windowId === window.id);
        return (
          <li
            key={window.id}
            onPointerEnter={() => onHighlight(window.id)}
            onPointerLeave={() => onHighlight(null)}
            className={`glass-inset flex items-center gap-3 rounded-xl px-3.5 py-2.5 transition-colors duration-150 ${
              window.id === highlightedId ? "border-accent/40 bg-accent/10" : ""
            }`}
          >
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline gap-2 text-sm">
                <span className="shrink-0 font-medium" title={window.exePath}>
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
              className="icon-button shrink-0 p-1.5"
            >
              <X className="size-4" aria-hidden />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
