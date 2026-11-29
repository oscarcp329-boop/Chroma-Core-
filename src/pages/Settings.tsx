import { useEffect, useState } from "react";
import { History, Save } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import type { AppInfo, EngineSettings, UiSettings } from "../lib/types";
import { ConnectionCard } from "../components/ConnectionCard";
import { Card, Field, PageHeader, SectionTitle, Slider, Toggle } from "../components/ui";

const REFERENCE = [
  { profile: "Profile A", items: [
    ["MSI Z390 Edge AC", "MSI Mystic Light (USB HID). Support depends on the board's controller revision — check OpenRGB's supported list."],
    ["G.Skill Trident Z RGB", "Supported by OpenRGB over SMBus; requires running OpenRGB as administrator (PawnIO/WinRing0 driver)."],
    ["NVIDIA RTX 2060", "Depends on the board partner. Founders Edition has no RGB; MSI/ASUS/Gigabyte/EVGA cards are often supported."],
    ["Corsair Spec Delta fans", "Usually wired to the case's button controller, which has no software interface → not controllable."],
    ["NZXT 750 W PSU", "No RGB."],
  ]},
  { profile: "Profile B", items: [
    ["Gigabyte B450M DS3H", "Budget board; RGB support depends on revision (RGB Fusion 2). Detection will tell."],
    ["T-Force Delta RGB DDR4", "Supported by OpenRGB over SMBus (ENE controller); requires administrator rights."],
    ["NVIDIA GTX 1080", "Depends on the board partner, as above."],
  ]},
];

export function Settings() {
  const { run, devices } = useApp();
  const [s, setS] = useState<EngineSettings | null>(null);
  const [ui, setUi] = useState<UiSettings | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => { void Promise.all([api.engineSettings(), api.uiSettings(), api.appInfo()]).then(([a, b, c]) => { setS(a); setUi(b); setInfo(c); }); }, []);
  if (!s || !ui) return null;
  const saveEngine = async (n: EngineSettings) => { const r = await run(() => api.setEngineSettings(n), "Settings saved"); if (r) setS(r); };
  return (
    <div>
      <PageHeader title="Settings" />
      <ConnectionCard />
      <div className="mt-5 grid grid-cols-2 gap-5">
        <Card className="p-5">
          <SectionTitle title="OpenRGB connection" />
          <div className="grid grid-cols-[1fr_120px] gap-3">
            <Field label="Host"><input className="input font-mono" value={s.host} onChange={(e) => setS({ ...s, host: e.target.value })} /></Field>
            <Field label="Port"><input className="input font-mono" type="number" value={s.port} onChange={(e) => setS({ ...s, port: Number(e.target.value) })} /></Field>
          </div>
          <div className="mt-3"><Field label="Client name (shown in OpenRGB)"><input className="input" value={s.clientName} onChange={(e) => setS({ ...s, clientName: e.target.value })} /></Field></div>
          <div className="mt-4 flex items-center justify-between text-sm"><span className="text-zinc-300">Connect and reconnect automatically</span><Toggle checked={s.autoConnect} onChange={(v) => setS({ ...s, autoConnect: v })} /></div>
          <div className="mt-4"><Slider label="Effect frame rate" value={s.fps} min={10} max={60} unit=" fps" onChange={(v) => setS({ ...s, fps: v })} /></div>
          <button className="btn-primary mt-5" onClick={() => saveEngine(s)}><Save size={15} /> Save connection</button>
        </Card>

        <Card className="p-5">
          <SectionTitle title="Safety & recovery" subtitle="CHROMA CORE stores each device's original mode and colours the first time it sees it." />
          <div className="flex items-center justify-between text-sm"><span className="text-zinc-300">Restore original lighting when quitting</span><Toggle checked={s.restoreOnExit} onChange={(v) => saveEngine({ ...s, restoreOnExit: v })} /></div>
          <div className="mt-4 flex gap-2">
            <button className="btn-ghost" onClick={() => run(() => api.restoreRecovery(null), "Original lighting restored")}><History size={15} /> Restore all devices now</button>
            <button className="btn-ghost" onClick={() => run(api.captureRecovery, "Recovery snapshot updated")}>Re-capture snapshot</button>
          </div>
          <div className="mt-5">
            <div className="label mb-2">Per-device update limit</div>
            <p className="mb-2 text-xs text-zinc-500">Lower this for slow buses (SMBus RAM) if you see flicker or lag.</p>
            <div className="max-h-44 space-y-1.5 overflow-y-auto">
              {devices.filter((d) => d.compatibility === "full").map((d) => (
                <div key={d.key} className="flex items-center gap-3 text-sm">
                  <span className="flex-1 truncate text-zinc-300">{d.name}</span>
                  <input type="number" min={1} max={60} placeholder={String(s.fps)} className="input h-8 w-20 font-mono" value={s.deviceFps[d.key] ?? ""}
                    onChange={(e) => { const v = e.target.value; const m = { ...s.deviceFps }; if (v === "") delete m[d.key]; else m[d.key] = Number(v); setS({ ...s, deviceFps: m }); }} />
                  <span className="text-xs text-zinc-500">fps</span>
                </div>
              ))}
            </div>
            <button className="btn-ghost btn-sm mt-3" onClick={() => saveEngine(s)}>Save limits</button>
          </div>
        </Card>

        <Card className="p-5">
          <SectionTitle title="Application" />
          <div className="space-y-3 text-sm">
            <div className="flex items-center justify-between"><span className="text-zinc-300">Closing the window keeps CHROMA CORE in the tray</span><Toggle checked={ui.closeToTray} onChange={(v) => { const n = { ...ui, closeToTray: v }; setUi(n); void run(() => api.setUiSettings(n)); }} /></div>
            <div className="flex items-center justify-between"><span className="text-zinc-300">Start minimized to tray</span><Toggle checked={ui.startMinimized} onChange={(v) => { const n = { ...ui, startMinimized: v }; setUi(n); void run(() => api.setUiSettings(n)); }} /></div>
          </div>
          {info && (
            <div className="mt-5 space-y-1 border-t border-ink-700 pt-4 font-mono text-xs text-zinc-500">
              <div>CHROMA CORE v{info.version} · {info.platform}</div>
              <div>OpenRGB SDK protocol ≤ {info.maxSdkProtocol} · Plugin API {info.pluginApi}</div>
              <div className="select-text truncate" title={info.dataDir}>Data: {info.dataDir}</div>
            </div>
          )}
        </Card>

        <Card className="p-5">
          <SectionTitle title="Reference hardware notes" subtitle="General guidance for your known builds — not detection results. Only the Devices page reflects what is really connected." />
          {REFERENCE.map((g) => (
            <div key={g.profile} className="mb-3">
              <div className="label mb-1">{g.profile}</div>
              {g.items.map(([n, t]) => <div key={n} className="py-1 text-xs"><span className="text-zinc-200">{n}:</span> <span className="text-zinc-500">{t}</span></div>)}
            </div>
          ))}
        </Card>
      </div>
    </div>
  );
}
