import { LoaderCircle, Play, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { formatDate } from "../lib/format";
import type { Profile, RestoreOutcome } from "../lib/tauri";
import { MonitorMap } from "./MonitorMap";
import { ShortcutField } from "./ShortcutField";
import { WindowList } from "./WindowList";

interface Props {
  profile: Profile;
  notice: ReactNode;
  outcomes: RestoreOutcome[] | undefined;
  /** Es wird gerade ein Profil geladen. */
  restoring: boolean;
  shortcutActive: boolean | null;
  shortcutPressedAt: number | undefined;
  onShortcutChange: (shortcut: string | null) => Promise<void>;
  onMinimizeOthersChange: (value: boolean) => void;
  onRestore: () => void;
  onDelete: () => void;
  onRemoveWindow: (windowId: number) => void;
}

export function ProfileDetail(props: Props) {
  const { profile, restoring } = props;
  const [highlightedId, setHighlightedId] = useState<number | null>(null);
  const empty = profile.windows.length === 0;

  return (
    <>
      <header className="flex items-start gap-4 px-6 pt-5 pb-4">
        <div className="min-w-0 flex-1">
          <h1 className="truncate font-display text-2xl font-semibold" title={profile.name}>
            {profile.name}
          </h1>
          <p className="text-xs text-muted">Gespeichert am {formatDate(profile.createdAt)}</p>
          <ShortcutField
            shortcut={profile.shortcut}
            active={props.shortcutActive}
            pressedAt={props.shortcutPressedAt}
            disabled={restoring}
            onChange={props.onShortcutChange}
          />
        </div>
        <DeleteButton disabled={restoring} onDelete={props.onDelete} />
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-6 pb-4">
        {props.notice}
        <section aria-label="Monitore" className="glass-inset rounded-2xl p-4">
          <MonitorMap
            monitors={profile.monitors}
            windows={profile.windows}
            highlightedId={highlightedId}
            onHighlight={setHighlightedId}
          />
        </section>
        <section aria-labelledby="apps-heading">
          <h2 id="apps-heading" className="mb-2 text-sm font-semibold">
            Apps in diesem Profil
          </h2>
          {empty ? (
            <p className="text-sm text-muted">
              Dieses Profil enthält keine Apps mehr. Du kannst es löschen und den Desktop neu
              speichern.
            </p>
          ) : (
            <WindowList
              windows={profile.windows}
              outcomes={props.outcomes}
              highlightedId={highlightedId}
              disabled={restoring}
              onHighlight={setHighlightedId}
              onRemove={props.onRemoveWindow}
            />
          )}
        </section>
      </div>

      <footer className="glass-inset mx-3 mb-3 flex items-center justify-between gap-4 rounded-2xl py-3 pr-3 pl-5">
        <label className="flex items-center gap-2.5 text-sm">
          <input
            type="checkbox"
            checked={profile.minimizeOthers}
            disabled={restoring}
            onChange={(event) => props.onMinimizeOthersChange(event.target.checked)}
            className="glass-checkbox"
          />
          Andere Fenster minimieren
        </label>
        <button
          type="button"
          disabled={restoring || empty}
          onClick={props.onRestore}
          className="accent-button glow flex min-w-56 items-center justify-center gap-2 px-6 py-3 font-semibold"
        >
          {restoring ? (
            <LoaderCircle className="size-5 animate-spin" aria-hidden />
          ) : (
            <Play className="size-5" aria-hidden />
          )}
          {restoring ? "Profil wird geladen …" : "Profil laden"}
        </button>
      </footer>
    </>
  );
}

function DeleteButton({ disabled, onDelete }: { disabled: boolean; onDelete: () => void }) {
  const [confirming, setConfirming] = useState(false);
  const base = "glass-button px-3.5 py-1.5 text-sm";

  if (!confirming) {
    return (
      <button
        type="button"
        disabled={disabled}
        onClick={() => setConfirming(true)}
        className={`${base} flex items-center gap-2`}
      >
        <Trash2 className="size-4" aria-hidden />
        Löschen
      </button>
    );
  }
  return (
    <div role="group" aria-label="Löschen bestätigen" className="flex items-center gap-2">
      <span className="text-sm text-muted">Endgültig löschen?</span>
      <button
        type="button"
        disabled={disabled}
        onClick={onDelete}
        className="rounded-xl border border-error/45 bg-error/15 px-3.5 py-1.5 text-sm text-error shadow-[inset_0_1px_0_rgba(255,255,255,0.12)] transition-colors duration-150 hover:border-error/80 hover:bg-error/25 active:bg-error/10 disabled:opacity-45"
      >
        Löschen
      </button>
      <button
        type="button"
        autoFocus
        onClick={() => setConfirming(false)}
        className={base}
      >
        Abbrechen
      </button>
    </div>
  );
}
