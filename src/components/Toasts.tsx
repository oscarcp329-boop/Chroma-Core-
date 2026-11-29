import { AlertTriangle, CheckCircle2, Info } from "lucide-react";
import { useApp } from "../lib/store";

export function Toasts() {
  const { toasts } = useApp();
  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-[60] flex w-96 flex-col gap-2">
      {toasts.map((t) => (
        <div key={t.id} className="card pointer-events-auto flex items-start gap-3 px-4 py-3 text-sm animate-fade-up">
          {t.kind === "ok" ? <CheckCircle2 size={17} className="mt-0.5 shrink-0 text-emerald-400" /> : t.kind === "error" ? <AlertTriangle size={17} className="mt-0.5 shrink-0 text-red-400" /> : <Info size={17} className="mt-0.5 shrink-0 text-azure-400" />}
          <span className="select-text text-zinc-200">{t.text}</span>
        </div>
      ))}
    </div>
  );
}
