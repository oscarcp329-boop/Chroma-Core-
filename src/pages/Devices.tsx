import { useEffect, useMemo, useState } from "react";
import { Cpu, History, Power, Save, Unplug } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import type { DeviceView, EffectParams, HardwareModeSettings, Mode, Rgb } from "../lib/types";
import { ConnectionCard } from "../components/ConnectionCard";
import { ColorPicker, ColorSwatch } from "../components/ColorPicker";
import { DeviceIcon } from "../components/DeviceIcon";
import { EffectEditor } from "../components/EffectEditor";
import { EffectPreview, LiveStrip } from "../components/LedStrip";
import { Badge, Card, Empty, Field, PageHeader, Select, Slider, Tabs, Toggle } from "../components/ui";
import { DRIVE_LABEL } from "./Dashboard";

const F = { SPEED: 1, LR: 2, UD: 4, HV: 8, BRIGHT: 16, PER_LED: 32, SPECIFIC: 64, RANDOM: 128, SAVE: 256 };
const has = (m: Mode, f: number) => (m.flags & f) !== 0;

export const COMPAT = {
  full: { tone: "green" as const, label: "Full control", text: "Direct mode: every effect, Global Sync and per-LED control." },
  hardwareModesOnly: { tone: "amber" as const, label: "Onboard modes only", text: "No Direct mode reported: only the device's own hardware effects can be selected." },
  notControllable: { tone: "red" as const, label: "Not controllable", text: "OpenRGB reports this device but exposes no modes or LEDs to control." },
};

const toPct = (v: number, a: number, b: number) => (a === b ? 50 : Math.round(((v - a) / (b - a)) * 100));

function DeviceList({ selected, onSelect }: { selected: string | null; onSelect: (k: string) => void }) {
  const { devices } = useApp();
  return (
    <div className="space-y-2">
      {devices.map((d) => (
        <Card key={d.key} onClick={() => onSelect(d.key)} className={`p-3.5 ${selected === d.key ? "!border-violet-500/60 shadow-glow" : ""}`}>
          <div className="flex items-start gap-3">
            <div className="rounded-xl border border-ink-600 bg-ink-800 p-2 text-violet-300"><DeviceIcon kind={d.kind} /></div>
            <div className="min-w-0 flex-1">
              <div className="truncate text-sm font-medium text-white">{d.name}</div>
              <div className="truncate text-xs text-zinc-500">{d.vendor || "Unknown vendor"} · {d.kindLabel} · {d.ledCount} LEDs</div>
              <div className="mt-2 flex flex-wrap gap-1.5">
                <Badge tone={COMPAT[d.compatibility].tone}>{COMPAT[d.compatibility].label}</Badge>
                {d.drive !== "unmanaged" && <Badge tone="violet">{DRIVE_LABEL[d.drive]}</Badge>}
              </div>
            </div>
          </div>
        </Card>
      ))}
    </div>
  );
}

function InfoRow({ k, v }: { k: string; v: string | number }) {
  return (
    <div className="flex justify-between gap-4 border-b border-ink-750 py-2 text-sm last:border-0">
      <span className="text-zinc-500">{k}</span>
      <span className="select-text truncate text-right font-mono text-xs text-zinc-200" title={String(v)}>{v === "" ? "—" : v}</span>
    </div>
  );
}

