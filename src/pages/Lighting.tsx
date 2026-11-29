import { useEffect, useMemo, useState } from "react";
import { Lock, Zap } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import type { EffectCategory, EffectParams, EffectView } from "../lib/types";
import { EffectEditor } from "../components/EffectEditor";
import { EffectPreview } from "../components/LedStrip";
import { Badge, Card, Field, PageHeader, SectionTitle, Select, Tabs } from "../components/ui";

const CATS: { value: EffectCategory | "all"; label: string }[] = [
  { value: "all", label: "All" }, { value: "basic", label: "Basic" }, { value: "advanced", label: "Advanced" },
  { value: "audio", label: "Audio" }, { value: "sensor", label: "Sensors" }, { value: "screen", label: "Ambient" }, { value: "plugin", label: "Plugins" },
];
const keyOf = (e: EffectView) => `${e.id}|${e.pluginId ?? ""}`;

export function Lighting() {
  const { effects, lighting, devices, metrics, plugins, run, go } = useApp();
  const [cat, setCat] = useState<EffectCategory | "all">("all");
  const sync = lighting.globalSync;
  const [selKey, setSelKey] = useState<string>(sync ? `${sync.kind}|${sync.params.plugin ?? ""}` : "rainbow|");
  const sel = effects.find((e) => keyOf(e) === selKey) ?? effects[0];
  const [params, setParams] = useState<EffectParams | null>(null);
  useEffect(() => {
    if (!sel) return;
    if (sync && `${sync.kind}|${sync.params.plugin ?? ""}` === keyOf(sel)) setParams(sync.params);
    else setParams(sel.defaults);
  }, [selKey, sel?.id]); // eslint-disable-line
  const [target, setTarget] = useState<string>("__sync");
  const shown = useMemo(() => effects.filter((e) => cat === "all" || e.category === cat), [effects, cat]);
  const fullDevices = devices.filter((d) => d.compatibility === "full");
  const synced = devices.filter((d) => d.compatibility !== "notControllable" && !lighting.syncExcluded.includes(d.key));
  const pluginName = (id: string | null) => plugins.find((p) => p.id === id)?.name ?? id;

  if (!sel || !params) return null;
  const spec = { kind: sel.id, params };
  const apply = () =>
    target === "__sync"
      ? run(() => api.setGlobalSync(spec), `Global Sync: ${sel.name}`)
      : run(() => api.setAssignment(target, { type: "effect", spec }), `${sel.name} applied`);

  return (
    <div>
      <PageHeader
        title="Lighting & Effects"
        subtitle="Every preview is rendered live by the same engine that drives your hardware."
        right={sync && <button className="btn-ghost" onClick={() => run(() => api.setGlobalSync(null), "Global Sync off")}>Stop Global Sync</button>}
      />
      <div className="grid grid-cols-[1fr_420px] gap-5">
        <div>
          <div className="mb-4"><Tabs value={cat} onChange={setCat} tabs={CATS} /></div>
          <div className="grid grid-cols-2 gap-3 xl:grid-cols-3">
            {shown.map((e) => {
              const active = keyOf(e) === selKey;
              const running = sync && sync.kind === e.id && (sync.params.plugin ?? null) === (e.pluginId ?? null);
              return (
                <Card key={keyOf(e)} onClick={() => setSelKey(keyOf(e))} className={`p-3.5 ${active ? "!border-violet-500/60 shadow-glow" : ""}`}>
                  <div className="mb-2 flex items-center justify-between gap-2">
                    <span className="truncate text-sm font-medium text-white">{e.name}</span>
                    {!e.available ? <Lock size={13} className="shrink-0 text-zinc-500" /> : running ? <Badge tone="violet">Sync</Badge> : null}
                  </div>
                  <EffectPreview spec={{ kind: e.id, params: e.defaults }} leds={28} className="h-2.5" id={`lib-${keyOf(e)}`} />
                  <p className="mt-2 line-clamp-2 text-xs text-zinc-500">{e.description}</p>
                </Card>
              );
            })}
          </div>
        </div>

        <Card className="sticky top-0 h-fit p-5">
          <SectionTitle title={sel.name} subtitle={sel.description} />
          <EffectPreview spec={spec} leds={48} className="h-5" id="lighting-editor" />
          {sel.requires && (
            <p className="mt-3 text-xs text-zinc-500">
              Needs live {sel.requires === "audio" ? "audio capture" : sel.requires === "screen" ? "screen sampling" : "sensor data"}. It stays dark when that source isn't available — no data is simulated.
            </p>
          )}
          {!sel.available ? (
            <div className="mt-5 rounded-xl border border-ink-600 bg-ink-800/60 p-4 text-sm">
              <div className="flex items-center gap-2 text-zinc-200"><Lock size={14} /> Requires the {pluginName(sel.requiredPlugin)}</div>
              <button className="btn-primary mt-3" onClick={() => go("plugins")}>Open Plugin Store</button>
            </div>
          ) : (
            <>
              <div className="mt-5"><EffectEditor effect={sel} params={params} onChange={setParams} metrics={metrics} /></div>
              <div className="mt-6 space-y-3 border-t border-ink-700 pt-5">
                <Field label="Apply to">
                  <Select
                    value={target}
                    onChange={setTarget}
                    options={[{ value: "__sync", label: `GLOBAL SYNC · ${synced.length} device(s)` }, ...fullDevices.map((d) => ({ value: d.key, label: d.name }))]}
                  />
                </Field>
                <button className="btn-primary w-full" onClick={apply} disabled={devices.length === 0 && target !== "__sync"}>
                  <Zap size={15} /> {target === "__sync" ? "Apply to Global Sync" : "Apply to device"}
                </button>
                {target === "__sync" && (
                  <p className="text-[11px] leading-relaxed text-zinc-500">
                    One effect and one clock across every device with Direct mode. Devices with onboard modes only get the closest hardware mode when one exists (Static, Breathing, Rainbow, Wave…); others are marked as not compatible.
                  </p>
                )}
              </div>
            </>
          )}
        </Card>
      </div>
    </div>
  );
}
