import { useEffect, useState } from "react";
import { InfoBar } from "./components/InfoBar";
import { ProfileDetail } from "./components/ProfileDetail";
import { Sidebar } from "./components/Sidebar";
import { countLabel } from "./lib/format";
import * as api from "./lib/tauri";

export default function App() {
  /** `null`, solange die Profile noch nicht gelesen wurden. */
  const [profiles, setProfiles] = useState<api.Profile[] | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  /** `null`, solange der Zustand der Kürzel unbekannt ist. */
  const [conflicts, setConflicts] = useState<string[] | null>(null);
  /** Zeitpunkt des letzten Tastendrucks je Profil. */
  const [presses, setPresses] = useState<Record<string, number>>({});
  const [restoring, setRestoring] = useState(false);
  const [result, setResult] = useState<api.RestoreFinished | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selected = profiles?.find((profile) => profile.id === selectedId);
  const outcomes = result && result.profileId === selectedId ? result.outcomes : undefined;

  useEffect(() => {
    api.listProfiles().then(
      (loaded) => {
        setProfiles(loaded);
        setSelectedId(loaded[0]?.id ?? null);
      },
      (e) => setError(String(e)),
    );
    void refreshConflicts();

    const listeners = [
      api.onShortcutPressed((profileId) =>
        setPresses((current) => ({ ...current, [profileId]: Date.now() })),
      ),
      api.onRestoreStarted((profileId) => {
        setRestoring(true);
        setResult(null);
        setError(null);
        setSelectedId(profileId);
      }),
      api.onRestoreFinished((finished) => {
        setRestoring(false);
        if (finished.error) setError(finished.error);
        else setResult(finished);
        // Die geladenen Fenster können DeskSnap samt Hinweisen verdecken.
        if (finished.outcomes.some((o) => o.message)) void api.requestAttention();
      }),
    ];
    return () => listeners.forEach((listener) => void listener.then((unlisten) => unlisten()));
  }, []);

  async function refreshConflicts() {
    setConflicts(await api.shortcutConflicts().catch(() => null));
  }

  function replace(updated: api.Profile) {
    setProfiles((current) =>
      (current ?? []).map((profile) => (profile.id === updated.id ? updated : profile)),
    );
  }

  /** Führt eine Änderung aus und zeigt einen Fehler oben in der Detailansicht. */
  async function run(action: () => Promise<void>) {
    try {
      await action();
    } catch (e) {
      setError(String(e));
    }
  }

  function select(id: string | null) {
    setSelectedId(id);
    setError(null);
  }

  async function save(name: string) {
    const profile = await api.saveProfile(name);
    setProfiles((current) => [...(current ?? []), profile]);
    select(profile.id);
  }

  const remove = (profileId: string) =>
    run(async () => {
      await api.deleteProfile(profileId);
      const remaining = (profiles ?? []).filter((profile) => profile.id !== profileId);
      setProfiles((current) => (current ?? []).filter((profile) => profile.id !== profileId));
      select(remaining[0]?.id ?? null);
    });

  async function setShortcut(profileId: string, shortcut: string | null) {
    try {
      replace(await api.setShortcut(profileId, shortcut));
    } finally {
      await refreshConflicts();
    }
  }

  const notice = error ? (
    <InfoBar tone="error" onDismiss={() => setError(null)}>
      {error}
    </InfoBar>
  ) : (
    outcomes && <RestoreSummary outcomes={outcomes} onDismiss={() => setResult(null)} />
  );

  return (
    <div className="flex h-screen bg-base font-sans text-ink">
      <Sidebar
        profiles={profiles ?? []}
        selectedId={selectedId}
        onSelect={select}
        onSave={save}
      />
      <main className="flex min-w-0 flex-1 flex-col overflow-hidden rounded-tl-lg border-t border-l border-black/30 bg-layer">
        {selected ? (
          <ProfileDetail
            key={selected.id}
            profile={selected}
            notice={notice}
            outcomes={outcomes}
            restoring={restoring}
            shortcutActive={conflicts && !conflicts.includes(selected.id)}
            shortcutPressedAt={presses[selected.id]}
            onShortcutChange={(shortcut) => setShortcut(selected.id, shortcut)}
            onMinimizeOthersChange={(value) =>
              run(async () => replace(await api.setMinimizeOthers(selected.id, value)))
            }
            onRestore={() => run(() => api.restoreProfile(selected.id))}
            onDelete={() => remove(selected.id)}
            onRemoveWindow={(windowId) =>
              run(async () => replace(await api.removeWindow(selected.id, windowId)))
            }
          />
        ) : (
          <div className="flex flex-1 flex-col gap-4 p-6">
            {notice}
            {profiles && (
              <div className="m-auto max-w-sm text-center">
                <h1 className="font-display text-xl font-semibold">Noch kein Profil gespeichert</h1>
                <p className="mt-2 text-sm text-muted">
                  Ordne deine Fenster so an, wie du sie brauchst, und klicke links auf „Aktuellen
                  Desktop speichern“.
                </p>
              </div>
            )}
          </div>
        )}
      </main>
    </div>
  );
}

function RestoreSummary({ outcomes, onDismiss }: { outcomes: api.RestoreOutcome[]; onDismiss: () => void }) {
  const problems = outcomes.filter((outcome) => outcome.message).length;
  if (problems === 0) {
    return (
      <InfoBar tone="ok" onDismiss={onDismiss}>
        Profil geladen: {countLabel(outcomes.length, "Fenster", "Fenster")} an der gespeicherten
        Position.
      </InfoBar>
    );
  }
  return (
    <InfoBar tone="warn" onDismiss={onDismiss}>
      {outcomes.length - problems} von {outcomes.length} Fenstern wiederhergestellt. Die Hinweise
      stehen unten bei den Apps.
    </InfoBar>
  );
}
