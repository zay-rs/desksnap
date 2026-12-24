import { CircleCheck, CircleX, TriangleAlert, X } from "lucide-react";
import type { ReactNode } from "react";

const TONES = {
  ok: { icon: CircleCheck, box: "bg-ok-bg", color: "text-ok" },
  warn: { icon: TriangleAlert, box: "bg-warn-bg", color: "text-warn" },
  error: { icon: CircleX, box: "bg-error-bg", color: "text-error" },
};

interface Props {
  tone: keyof typeof TONES;
  children: ReactNode;
  onDismiss: () => void;
}

export function InfoBar({ tone, children, onDismiss }: Props) {
  const { icon: Icon, box, color } = TONES[tone];
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className={`flex items-start gap-3 rounded-md border border-black/30 px-3 py-2.5 text-sm ${box}`}
    >
      <Icon className={`mt-0.5 size-4 shrink-0 ${color}`} aria-hidden />
      <div className="min-w-0 flex-1 select-text">{children}</div>
      <button
        type="button"
        onClick={onDismiss}
        aria-label="Hinweis schließen"
        className="rounded p-0.5 text-muted hover:bg-white/10 hover:text-ink"
      >
        <X className="size-4" aria-hidden />
      </button>
    </div>
  );
}
