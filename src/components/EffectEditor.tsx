import { Plus, Trash2 } from "lucide-react";
import type { Direction, EffectParams, EffectView, Metric, Rgb } from "../lib/types";
import { ColorSwatch } from "./ColorPicker";
import { Field, Select, Slider } from "./ui";

const DIRS: { value: Direction; label: string }[] = [
  { value: "right", label: "→ Right" }, { value: "left", label: "← Left" }, { value: "up", label: "↑ Up" },
  { value: "down", label: "↓ Down" }, { value: "outward", label: "◎ Outward" }, { value: "inward", label: "◉ Inward" },
];

export const DEFAULT_STOPS = (): { value: number; color: Rgb }[] => [
  { value: 40, color: { r: 37, g: 99, b: 235 } },
  { value: 65, color: { r: 255, g: 214, b: 0 } },
  { value: 85, color: { r: 255, g: 23, b: 68 } },
];

/** Edits every parameter the selected effect actually uses. */
export function EffectEditor({ effect, params, onChange, metrics }: {
  effect: EffectView; params: EffectParams; onChange: (p: EffectParams) => void; metrics: Metric[];
}) {
  const uses = (k: string) => effect.uses.includes(k);
  const set = <K extends keyof EffectParams>(k: K, v: EffectParams[K]) => onChange({ ...params, [k]: v });
  const setColor = (i: number, c: Rgb) => set("colors", params.colors.map((x, j) => (j === i ? c : x)));
  const metric = params.metric ?? { metric: metrics.find((m) => m.value !== null)?.id ?? "cpu.temp", stops: DEFAULT_STOPS() };

  return (
    <div className="space-y-5">
      {uses("colors") && (
        <div>
          <div className="label mb-2">Colours</div>
          <div className="flex flex-wrap items-center gap-2">
            {params.colors.map((c, i) => (
              <ColorSwatch
                key={i}
                value={c}
                onChange={(nc) => setColor(i, nc)}
                onRemove={params.colors.length > 1 ? () => set("colors", params.colors.filter((_, j) => j !== i)) : undefined}
              />
            ))}
            {params.colors.length < 8 && (
              <button
                className="flex h-9 w-9 items-center justify-center rounded-xl border border-dashed border-ink-500 text-zinc-500 hover:border-violet-500 hover:text-violet-300"
                onClick={() => set("colors", [...params.colors, params.colors[params.colors.length - 1] ?? { r: 255, g: 255, b: 255 }])}
                title="Add colour"
              >
                <Plus size={16} />
              </button>
            )}
          </div>
        </div>
      )}

      {effect.id === "metric" && (
        <div className="space-y-3 rounded-xl border border-ink-700 bg-ink-900/60 p-3">
          <Field label="Sensor">
            <Select
              value={metric.metric}
              onChange={(v) => set("metric", { ...metric, metric: v })}
              options={metrics.filter((m) => m.id !== "fps").map((m) => ({ value: m.id, label: `${m.label}${m.value === null ? " (unavailable)" : ` — ${m.value.toFixed(0)} ${m.unit}`}` }))}
            />
          </Field>
          <div className="label">Thresholds</div>
          {metric.stops.map((s, i) => (
            <div key={i} className="flex items-center gap-2">
              <ColorSwatch value={s.color} onChange={(c) => set("metric", { ...metric, stops: metric.stops.map((x, j) => (j === i ? { ...x, color: c } : x)) })} />
              <input
                type="number"
                className="input w-28 font-mono"
                value={s.value}
                onChange={(e) => set("metric", { ...metric, stops: metric.stops.map((x, j) => (j === i ? { ...x, value: Number(e.target.value) } : x)) })}
              />
              <span className="text-xs text-zinc-500">{metrics.find((m) => m.id === metric.metric)?.unit}</span>
              {metric.stops.length > 1 && (
                <button className="ml-auto text-zinc-500 hover:text-red-400" onClick={() => set("metric", { ...metric, stops: metric.stops.filter((_, j) => j !== i) })}>
                  <Trash2 size={14} />
                </button>
              )}
            </div>
          ))}
          {metric.stops.length < 8 && (
            <button className="btn-ghost btn-sm" onClick={() => set("metric", { ...metric, stops: [...metric.stops, { value: (metric.stops.at(-1)?.value ?? 50) + 10, color: { r: 255, g: 255, b: 255 } }] })}>
              <Plus size={13} /> Add threshold
            </button>
          )}
        </div>
      )}

      <div className="grid grid-cols-2 gap-x-5 gap-y-4">
        {uses("speed") && <Slider label="Speed" value={params.speed} onChange={(v) => set("speed", v)} />}
        {uses("intensity") && <Slider label={effect.category === "audio" ? "Sensitivity" : "Intensity"} value={params.intensity} onChange={(v) => set("intensity", v)} />}
        {uses("size") && <Slider label="Size" value={params.size} onChange={(v) => set("size", v)} />}
        {uses("brightness") && <Slider label="Brightness" value={params.brightness} unit="%" onChange={(v) => set("brightness", v)} />}
        {uses("saturation") && <Slider label="Saturation" value={params.saturation} unit="%" onChange={(v) => set("saturation", v)} />}
        {uses("transition") && <Slider label="Transition" value={params.transitionMs} min={0} max={3000} step={50} unit=" ms" onChange={(v) => set("transitionMs", v)} />}
      </div>

      {uses("direction") && (
        <div>
          <div className="label mb-2">Direction</div>
          <div className="flex flex-wrap gap-1.5">
            {DIRS.map((d) => (
              <button
                key={d.value}
                onClick={() => set("direction", d.value)}
                className={`h-8 rounded-lg border px-3 text-xs transition ${params.direction === d.value ? "border-violet-500 bg-violet-500/15 text-violet-200" : "border-ink-600 bg-ink-800 text-zinc-400 hover:text-white"}`}
              >
                {d.label}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
