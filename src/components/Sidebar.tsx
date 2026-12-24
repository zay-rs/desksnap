import { LoaderCircle, Plus, Settings } from "lucide-react";
import { type FormEvent, useState } from "react";
import { countLabel } from "../lib/format";
import type { Profile } from "../lib/tauri";
import { SettingsDialog } from "./SettingsDialog";

interface Props {
  profiles: Profile[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  /** Schlägt mit einer Meldung fehl, die direkt am Eingabefeld erscheint. */
  onSave: (name: string) => Promise<void>;
}

export function Sidebar({ profiles, selectedId, onSelect, onSave }: Props) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  return (
    <aside className="flex w-72 shrink-0 flex-col gap-3 p-3">
      <SaveForm onSave={onSave} />
      <nav aria-label="Gespeicherte Profile" className="min-h-0 flex-1 overflow-y-auto">
        <ul className="flex flex-col gap-1">
          {profiles.map((profile) => {
            const selected = profile.id === selectedId;
            return (
              <li key={profile.id}>
                <button
                  type="button"
                  aria-current={selected || undefined}
                  onClick={() => onSelect(profile.id)}
                  className={`relative w-full rounded-md px-3 py-2 text-left hover:bg-card-hover focus-visible:-outline-offset-2 ${
                    selected ? "bg-card" : ""
                  }`}
                >
                  {selected && (
                    <span className="absolute inset-y-0 left-0 my-auto h-4 w-0.75 rounded-full bg-accent" />
                  )}
                  <span className="block truncate text-sm">{profile.name}</span>
                  <span className="block text-xs text-muted">
                    {countLabel(profile.windows.length, "Fenster", "Fenster")},{" "}
                    {countLabel(profile.monitors.length, "Monitor", "Monitore")}
                    {profile.shortcut && `, ${profile.shortcut}`}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </nav>
      <button
        type="button"
        onClick={() => setSettingsOpen(true)}
        className="flex items-center gap-2 rounded-md px-3 py-2 text-sm hover:bg-card-hover"
      >
        <Settings className="size-4 text-muted" aria-hidden />
        Einstellungen
      </button>
      {settingsOpen && <SettingsDialog onClose={() => setSettingsOpen(false)} />}
    </aside>
  );
}

function SaveForm({ onSave }: Pick<Props, "onSave">) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  function close() {
    setOpen(false);
    setName("");
    setError(null);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave(name);
      close();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  if (!open) {
    return (
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex items-center gap-2 rounded-md border border-line bg-card px-3 py-2 text-sm hover:bg-card-hover"
      >
        <Plus className="size-4 shrink-0 text-accent" aria-hidden />
        Aktuellen Desktop speichern
      </button>
    );
  }

  return (
    <form
      onSubmit={submit}
      onKeyDown={(event) => event.key === "Escape" && !saving && close()}
      className="flex flex-col gap-2 rounded-md border border-line bg-card p-3"
    >
      <label htmlFor="profile-name" className="text-xs text-muted">
        Name des Profils
      </label>
      <input
        id="profile-name"
        autoFocus
        autoComplete="off"
        maxLength={80}
        value={name}
        onChange={(event) => setName(event.target.value)}
        aria-invalid={error !== null}
        aria-describedby={error ? "profile-name-error" : undefined}
        placeholder="z. B. Arbeit"
        className="rounded border border-line border-b-muted bg-base px-2.5 py-1.5 text-sm outline-none select-text placeholder:text-muted/70 focus:border-b-accent"
      />
      {error && (
        <p id="profile-name-error" role="alert" className="text-xs text-error">
          {error}
        </p>
      )}
      <div className="flex gap-2">
        <button
          type="submit"
          disabled={saving || !name.trim()}
          className="flex flex-1 items-center justify-center gap-2 rounded bg-accent px-3 py-1.5 text-sm text-on-accent hover:bg-accent-hover disabled:bg-white/15 disabled:text-white/40"
        >
          {saving && <LoaderCircle className="size-4 animate-spin" aria-hidden />}
          Speichern
        </button>
        <button
          type="button"
          onClick={close}
          disabled={saving}
          className="flex-1 rounded border border-line px-3 py-1.5 text-sm hover:bg-card-hover"
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
