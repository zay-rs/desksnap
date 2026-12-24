import { MonitorCog } from "lucide-react";

export default function App() {
  return (
    <main className="flex h-screen flex-col items-center justify-center gap-3 bg-neutral-900 text-neutral-100">
      <MonitorCog className="size-10 text-sky-400" aria-hidden />
      <h1 className="text-xl font-semibold">DeskSnap</h1>
    </main>
  );
}
