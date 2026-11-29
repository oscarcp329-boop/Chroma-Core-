import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AudioLines, RefreshCw } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import type { AudioDeviceInfo, AudioFeatures, AudioSettings, AudioStatus } from "../lib/types";
import { Badge, Card, Empty, Field, PageHeader, SectionTitle, Select, Slider, Toggle } from "../components/ui";

function Spectrum() {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const un = listen<AudioFeatures>("audio", ({ payload: f }) => {
      const c = ref.current;
      if (!c) return;
      const dpr = devicePixelRatio || 1, w = c.clientWidth, h = c.clientHeight;
      if (c.width !== w * dpr) { c.width = w * dpr; c.height = h * dpr; }
      const ctx = c.getContext("2d")!;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const n = f.bands.length || 1, bw = w / n;
      f.bands.forEach((v, i) => {
        const bh = Math.max(2, v * (h - 4));
        const g = ctx.createLinearGradient(0, h, 0, h - bh);
        g.addColorStop(0, "#7C3AED"); g.addColorStop(1, f.beat && i < 4 ? "#F0ABFC" : "#3B82F6");
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.roundRect(i * bw + 2, h - bh, bw - 4, bh, 4); ctx.fill();
      });
    });
    return () => void un.then((f) => f());
  }, []);
  return <canvas ref={ref} className="h-48 w-full" />;
}

export function Audio() {
  const { plugins, effects, run, go } = useApp();
  const installed = plugins.find((p) => p.id === "com.chromacore.audio")?.installed;
  const [devs, setDevs] = useState<AudioDeviceInfo[]>([]);
  const [st, setSt] = useState<AudioStatus | null>(null);
  const [s, setS] = useState<AudioSettings | null>(null);
  const load = async () => {
    const [d, a, b] = await Promise.all([api.audioDevices(), api.audioStatus(), api.audioSettings()]);
    setDevs(d); setSt(a); setS({ ...b, gain: b.gain ?? 0, smoothing: b.smoothing || 50 });
  };
  useEffect(() => { if (installed) void load(); }, [installed]);
  useEffect(() => { if (!installed) return; const t = setInterval(() => void api.audioStatus().then(setSt), 1500); return () => clearInterval(t); }, [installed]);
  const apply = async (n: AudioSettings) => { setS(n); await run(() => api.setAudioSettings(n)); setTimeout(() => void api.audioStatus().then(setSt), 600); };

  if (!installed) return (
    <div><PageHeader title="Audio Reactive" />
      <Card><Empty icon={<AudioLines size={26} />} title="Audio Visualizer plugin is not installed" text="Audio capture is opt-in. Install the plugin to capture system audio (WASAPI loopback) or a microphone. Only analysed levels are used; audio is never recorded or stored." action={<button className="btn-primary" onClick={() => go("plugins")}>Open Plugin Store</button>} /></Card></div>
  );
  if (!s || !st) return null;
  const devKey = (d: AudioDeviceInfo) => `${d.kind}::${d.name}`;
  const current = s.device ? `${s.kind ?? "loopback"}::${s.device}` : "__default";
  const audioFx = effects.filter((e) => e.category === "audio");

  return (
    <div>
      <PageHeader title="Audio Reactive" subtitle="Lighting driven by what your PC plays, analysed in real time." right={<button className="btn-ghost" onClick={load}><RefreshCw size={15} /> Devices</button>} />
      <div className="grid grid-cols-[1fr_380px] gap-5">
        <Card className="p-5">
          <SectionTitle title="Live spectrum" subtitle={st.running ? `${st.device ?? "default"} · ${st.sampleRate ?? "?"} Hz · ${st.kind === "loopback" ? "system audio" : "input"}` : "Capture is stopped"} right={st.running ? <Badge tone="green">capturing</Badge> : <Badge>stopped</Badge>} />
          {st.running ? <Spectrum /> : <div className="flex h-48 items-center justify-center text-sm text-zinc-500">Enable capture to see the spectrum.</div>}
          {st.error && <p className="mt-3 rounded-lg border border-red-500/30 bg-red-500/5 px-3 py-2 text-xs text-red-300">{st.error}</p>}
          <div className="mt-5 border-t border-ink-700 pt-4">
            <div className="label mb-2">Audio effects → Global Sync</div>
            <div className="flex flex-wrap gap-2">
              {audioFx.map((e) => <button key={e.id} className="btn-ghost btn-sm" onClick={() => run(() => api.setGlobalSync({ kind: e.id, params: e.defaults }), `${e.name} on Global Sync`)}>{e.name}</button>)}
            </div>
          </div>
        </Card>
        <Card className="h-fit space-y-5 p-5">
          <div className="flex items-center justify-between"><span className="text-sm text-zinc-200">Capture enabled</span><Toggle checked={s.enabled} onChange={(v) => apply({ ...s, enabled: v })} /></div>
          <Field label="Input device" hint={st.loopbackSupported ? "System audio uses WASAPI loopback on the selected output device." : "System-audio loopback is only available on Windows."}>
            <Select
              value={current}
              onChange={(v) => { if (v === "__default") return apply({ ...s, device: null, kind: null }); const d = devs.find((x) => devKey(x) === v)!; void apply({ ...s, device: d.name, kind: d.kind }); }}
              options={[{ value: "__default", label: st.loopbackSupported ? "Default output (system audio)" : "Default input" }, ...devs.map((d) => ({ value: devKey(d), label: `${d.kind === "loopback" ? "🔊 " : "🎙 "}${d.name}${d.isDefault ? " (default)" : ""}` }))]}
            />
          </Field>
          <Slider label="Gain" value={s.gain} onChange={(v) => setS({ ...s, gain: v })} />
          <Slider label="Smoothing" value={s.smoothing} onChange={(v) => setS({ ...s, smoothing: v })} />
          <button className="btn-ghost w-full" onClick={() => apply(s)}>Apply gain & smoothing</button>
        </Card>
      </div>
    </div>
  );
}
