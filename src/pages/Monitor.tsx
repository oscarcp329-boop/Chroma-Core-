import { useEffect, useRef, useState } from "react";
import { Activity, Thermometer, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import type { EffectParams, MonitorSettings } from "../lib/types";
import { DEFAULT_STOPS, EffectEditor } from "../components/EffectEditor";
import { Badge, Card, Empty, Field, PageHeader, SectionTitle, Toggle } from "../components/ui";
import { css } from "../lib/color";

function Spark({ values }: { values: number[] }) {
  if (values.length < 2) return <div className="h-10" />;
  const min = Math.min(...values), max = Math.max(...values), span = max - min || 1;
  const pts = values.map((v, i) => `${(i / (values.length - 1)) * 100},${38 - ((v - min) / span) * 34}`).join(" ");
  return (
    <svg viewBox="0 0 100 40" preserveAspectRatio="none" className="h-10 w-full">
      <defs><linearGradient id="sg" x1="0" x2="1"><stop offset="0" stopColor="#7C3AED" /><stop offset="1" stopColor="#3B82F6" /></linearGradient></defs>
      <polyline points={pts} fill="none" stroke="url(#sg)" strokeWidth="1.8" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

export function Monitor() {
  const { metrics, plugins, devices, lighting, effects, run, go } = useApp();
  const installed = plugins.find((p) => p.id === "com.chromacore.hwmonitor")?.installed;
  const tempSync = plugins.find((p) => p.id === "com.chromacore.tempsync")?.installed;
  const hist = useRef(new Map<string, number[]>());
  const [, force] = useState(0);
  useEffect(() => {
    for (const m of metrics) {
      if (m.value === null) continue;
      const h = hist.current.get(m.id) ?? [];
      h.push(m.value);
      if (h.length > 60) h.shift();
      hist.current.set(m.id, h);
    }
    force((x) => x + 1);
  }, [metrics]);

  const [ms, setMs] = useState<MonitorSettings | null>(null);
  useEffect(() => { void api.monitorSettings().then(setMs); }, []);
  const metricEffect = effects.find((e) => e.id === "metric");
  const [params, setParams] = useState<EffectParams | null>(null);
  useEffect(() => {
    if (metricEffect && !params) setParams({ ...metricEffect.defaults, metric: { metric: metrics.find((m) => m.id === "cpu.temp" && m.value !== null) ? "cpu.temp" : metrics.find((m) => m.value !== null && m.id.endsWith("temp"))?.id ?? "gpu.temp", stops: DEFAULT_STOPS() } });
  }, [metricEffect]); // eslint-disable-line
  const [targets, setTargets] = useState<string[]>([]);
  const full = devices.filter((d) => d.compatibility === "full");
  const rules = full.filter((d) => { const a = lighting.devices[d.key]; return a?.type === "effect" && a.spec.kind === "metric"; });
  const syncRule = lighting.globalSync?.kind === "metric";

  if (!installed) return (
    <div><PageHeader title="Hardware Monitor" />
      <Card><Empty icon={<Activity size={26} />} title="Hardware Monitor plugin is not installed" text="Install it from the Plugin Store to read CPU/GPU temperatures and loads." action={<button className="btn-primary" onClick={() => go("plugins")}>Open Plugin Store</button>} /></Card></div>
  );

  return (
    <div>
      <PageHeader title="Hardware Monitor" subtitle="Real sensor readings only. Missing sources are shown as unavailable with the reason." />
      <div className="grid grid-cols-3 gap-4">
        {metrics.map((m) => (
          <Card key={m.id} className="p-4 animate-fade-up">
            <div className="flex items-center justify-between"><span className="label">{m.label}</span>{m.value !== null ? <Badge tone="green">live</Badge> : <Badge>unavailable</Badge>}</div>
            {m.value !== null ? (
              <>
                <div className="mt-2 font-display text-3xl font-semibold text-white">{m.value.toFixed(m.unit === "%" ? 0 : 1)}<span className="ml-1 text-base text-zinc-500">{m.unit}</span></div>
                <Spark values={hist.current.get(m.id) ?? []} />
                <div className="text-[11px] text-zinc-500">Source: {m.source}</div>
              </>
            ) : (
              <p className="mt-3 text-xs leading-relaxed text-zinc-500">{m.note}</p>
            )}
          </Card>
        ))}
      </div>

      <div className="mt-6 grid grid-cols-[1fr_380px] gap-5">
        <Card className="p-5">
          <SectionTitle title="Sensor → colour rules" subtitle="Map a sensor to colours with your own thresholds and assign it to devices." right={<Thermometer size={16} className="text-zinc-600" />} />
          {!tempSync || !metricEffect || !params ? (
            <div className="text-sm text-zinc-500">Requires the Temperature Sync plugin. <button className="text-violet-300 hover:underline" onClick={() => go("plugins")}>Install</button></div>
          ) : (
            <div className="grid grid-cols-2 gap-6">
              <EffectEditor effect={metricEffect} params={params} onChange={setParams} metrics={metrics} />
              <div>
                <div className="label mb-2">Targets</div>
                <div className="space-y-1.5">
                  <label className="flex items-center gap-2 text-sm text-zinc-300"><input type="checkbox" checked={targets.includes("__sync")} onChange={(e) => setTargets(e.target.checked ? [...targets, "__sync"] : targets.filter((t) => t !== "__sync"))} /> Global Sync (all devices)</label>
                  {full.map((d) => (
                    <label key={d.key} className="flex items-center gap-2 text-sm text-zinc-300"><input type="checkbox" checked={targets.includes(d.key)} onChange={(e) => setTargets(e.target.checked ? [...targets, d.key] : targets.filter((t) => t !== d.key))} /> {d.name}</label>
                  ))}
                  {full.length === 0 && <p className="text-xs text-zinc-500">No devices with Direct mode connected.</p>}
                </div>
                <div className="mt-3 flex gap-1.5">
                  {params.metric?.stops.map((s, i) => <span key={i} className="h-2 flex-1 rounded-full" style={{ background: css(s.color) }} />)}
                </div>
                <button className="btn-primary mt-4 w-full" disabled={targets.length === 0} onClick={() => run(async () => {
                  const spec = { kind: "metric", params };
                  for (const t of targets) t === "__sync" ? await api.setGlobalSync(spec) : await api.setAssignment(t, { type: "effect", spec });
                }, "Sensor rule applied")}>Apply rule</button>
              </div>
            </div>
          )}
          {(rules.length > 0 || syncRule) && (
            <div className="mt-5 border-t border-ink-700 pt-4">
              <div className="label mb-2">Active rules</div>
              {syncRule && <RuleRow name="Global Sync" metric={lighting.globalSync!.params.metric?.metric} onRemove={() => run(() => api.setGlobalSync(null), "Rule removed")} />}
              {rules.map((d) => { const a = lighting.devices[d.key]; return <RuleRow key={d.key} name={d.name} metric={a?.type === "effect" ? a.spec.params.metric?.metric : undefined} onRemove={() => run(() => api.setAssignment(d.key, null), "Rule removed")} />; })}
            </div>
          )}
        </Card>

        <Card className="h-fit p-5">
          <SectionTitle title="Sensor sources" />
          <ul className="mb-4 space-y-1 text-xs text-zinc-500">
            <li>• CPU / RAM usage — sysinfo (always on)</li>
            <li>• NVIDIA GPU — NVML from the NVIDIA driver</li>
            <li>• CPU temperature on Windows — LibreHardwareMonitor</li>
            <li>• FPS — not integrated yet (PresentMon planned)</li>
          </ul>
          {ms && (
            <div className="space-y-4">
              <div className="flex items-center justify-between text-sm"><span className="text-zinc-300">LibreHardwareMonitor source</span><Toggle checked={ms.lhmEnabled} onChange={(v) => setMs({ ...ms, lhmEnabled: v })} /></div>
              <Field label="LHM web server URL" hint="LibreHardwareMonitor → Options → Remote Web Server → Run. Only localhost URLs are accepted.">
                <input className="input font-mono text-xs" value={ms.lhmUrl} onChange={(e) => setMs({ ...ms, lhmUrl: e.target.value })} />
              </Field>
              <Field label="Polling interval (ms)"><input type="number" className="input" min={500} max={10000} step={250} value={ms.intervalMs} onChange={(e) => setMs({ ...ms, intervalMs: Number(e.target.value) })} /></Field>
              <button className="btn-ghost w-full" onClick={async () => { const r = await run(() => api.setMonitorSettings(ms), "Monitor settings saved"); if (r) setMs(r); }}>Save</button>
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}

function RuleRow({ name, metric, onRemove }: { name: string; metric?: string; onRemove: () => void }) {
  return (
    <div className="flex items-center justify-between rounded-lg px-2 py-1.5 text-sm hover:bg-ink-800">
      <span className="text-zinc-200">{name}</span>
      <span className="font-mono text-xs text-zinc-500">{metric}</span>
      <button className="text-zinc-500 hover:text-red-400" onClick={onRemove}><Trash2 size={14} /></button>
    </div>
  );
}
