import { useEffect, useState } from "react";
import { InfoBar } from "./components/InfoBar";
import { ProfileDetail } from "./components/ProfileDetail";
import { Sidebar } from "./components/Sidebar";
import { countLabel } from "./lib/format";
import * as api from "./lib/tauri";

interface RestoreResult {
  profileId: string;
  outcomes: api.RestoreOutcome[];
}

export default function App() {
  /** `null`, solange die Profile noch nicht gelesen wurden. */
  const [profiles, setProfiles] = useState<api.Profile[] | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [minimizeOthers, setMinimizeOthers] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const [result, setResult] = useState<RestoreResult | null>(null);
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
  }, []);

  function select(id: string | null) {
    setSelectedId(id);
    setError(null);
  }

  async function save(name: string) {
    const profile = await api.saveProfile(name);
    setProfiles((current) => [...(current ?? []), profile]);
    select(profile.id);
  }

  async function restore(profileId: string) {
    setRestoring(true);
    setResult(null);
    setError(null);
    try {
      const outcomes = await api.restoreProfile(profileId, minimizeOthers);
      setResult({ profileId, outcomes });
      // Die geladenen Fenster können DeskSnap samt Hinweisen verdecken.
      if (outcomes.some((o) => o.message)) await api.requestAttention();
    } catch (e) {
      setError(String(e));
    } finally {
      setRestoring(false);
    }
  }

  async function remove(profileId: string) {
    try {
      await api.deleteProfile(profileId);
      const remaining = (profiles ?? []).filter((profile) => profile.id !== profileId);
      setProfiles((current) => (current ?? []).filter((profile) => profile.id !== profileId));
      select(remaining[0]?.id ?? null);
    } catch (e) {
      setError(String(e));
    }
  }

  async function removeWindow(profileId: string, windowId: number) {
    try {
      const updated = await api.removeWindow(profileId, windowId);
      setProfiles((current) =>
        (current ?? []).map((profile) => (profile.id === profileId ? updated : profile)),
      );
    } catch (e) {
      setError(String(e));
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
            minimizeOthers={minimizeOthers}
            onMinimizeOthersChange={setMinimizeOthers}
            onRestore={() => restore(selected.id)}
            onDelete={() => remove(selected.id)}
            onRemoveWindow={(windowId) => removeWindow(selected.id, windowId)}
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
