import { CircleCheck, CircleX, TriangleAlert, X } from "lucide-react";
import type { ReactNode } from "react";

const TONES = {
  ok: { icon: CircleCheck, box: "border-ok/30 bg-ok/10", color: "text-ok" },
  warn: { icon: TriangleAlert, box: "border-warn/30 bg-warn/10", color: "text-warn" },
  error: { icon: CircleX, box: "border-error/35 bg-error/12", color: "text-error" },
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
      className={`flex items-start gap-3 rounded-xl border px-3.5 py-2.5 text-sm shadow-[inset_0_1px_0_rgba(255,255,255,0.12)] ${box}`}
    >
      <Icon className={`mt-0.5 size-4 shrink-0 ${color}`} aria-hidden />
      <div className="min-w-0 flex-1 select-text">{children}</div>
      <button
        type="button"
        onClick={onDismiss}
        aria-label="Hinweis schließen"
        className="icon-button p-0.5"
      >
        <X className="size-4" aria-hidden />
      </button>
    </div>
  );
}
