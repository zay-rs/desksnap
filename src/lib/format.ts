import type { WindowEntry } from "./tauri";

const dateFormat = new Intl.DateTimeFormat("de-DE", { dateStyle: "medium", timeStyle: "short" });

const timeFormat = new Intl.DateTimeFormat("de-DE", { timeStyle: "medium" });

export const formatTime = (timestamp: number) => timeFormat.format(timestamp);

export const formatDate = (timestamp: number) => dateFormat.format(timestamp);

/** Prozesse, deren Name nicht der App entspricht. */
const APP_NAMES: Record<string, string> = {
  "steamwebhelper.exe": "Steam",
};

export function appName(processName: string) {
  const known = APP_NAMES[processName.toLowerCase()];
  if (known) return known;
  const name = processName.replace(/\.exe$/i, "");
  return name.charAt(0).toUpperCase() + name.slice(1);
}

export const countLabel = (count: number, one: string, many: string) =>
  `${count} ${count === 1 ? one : many}`;

export function stateLabel({ isMinimized, isMaximized }: WindowEntry) {
  if (isMinimized) return "Minimiert";
  return isMaximized ? "Maximiert" : null;
}
