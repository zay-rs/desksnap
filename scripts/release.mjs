// Baut die veröffentlichbare App samt Installer nach src-tauri/target/publish.
//
// Rust schreibt für Fehlermeldungen Quellpfade in die Exe, auch die der Abhängigkeiten im
// Benutzerordner. Sie werden hier ersetzt, damit kein Benutzername im Installer landet.
// Das eigene Zielverzeichnis erlaubt den Build auch, während DeskSnap aus target/release läuft.
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const cargoHome = process.env.CARGO_HOME ?? join(homedir(), ".cargo");

// Passen mehrere Regeln, gewinnt die letzte.
const remaps = [
  [homedir(), "~"],
  [cargoHome, "cargo"],
  [root, "desksnap"],
];

const { status, error } = spawnSync("npx tauri build", {
  cwd: root,
  shell: true,
  stdio: "inherit",
  env: {
    ...process.env,
    CARGO_TARGET_DIR: join(root, "src-tauri", "target", "publish"),
    CARGO_ENCODED_RUSTFLAGS: remaps
      .map(([from, to]) => `--remap-path-prefix=${from}=${to}`)
      .join("\x1f"),
  },
});
if (error) throw error;
process.exit(status ?? 1);
