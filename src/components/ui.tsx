import { useEffect, type ReactNode } from "react";
import { X } from "lucide-react";

export function Card({ children, className = "", onClick }: { children: ReactNode; className?: string; onClick?: () => void }) {
  return (
    <div onClick={onClick} className={`card ${onClick ? "card-hover cursor-pointer" : ""} ${className}`}>
      {children}
    </div>
  );
}

export function SectionTitle({ title, subtitle, right }: { title: string; subtitle?: string; right?: ReactNode }) {
  return (
    <div className="mb-3 flex items-end justify-between gap-3">
      <div>
        <h3 className="text-sm font-semibold text-zinc-100">{title}</h3>
        {subtitle && <p className="mt-0.5 text-xs text-zinc-500">{subtitle}</p>}
      </div>
      {right}
    </div>
  );
}

export function PageHeader({ title, subtitle, right }: { title: string; subtitle?: string; right?: ReactNode }) {
  return (
    <div className="mb-6 flex items-start justify-between gap-4 animate-fade-up">
      <div>
        <h1 className="page-title">{title}</h1>
        {subtitle && <p className="mt-1 text-sm text-zinc-500">{subtitle}</p>}
      </div>
      <div className="flex items-center gap-2">{right}</div>
    </div>
  );
}

const tones = {
  violet: "border-violet-500/30 bg-violet-500/10 text-violet-300",
  blue: "border-azure-500/30 bg-azure-500/10 text-azure-400",
  green: "border-emerald-500/30 bg-emerald-500/10 text-emerald-300",
  amber: "border-amber-500/30 bg-amber-500/10 text-amber-300",
  red: "border-red-500/30 bg-red-500/10 text-red-300",
  zinc: "border-ink-600 bg-ink-750 text-zinc-400",
};
export function Badge({ tone = "zinc", children }: { tone?: keyof typeof tones; children: ReactNode }) {
  return <span className={`chip ${tones[tone]}`}>{children}</span>;
}

export function Toggle({ checked, onChange, disabled }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-6 w-11 shrink-0 rounded-full transition-colors duration-200 disabled:opacity-40 ${checked ? "bg-gradient-to-r from-violet-600 to-azure-600" : "bg-ink-600"}`}
    >
      <span className={`absolute left-0 top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform duration-200 ${checked ? "translate-x-[22px]" : "translate-x-0.5"}`} />
    </button>
  );
}

export function Slider({ label, value, onChange, min = 0, max = 100, step = 1, unit = "", disabled }: {
  label: string; value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number; unit?: string; disabled?: boolean;
}) {
  const pct = ((value - min) / (max - min || 1)) * 100;
  return (
    <label className={`block ${disabled ? "opacity-40" : ""}`}>
      <div className="mb-1.5 flex items-center justify-between">
        <span className="label">{label}</span>
        <span className="font-mono text-xs text-zinc-300">{Math.round(value * 10) / 10}{unit}</span>
      </div>
      <input
        type="range"
        className="slider w-full"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
        style={{ background: `linear-gradient(90deg,#7C3AED 0%,#2563EB ${pct}%,#1E1E28 ${pct}%)` }}
      />
    </label>
  );
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <label className="block">
      <div className="label mb-1.5">{label}</div>
      {children}
      {hint && <p className="mt-1 text-[11px] text-zinc-500">{hint}</p>}
    </label>
  );
}

export function Select<V extends string>({ value, onChange, options, disabled }: {
  value: V; onChange: (v: V) => void; options: { value: V; label: string }[]; disabled?: boolean;
}) {
  return (
    <select className="input appearance-none pr-8" value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as V)}>
      {options.map((o) => (
        <option key={o.value} value={o.value} className="bg-ink-900">
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Tabs<V extends string>({ value, onChange, tabs }: { value: V; onChange: (v: V) => void; tabs: { value: V; label: string; disabled?: boolean }[] }) {
  return (
    <div className="inline-flex rounded-xl border border-ink-600/70 bg-ink-900 p-1">
      {tabs.map((t) => (
        <button
          key={t.value}
          disabled={t.disabled}
          onClick={() => onChange(t.value)}
          className={`h-7 rounded-lg px-3 text-xs font-medium transition disabled:opacity-30 ${
            value === t.value ? "bg-gradient-to-r from-violet-600/90 to-azure-600/90 text-white shadow" : "text-zinc-400 hover:text-zinc-100"
          }`}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}

export function Modal({ open, onClose, title, children, footer, wide }: {
  open: boolean; onClose: () => void; title: string; children: ReactNode; footer?: ReactNode; wide?: boolean;
}) {
  useEffect(() => {
    if (!open) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [open, onClose]);
  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm animate-fade-up" onMouseDown={onClose}>
      <div className={`card w-full ${wide ? "max-w-3xl" : "max-w-lg"} max-h-[86vh] flex flex-col`} onMouseDown={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between border-b border-ink-700/70 px-5 py-4">
          <h2 className="font-display text-base font-semibold text-white">{title}</h2>
          <button className="rounded-lg p-1 text-zinc-500 hover:bg-ink-700 hover:text-white" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>
        <div className="overflow-y-auto px-5 py-4">{children}</div>
        {footer && <div className="flex justify-end gap-2 border-t border-ink-700/70 px-5 py-3">{footer}</div>}
      </div>
    </div>
  );
}

export function Empty({ icon, title, text, action }: { icon: ReactNode; title: string; text: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center px-6 py-14 text-center">
      <div className="mb-4 rounded-2xl border border-ink-600/70 bg-ink-800 p-4 text-violet-400">{icon}</div>
      <h3 className="font-display text-base font-semibold text-white">{title}</h3>
      <p className="mt-1 max-w-md text-sm text-zinc-500">{text}</p>
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

export function Stat({ label, value, sub, icon }: { label: string; value: ReactNode; sub?: ReactNode; icon?: ReactNode }) {
  return (
    <Card className="p-4">
      <div className="flex items-center justify-between">
        <span className="label">{label}</span>
        <span className="text-zinc-600">{icon}</span>
      </div>
      <div className="mt-2 font-display text-2xl font-semibold text-white">{value}</div>
      {sub && <div className="mt-0.5 text-xs text-zinc-500">{sub}</div>}
    </Card>
  );
}
