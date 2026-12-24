import { useEffect, useRef, useState } from "react";
import { getAutostart, setAutostart } from "../lib/tauri";

export function SettingsDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  /** `null`, solange der Zustand noch nicht gelesen wurde. */
  const [autostart, setAutostartState] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    dialog.current!.showModal();
    getAutostart().then(setAutostartState, (e) => setError(String(e)));
  }, []);

  async function toggle() {
    setError(null);
    try {
      await setAutostart(!autostart);
      setAutostartState(!autostart);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <dialog
      ref={dialog}
      onClose={onClose}
      aria-labelledby="settings-heading"
      className="m-auto w-md rounded-lg border border-line bg-card p-6 text-ink shadow-2xl backdrop:bg-black/50"
    >
      <h2 id="settings-heading" className="font-display text-xl font-semibold">
        Einstellungen
      </h2>
      <div className="mt-5 flex items-center justify-between gap-6">
        <div>
          <p id="autostart-label" className="text-sm">
            Mit Windows starten
          </p>
          <p id="autostart-hint" className="text-xs text-muted">
            DeskSnap startet minimiert im Infobereich der Taskleiste.
          </p>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={autostart ?? false}
          aria-labelledby="autostart-label"
          aria-describedby="autostart-hint"
          disabled={autostart === null}
          onClick={toggle}
          className={`flex h-5 w-10 shrink-0 items-center rounded-full border px-0.75 transition-colors disabled:opacity-40 ${
            autostart ? "justify-end border-accent bg-accent" : "border-muted bg-base"
          }`}
        >
          <span className={`size-3 rounded-full ${autostart ? "bg-on-accent" : "bg-muted"}`} />
        </button>
      </div>
      {error && (
        <p role="alert" className="mt-3 text-xs text-error">
          {error}
        </p>
      )}
      <div className="mt-6 flex justify-end">
        <button
          type="button"
          onClick={() => dialog.current!.close()}
          className="rounded border border-line bg-card-hover px-6 py-1.5 text-sm hover:bg-white/15"
        >
          Schließen
        </button>
      </div>
    </dialog>
  );
}
