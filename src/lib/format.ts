import type { WindowEntry } from "./tauri";

const dateFormat = new Intl.DateTimeFormat("de-DE", { dateStyle: "medium", timeStyle: "short" });

export const formatDate = (timestamp: number) => dateFormat.format(timestamp);

export function appName(processName: string) {
  const name = processName.replace(/\.exe$/i, "");
  return name.charAt(0).toUpperCase() + name.slice(1);
}

export const countLabel = (count: number, one: string, many: string) =>
  `${count} ${count === 1 ? one : many}`;

export function stateLabel({ isMinimized, isMaximized }: WindowEntry) {
  if (isMinimized) return "Minimiert";
  return isMaximized ? "Maximiert" : null;
}
