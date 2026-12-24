// Typisierte Aufrufe des Rust-Backends. Die Typen entsprechen src-tauri/src/models.rs.
import { invoke } from "@tauri-apps/api/core";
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

export const listProfiles = () => invoke<Profile[]>("list_profiles");

export const saveProfile = (name: string) => invoke<Profile>("save_profile", { name });

export const deleteProfile = (profileId: string) => invoke<void>("delete_profile", { profileId });

export const removeWindow = (profileId: string, windowId: number) =>
  invoke<Profile>("remove_window", { profileId, windowId });

export const restoreProfile = (profileId: string, minimizeOthers: boolean) =>
  invoke<RestoreOutcome[]>("restore_profile", { profileId, minimizeOthers });

/** Lässt das Taskleistensymbol blinken, falls DeskSnap nicht im Vordergrund ist. */
export const requestAttention = () =>
  getCurrentWindow().requestUserAttention(UserAttentionType.Informational);
