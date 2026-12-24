import { CircleCheck, Keyboard, TriangleAlert, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { formatTime } from "../lib/format";
import { blockedCharacter, isModifier, keyName, modifierNames } from "../lib/shortcut";
import { pauseShortcuts } from "../lib/tauri";

interface Props {
  shortcut: string | undefined;
  /** Bei Windows registriert. `false`: belegt, `null`: noch unbekannt. */
  active: boolean | null;
  /** Letzter Tastendruck, der im Backend angekommen ist. */
  pressedAt: number | undefined;
  disabled: boolean;
  /** Schlägt mit einer Meldung fehl, wenn das Kürzel nicht verfügbar ist. */
  onChange: (shortcut: string | null) => Promise<void>;
}

export function ShortcutField({ shortcut, active, pressedAt, disabled, onChange }: Props) {
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState<string[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  /** Synchron zu `recording`, weil Tastendruck und Fokusverlust direkt aufeinander folgen können. */
  const isRecording = useRef(false);
  const pressed = useRef(new Set<number>());

  // Beim Profilwechsel mitten in der Aufnahme die Kürzel wieder einschalten.
  useEffect(
    () => () => {
      if (isRecording.current) void pauseShortcuts(false);
      isRecording.current = false;
    },
    [],
  );

  async function start() {
    isRecording.current = true;
    pressed.current.clear();
    setHeld([]);
    setMessage(null);
    setRecording(true);
    await pauseShortcuts(true);
  }

  async function stop() {
    if (!isRecording.current) return;
    isRecording.current = false;
    setRecording(false);
    await pauseShortcuts(false);
  }

  async function assign(value: string | null, note: string | null = null) {
    try {
      await onChange(value);
      setMessage(note);
    } catch (e) {
      setMessage(String(e));
    }
  }

  async function submit(event: KeyboardEvent) {
    const key = keyName(event);
    const modifiers = modifierNames(event);
    if (!key || event.metaKey) {
      setMessage("Möglich sind Buchstaben, Ziffern und F-Tasten");
      return;
    }
    if (modifiers.length < 2) {
      setMessage("Bitte mindestens zwei der Tasten Ctrl, Alt und Shift dazu halten");
      return;
    }
    const blocked = blockedCharacter(event);
    await stop();
    await assign(
      [...modifiers, key].join("+"),
      blocked && `Solange DeskSnap läuft, lässt sich „${blocked}“ nicht mehr mit AltGr tippen`,
    );
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!isRecording.current) return;
    if (event.key === "Tab") return;
    event.preventDefault();
    if (event.key === "Escape") {
      setMessage(null);
      void stop();
      return;
    }
    setHeld(modifierNames(event));
    if (isModifier(event) || event.repeat) return;
    pressed.current.add(event.keyCode);
    void submit(event);
  }

  function onKeyUp(event: KeyboardEvent) {
    if (!isRecording.current) return;
    event.preventDefault();
    setHeld(modifierNames(event));
    // Belegt eine andere App das Kürzel, kommt nur das Loslassen der Taste an. Der
    // Versuch führt dann zur passenden Meldung.
    const swallowed = !pressed.current.has(event.keyCode) && keyName(event) !== null;
    if (swallowed && modifierNames(event).length >= 2) void submit(event);
  }

  const warning =
    message ?? (shortcut && active === false ? `${shortcut} ist gerade von einer anderen App belegt` : null);

  return (
    <div className="mt-2 text-xs">
      <div className="flex items-center gap-1">
        <button
          type="button"
          disabled={disabled}
          onClick={() => !recording && start()}
          onKeyDown={onKeyDown}
          onKeyUp={onKeyUp}
          onBlur={stop}
          title="Tastenkürzel zum Laden dieses Profils ändern"
          className={`flex items-center gap-2 rounded border px-2 py-1 disabled:opacity-40 ${
            recording ? "border-accent bg-base" : "border-line bg-card hover:bg-card-hover"
          }`}
        >
          <Keyboard className="size-3.5 text-muted" aria-hidden />
          {recording
            ? held.length > 0
              ? `${held.join("+")}+…`
              : "Neue Tasten drücken, Esc bricht ab"
            : (shortcut ?? "Tastenkürzel festlegen")}
        </button>
        {shortcut && !recording && (
          <button
            type="button"
            disabled={disabled}
            onClick={() => assign(null)}
            aria-label="Tastenkürzel entfernen"
            title="Tastenkürzel entfernen"
            className="rounded p-1 text-muted hover:bg-white/10 hover:text-ink disabled:opacity-40"
          >
            <X className="size-3.5" aria-hidden />
          </button>
        )}
      </div>
      {shortcut && active && !recording && (
        <p role="status" className="mt-1.5 flex items-center gap-1.5 text-muted">
          <CircleCheck className="size-3 shrink-0 text-ok" aria-hidden />
          {pressedAt
            ? `Registriert, zuletzt ausgelöst um ${formatTime(pressedAt)}`
            : "Registriert, seit dem Start noch nicht ausgelöst"}
        </p>
      )}
      {recording && (
        <p className="mt-1.5 text-muted">Während der Eingabe lädt kein Kürzel ein Profil.</p>
      )}
      {warning && (
        <p role="status" className="mt-1.5 flex items-start gap-1.5 text-warn">
          <TriangleAlert className="mt-0.5 size-3 shrink-0" aria-hidden />
          {warning}
        </p>
      )}
    </div>
  );
}
