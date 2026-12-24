// Typisierte Aufrufe des Rust-Backends. Die Typen entsprechen src-tauri/src/models.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, UserAttentionType } from "@tauri-apps/api/window";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface MonitorInfo extends Rect {
  name: string;
  isPrimary: boolean;
}

export interface WindowEntry {
  id: number;
  title: string;
  exePath: string;
  processName: string;
  appId?: string;
  rect: Rect;
  /** Ohne unsichtbare Fensterränder. Fehlt bei minimierten Fenstern und älteren Profilen. */
  visibleRect?: Rect;
  restoreRect: Rect;
  isMaximized: boolean;
  isMinimized: boolean;
}

export interface Profile {
  id: string;
  name: string;
  /** Unix-Zeit in Millisekunden. */
  createdAt: number;
  /** Globales Tastenkürzel, z. B. `Ctrl+Alt+1`. */
  shortcut?: string;
  minimizeOthers: boolean;
  monitors: MonitorInfo[];
  /** Von vorne nach hinten. */
  windows: WindowEntry[];
}

export type RestoreStatus = "moved" | "launched" | "missing" | "failed";

export interface RestoreOutcome {
  windowId: number;
  title: string;
  processName: string;
  status: RestoreStatus;
  message: string | null;
}

export interface RestoreFinished {
  profileId: string;
  outcomes: RestoreOutcome[];
  error: string | null;
}

export const listProfiles = () => invoke<Profile[]>("list_profiles");

export const saveProfile = (name: string) => invoke<Profile>("save_profile", { name });

export const deleteProfile = (profileId: string) => invoke<void>("delete_profile", { profileId });

export const removeWindow = (profileId: string, windowId: number) =>
  invoke<Profile>("remove_window", { profileId, windowId });

export const setMinimizeOthers = (profileId: string, value: boolean) =>
  invoke<Profile>("set_minimize_others", { profileId, value });

/** Schlägt nur fehl, wenn schon ein Profil geladen wird. Das Ergebnis meldet `onRestoreFinished`. */
export const restoreProfile = (profileId: string) =>
  invoke<void>("restore_profile", { profileId });

/** Auch Tray und Tastenkürzel lösen diese Ereignisse aus. */
export const onRestoreStarted = (handler: (profileId: string) => void) =>
  listen<string>("restore-started", (event) => handler(event.payload));

export const onRestoreFinished = (handler: (result: RestoreFinished) => void) =>
  listen<RestoreFinished>("restore-finished", (event) => handler(event.payload));

/** Der Tastendruck ist im Backend angekommen, noch bevor das Profil geladen wird. */
export const onShortcutPressed = (handler: (profileId: string) => void) =>
  listen<{ profileId: string }>("shortcut-pressed", (event) => handler(event.payload.profileId));

/** `null` entfernt das Kürzel. */
export const setShortcut = (profileId: string, shortcut: string | null) =>
  invoke<Profile>("set_shortcut", { profileId, shortcut });

/** Schaltet alle Kürzel ab, solange ein neues aufgenommen wird. */
export const pauseShortcuts = (paused: boolean) => invoke<void>("pause_shortcuts", { paused });

/** IDs der Profile, deren Kürzel eine andere App belegt. */
export const shortcutConflicts = () => invoke<string[]>("shortcut_conflicts");

export const getAutostart = () => invoke<boolean>("get_autostart");

export const setAutostart = (enabled: boolean) => invoke<void>("set_autostart", { enabled });

/** Lässt das Taskleistensymbol blinken, falls DeskSnap nicht im Vordergrund ist. */
export const requestAttention = () =>
  getCurrentWindow().requestUserAttention(UserAttentionType.Informational);