function ColorTab({ d }: { d: DeviceView }) {
  const { lighting, run } = useApp();
  const zones = d.controller.zones;
  const cur = lighting.devices[d.key];
  const init = cur?.type === "zoneColors" ? cur.colors : zones.map(() => ({ r: 124, g: 58, b: 237 }));
  const [cols, setCols] = useState<Rgb[]>(init);
  const [linked, setLinked] = useState(true);
  const [active, setActive] = useState(0);
  const setOne = (c: Rgb) => setCols(linked ? zones.map(() => c) : cols.map((x, i) => (i === active ? c : x)));
  return (
    <div className="grid grid-cols-2 gap-6">
      <ColorPicker value={cols[active] ?? cols[0]} onChange={setOne} />
      <div className="space-y-4">
        <div className="flex items-center justify-between">
          <span className="text-sm text-zinc-300">Same colour on every zone</span>
          <Toggle checked={linked} onChange={setLinked} />
        </div>
        <div className="space-y-2">
          {zones.map((z, i) => (
            <button key={i} onClick={() => setActive(i)} className={`flex w-full items-center gap-3 rounded-xl border p-2 text-left text-sm ${active === i ? "border-violet-500/60 bg-violet-500/10" : "border-ink-700 bg-ink-800/50"}`}>
              <span className="h-6 w-6 rounded-md border border-ink-500" style={{ background: `rgb(${cols[i].r},${cols[i].g},${cols[i].b})` }} />
              <span className="flex-1 text-zinc-200">{z.name}</span>
              <span className="text-xs text-zinc-500">{z.ledsCount} LEDs</span>
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <button className="btn-primary flex-1" onClick={() => run(() => api.setAssignment(d.key, { type: "zoneColors", colors: cols }), "Colour applied")}>Apply colour</button>
          <button className="btn-ghost" onClick={() => run(() => api.setAssignment(d.key, { type: "off" }), "LEDs off")}><Power size={15} /> Off</button>
        </div>
      </div>
    </div>
  );
}

function EffectTab({ d }: { d: DeviceView }) {
  const { effects, lighting, metrics, run, go } = useApp();
  const cur = lighting.devices[d.key];
  const usable = effects.filter((e) => e.available);
  const [kind, setKind] = useState(cur?.type === "effect" ? `${cur.spec.kind}|${cur.spec.params.plugin ?? ""}` : "rainbow|");
  const eff = usable.find((e) => `${e.id}|${e.pluginId ?? ""}` === kind) ?? usable[0];
  const [params, setParams] = useState<EffectParams | null>(cur?.type === "effect" ? cur.spec.params : null);
  useEffect(() => { if (eff && (!params || (params.plugin ?? null) !== (eff.pluginId ?? null))) setParams(eff.defaults); }, [eff]); // eslint-disable-line
  if (!eff || !params) return null;
  const spec = { kind: eff.id, params };
  const locked = effects.filter((e) => !e.available).length;
  return (
    <div className="space-y-5">
      <div className="grid grid-cols-2 gap-4">
        <Field label="Effect">
          <Select
            value={kind}
            onChange={(v) => { setKind(v); setParams(null); }}
            options={usable.map((e) => ({ value: `${e.id}|${e.pluginId ?? ""}`, label: `${e.name} · ${e.category}` }))}
          />
        </Field>
        <div className="flex items-end text-xs text-zinc-500">
          {locked > 0 && <span>{locked} more effects need plugins. <button className="text-violet-300 hover:underline" onClick={() => go("plugins")}>Plugin Store</button></span>}
        </div>
      </div>
      <p className="text-sm text-zinc-400">{eff.description}</p>
      <EffectPreview spec={spec} leds={Math.min(Math.max(d.ledCount, 8), 64)} className="h-4" id={`dev-${d.key}`} />
      <EffectEditor effect={eff} params={params} onChange={setParams} metrics={metrics} />
      <button className="btn-primary" onClick={() => run(() => api.setAssignment(d.key, { type: "effect", spec }), `${eff.name} running on ${d.name}`)}>Apply effect</button>
    </div>
  );
}

function ModesTab({ d }: { d: DeviceView }) {
  const { lighting, run } = useApp();
  const modes = d.controller.modes.map((m, i) => ({ m, i })).filter(({ i }) => i !== d.directMode);
  const cur = lighting.devices[d.key];
  const [name, setName] = useState(cur?.type === "hardwareMode" ? cur.settings.mode : modes[0]?.m.name ?? "");
  const mode = d.controller.modes.find((m) => m.name === name);
  const [s, setS] = useState<HardwareModeSettings | null>(null);
  useEffect(() => {
    if (!mode) return;
    if (cur?.type === "hardwareMode" && cur.settings.mode === mode.name) setS(cur.settings);
    else setS({
      mode: mode.name,
      speed: has(mode, F.SPEED) ? toPct(mode.speed, mode.speedMin, mode.speedMax) : null,
      brightness: has(mode, F.BRIGHT) ? toPct(mode.brightness, mode.brightnessMin, mode.brightnessMax) : null,
      direction: has(mode, F.LR | F.UD | F.HV) ? mode.direction : null,
      colors: mode.colors.length ? mode.colors : has(mode, F.SPECIFIC) || has(mode, F.PER_LED) ? [{ r: 124, g: 58, b: 237 }] : [],
    });
  }, [name]); // eslint-disable-line
  if (modes.length === 0) return <p className="text-sm text-zinc-500">This device reports no onboard modes.</p>;
  const dirs = mode ? [
    ...(has(mode, F.LR) ? [{ value: "0", label: "Left" }, { value: "1", label: "Right" }] : []),
    ...(has(mode, F.UD) ? [{ value: "2", label: "Up" }, { value: "3", label: "Down" }] : []),
    ...(has(mode, F.HV) ? [{ value: "4", label: "Horizontal" }, { value: "5", label: "Vertical" }] : []),
  ] : [];
  const maxColors = mode ? (has(mode, F.SPECIFIC) ? Math.max(mode.colorsMax, 1) : has(mode, F.PER_LED) ? 1 : 0) : 0;
  return (
    <div className="space-y-5">
      <div className="flex flex-wrap gap-2">
        {modes.map(({ m }) => (
          <button key={m.name} onClick={() => setName(m.name)} className={`h-8 rounded-lg border px-3 text-xs transition ${name === m.name ? "border-violet-500 bg-violet-500/15 text-violet-100" : "border-ink-600 bg-ink-800 text-zinc-400 hover:text-white"}`}>
            {m.name}
          </button>
        ))}
      </div>
      {mode && s && (
        <>
          <div className="grid grid-cols-2 gap-5">
            {s.speed !== null && <Slider label={`Speed (device range ${mode.speedMin}–${mode.speedMax})`} value={s.speed} onChange={(v) => setS({ ...s, speed: v })} />}
            {s.brightness !== null && <Slider label={`Brightness (${mode.brightnessMin}–${mode.brightnessMax})`} value={s.brightness} onChange={(v) => setS({ ...s, brightness: v })} />}
            {dirs.length > 0 && (
              <Field label="Direction">
                <Select value={String(s.direction ?? dirs[0].value)} onChange={(v) => setS({ ...s, direction: Number(v) })} options={dirs} />
              </Field>
            )}
          </div>
          {maxColors > 0 && (
            <div>
              <div className="label mb-2">Colours ({has(mode, F.SPECIFIC) ? `${mode.colorsMin}–${mode.colorsMax}` : "applied to all LEDs"})</div>
              <div className="flex gap-2">
                {s.colors.slice(0, maxColors).map((c, i) => (
                  <ColorSwatch key={i} value={c} onChange={(nc) => setS({ ...s, colors: s.colors.map((x, j) => (j === i ? nc : x)) })} onRemove={s.colors.length > Math.max(mode.colorsMin, 1) ? () => setS({ ...s, colors: s.colors.filter((_, j) => j !== i) }) : undefined} />
                ))}
                {s.colors.length < maxColors && <button className="btn-ghost h-9 w-9 !px-0" onClick={() => setS({ ...s, colors: [...s.colors, s.colors.at(-1) ?? { r: 255, g: 255, b: 255 }] })}>+</button>}
              </div>
            </div>
          )}
          {has(mode, F.RANDOM) && <p className="text-xs text-zinc-500">This mode also supports random colours (selected on the device).</p>}
          <div className="flex gap-2">
            <button className="btn-primary" onClick={() => run(() => api.setAssignment(d.key, { type: "hardwareMode", settings: s }), `${mode.name} applied`)}>Apply mode</button>
            {has(mode, F.SAVE) && (
              <button className="btn-ghost" disabled={d.drive !== "hardwareMode"} title="Writes the mode to the device's memory so it survives without software" onClick={() => run(() => api.saveModeToDevice(d.key), "Saved to device")}>
                <Save size={15} /> Save to device
              </button>
            )}
          </div>
        </>
      )}
    </div>
  );
}

function ZonesTab({ d }: { d: DeviceView }) {
  const { run } = useApp();
  const [sizes, setSizes] = useState(d.controller.zones.map((z) => z.ledsCount));
  return (
    <table className="w-full text-sm">
      <thead>
        <tr className="text-left"><th className="label pb-2">Zone</th><th className="label pb-2">Type</th><th className="label pb-2">LEDs</th><th className="label pb-2">Range</th><th className="label pb-2">Segments</th><th /></tr>
      </thead>
      <tbody>
        {d.controller.zones.map((z, i) => {
          const resizable = z.ledsMin !== z.ledsMax;
          return (
            <tr key={i} className="border-t border-ink-750">
              <td className="py-2.5 text-zinc-200">{z.name}</td>
              <td className="text-zinc-400">{typeof z.zoneType === "string" ? z.zoneType : "other"}{z.matrix ? ` ${z.matrix.width}×${z.matrix.height}` : ""}</td>
              <td>
                {resizable ? (
                  <input type="number" className="input h-8 w-20 font-mono" min={z.ledsMin} max={z.ledsMax} value={sizes[i]} onChange={(e) => setSizes(sizes.map((s, j) => (j === i ? Number(e.target.value) : s)))} />
                ) : (
                  <span className="font-mono text-zinc-300">{z.ledsCount}</span>
                )}
              </td>
              <td className="font-mono text-xs text-zinc-500">{z.ledsMin}–{z.ledsMax}</td>
              <td className="text-xs text-zinc-500">{z.segments.length || "—"}</td>
              <td className="text-right">
                {resizable && (
                  <button className="btn-ghost btn-sm" disabled={sizes[i] === z.ledsCount} onClick={() => run(() => api.resizeZone(d.key, i, sizes[i]), `${z.name} resized to ${sizes[i]} LEDs`)}>
                    Resize
                  </button>
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

type Tab = "color" | "effect" | "modes" | "zones" | "info";

function Detail({ d }: { d: DeviceView }) {
  const { lighting, run } = useApp();
  const full = d.compatibility === "full";
  const [tab, setTab] = useState<Tab>(full ? "color" : "modes");
  useEffect(() => setTab(full ? "color" : d.compatibility === "hardwareModesOnly" ? "modes" : "info"), [d.key]); // eslint-disable-line
  const inSync = !!lighting.globalSync && !lighting.syncExcluded.includes(d.key);
  const c = COMPAT[d.compatibility];
  return (
    <Card className="p-6 animate-fade-up">
      <div className="flex items-start gap-4">
        <div className="rounded-2xl border border-violet-500/30 bg-violet-500/10 p-3 text-violet-300"><DeviceIcon kind={d.kind} size={24} /></div>
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-xl font-semibold text-white">{d.name}</h2>
          <p className="text-sm text-zinc-500">{d.vendor || "Unknown vendor"} · {d.kindLabel} · {d.bus}</p>
          <div className="mt-2 flex flex-wrap gap-2">
            <Badge tone="green">Detected by OpenRGB</Badge>
            <Badge tone={c.tone}>{c.label}</Badge>
            <Badge tone="violet">{DRIVE_LABEL[d.drive]}</Badge>
          </div>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-2">
          {lighting.globalSync && d.compatibility !== "notControllable" && (
            <label className="flex items-center gap-2 text-xs text-zinc-400">In Global Sync <Toggle checked={inSync} onChange={(v) => run(() => api.setSyncMember(d.key, v))} /></label>
          )}
          <div className="flex gap-2">
            <button className="btn-ghost btn-sm" title="Stop controlling this device and leave it as OpenRGB has it" onClick={() => run(async () => { await api.setAssignment(d.key, null); if (inSync) await api.setSyncMember(d.key, false); }, "Released to OpenRGB")}>
              <Unplug size={13} /> Release
            </button>
            <button className="btn-ghost btn-sm" disabled={!d.hasRecovery} title="Restore the mode and colours this device had when CHROMA CORE first saw it" onClick={() => run(() => api.restoreRecovery([d.key]), "Original state restored")}>
              <History size={13} /> Restore original
            </button>
          </div>
        </div>
      </div>
      <p className="mt-3 text-xs text-zinc-500">{c.text}</p>
      {d.status && <p className="mt-2 rounded-lg border border-amber-500/30 bg-amber-500/5 px-3 py-2 text-xs text-amber-200">{d.status}</p>}
      {d.drive !== "unmanaged" && d.drive !== "hardwareMode" && <div className="mt-4"><LiveStrip deviceKey={d.key} className="h-4" /></div>}

      <div className="mt-6">
        <Tabs value={tab} onChange={setTab} tabs={[
          { value: "color", label: "Colour", disabled: !full },
          { value: "effect", label: "Effects", disabled: !full },
          { value: "modes", label: "Onboard modes", disabled: d.controller.modes.length === 0 },
          { value: "zones", label: `Zones (${d.controller.zones.length})` },
          { value: "info", label: "Info" },
        ]} />
      </div>
      <div className="mt-5">
        {tab === "color" && <ColorTab d={d} />}
        {tab === "effect" && <EffectTab d={d} />}
        {tab === "modes" && <ModesTab d={d} />}
        {tab === "zones" && <ZonesTab d={d} />}
        {tab === "info" && (
          <div className="grid grid-cols-2 gap-x-8">
            <div>
              <InfoRow k="Name" v={d.name} />
              <InfoRow k="Manufacturer" v={d.vendor} />
              <InfoRow k="Model / description" v={d.description} />
              <InfoRow k="Type" v={d.kindLabel} />
              <InfoRow k="Firmware / version" v={d.version} />
              <InfoRow k="Serial" v={d.serial} />
            </div>
            <div>
              <InfoRow k="Controller location" v={d.location} />
              <InfoRow k="Bus" v={d.bus} />
              <InfoRow k="Zones" v={d.controller.zones.length} />
              <InfoRow k="LEDs" v={d.ledCount} />
              <InfoRow k="Modes" v={d.controller.modes.map((m) => m.name).join(", ")} />
              <InfoRow k="Active mode (OpenRGB)" v={d.controller.modes[d.controller.activeMode]?.name ?? d.controller.activeMode} />
            </div>
          </div>
        )}
      </div>
    </Card>
  );
}

export function Devices() {
  const { devices, focus, status } = useApp();
  const [sel, setSel] = useState<string | null>(focus);
  const selected = useMemo(() => devices.find((d) => d.key === sel) ?? devices[0], [devices, sel]);
  return (
    <div>
      <PageHeader title="Devices" subtitle="Only hardware that OpenRGB actually detected is listed here." />
      {devices.length === 0 ? (
        status.state === "connected" ? (
          <Card><Empty icon={<Cpu size={26} />} title="OpenRGB reported no devices" text="OpenRGB is running but found no RGB controllers. Run OpenRGB once as administrator (needed for SMBus RAM/motherboard detection), check its device list and supported-devices page, then press Rescan." /></Card>
        ) : (
          <ConnectionCard />
        )
      ) : (
        <div className="grid grid-cols-[320px_1fr] gap-5">
          <DeviceList selected={selected?.key ?? null} onSelect={setSel} />
          {selected && <Detail key={selected.key} d={selected} />}
        </div>
      )}
    </div>
  );
}
