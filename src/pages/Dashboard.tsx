import { AlertTriangle, Cpu, Layers, Lightbulb, Sparkles, Zap } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import { ConnectionCard } from "../components/ConnectionCard";
import { DeviceIcon } from "../components/DeviceIcon";
import { EffectPreview, LiveStrip } from "../components/LedStrip";
import { Badge, Card, PageHeader, SectionTitle, Stat, Toggle } from "../components/ui";

export const DRIVE_LABEL: Record<string, string> = {
  unmanaged: "Controlled by OpenRGB", globalSync: "Global Sync", effect: "Effect", static: "Static colour", hardwareMode: "Onboard mode", off: "Off",
};

export function Dashboard() {
  const { devices, lighting, activeProfile, profiles, conflicts, metrics, effects, go, run, plugins } = useApp();
  const leds = devices.reduce((a, d) => a + d.ledCount, 0);
  const full = devices.filter((d) => d.compatibility === "full").length;
  const hw = devices.filter((d) => d.compatibility === "hardwareModesOnly").length;
  const active = profiles.find((p) => p.id === activeProfile);
  const sync = lighting.globalSync;
  const syncName = sync ? effects.find((e) => e.id === sync.kind && (sync.kind !== "plugin" || e.pluginId === sync.params.plugin))?.name ?? sync.kind : null;
  const monitorOn = plugins.find((p) => p.id === "com.chromacore.hwmonitor")?.installed;

  const toggleSync = (on: boolean) =>
    run(() => api.setGlobalSync(on ? { kind: "rainbow", params: effects.find((e) => e.id === "rainbow")!.defaults } : null), on ? "Global Sync on" : "Global Sync off");

  return (
    <div>
      <PageHeader title="Dashboard" subtitle="Your lighting at a glance." />
      {conflicts.length > 0 && (
        <Card className="mb-5 flex items-start gap-3 border-amber-500/30 bg-amber-500/5 p-4">
          <AlertTriangle className="mt-0.5 shrink-0 text-amber-400" size={18} />
          <div className="text-sm">
            <div className="font-medium text-amber-200">Other RGB software is running: {conflicts.map((c) => c.product).join(", ")}</div>
            <div className="mt-0.5 text-amber-200/70">{conflicts[0].advice}</div>
          </div>
        </Card>
      )}
      <div className="animate-fade-up"><ConnectionCard /></div>

      <div className="mt-5 grid grid-cols-4 gap-4 animate-fade-up">
        <Stat label="Devices" value={devices.length} sub={`${full} full · ${hw} onboard-only`} icon={<Cpu size={16} />} />
        <Stat label="LEDs" value={leds} sub="reported by OpenRGB" icon={<Lightbulb size={16} />} />
        <Stat label="Active profile" value={<span className="text-lg">{active?.name ?? "Custom"}</span>} sub={active ? active.description : "Manual changes"} icon={<Layers size={16} />} />
        <Stat label="Global Sync" value={<span className="text-lg">{syncName ?? "Off"}</span>} sub={sync ? `${devices.length - lighting.syncExcluded.length} device(s) synced` : "Per-device control"} icon={<Zap size={16} />} />
      </div>

      <div className="mt-5 grid grid-cols-3 gap-5">
        <Card className="col-span-2 p-5">
          <SectionTitle
            title="Live output"
            subtitle="Frames actually being sent to each device."
            right={
              <div className="flex items-center gap-3">
                <span className="text-xs text-zinc-400">Global Sync</span>
                <Toggle checked={!!sync} onChange={toggleSync} disabled={!effects.length} />
              </div>
            }
          />
          {devices.length === 0 ? (
            <p className="py-10 text-center text-sm text-zinc-500">No devices reported yet. Connect to OpenRGB to see your hardware here.</p>
          ) : (
            <div className="space-y-3">
              {devices.map((d) => (
                <button key={d.key} onClick={() => go("devices", d.key)} className="group flex w-full items-center gap-3 rounded-xl px-2 py-1.5 text-left hover:bg-ink-800">
                  <span className="text-zinc-500 group-hover:text-violet-300"><DeviceIcon kind={d.kind} size={16} /></span>
                  <span className="w-48 truncate text-sm text-zinc-200">{d.name}</span>
                  <div className="flex-1">
                    {d.drive === "unmanaged" || d.drive === "hardwareMode" ? (
                      <div className="h-3 rounded bg-ink-750" />
                    ) : (
                      <LiveStrip deviceKey={d.key} />
                    )}
                  </div>
                  <Badge tone={d.drive === "unmanaged" ? "zinc" : "violet"}>{DRIVE_LABEL[d.drive]}</Badge>
                </button>
              ))}
            </div>
          )}
        </Card>

        <Card className="p-5">
          <SectionTitle title="Quick profiles" right={<button className="text-xs text-violet-300 hover:underline" onClick={() => go("profiles")}>All</button>} />
          <div className="space-y-2">
            {profiles.slice(0, 6).map((p) => (
              <button
                key={p.id}
                onClick={() => run(() => api.activateProfile(p.id), `${p.name} activated`)}
                className={`w-full rounded-xl border p-2.5 text-left transition ${p.id === activeProfile ? "border-violet-500/60 bg-violet-500/10" : "border-ink-700 bg-ink-800/60 hover:border-ink-500"}`}
              >
                <div className="mb-1.5 flex items-center justify-between text-sm">
                  <span className="text-zinc-100">{p.name}</span>
                  {p.id === activeProfile && <Sparkles size={13} className="text-violet-300" />}
                </div>
                {p.lighting.globalSync && <EffectPreview spec={p.lighting.globalSync} leds={24} className="h-1.5" id={`dash-${p.id}`} />}
              </button>
            ))}
          </div>
        </Card>
      </div>

      {monitorOn && (
        <div className="mt-5 grid grid-cols-6 gap-3">
          {metrics.map((m) => (
            <Card key={m.id} className="p-3" onClick={() => go("monitor")}>
              <div className="label">{m.label}</div>
              <div className="mt-1 font-display text-xl font-semibold text-white">{m.value === null ? <span className="text-sm text-zinc-600">n/a</span> : <>{m.value.toFixed(0)}<span className="ml-0.5 text-xs text-zinc-500">{m.unit}</span></>}</div>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
