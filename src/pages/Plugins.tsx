import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FileUp, Puzzle, Settings2, ShieldCheck } from "lucide-react";
import { api, errText } from "../lib/api";
import { useApp, type Page } from "../lib/store";
import type { PackagePreview, PluginListing } from "../lib/types";
import { EffectPreview } from "../components/LedStrip";
import { Badge, Card, Modal, PageHeader } from "../components/ui";

const SETTINGS_PAGE: Record<string, Page> = {
  "com.chromacore.hwmonitor": "monitor", "com.chromacore.audio": "audio", "com.chromacore.tempsync": "monitor",
  "com.chromacore.gamesync": "profiles", "com.chromacore.scheduler": "profiles", "com.chromacore.effects": "lighting",
  "com.chromacore.ambient": "lighting", "com.chromacore.custom-effects": "lighting",
};

function Shot({ p }: { p: PluginListing }) {
  const { effects } = useApp();
  const [img, setImg] = useState<string | null>(null);
  useEffect(() => { if (!p.builtin && p.screenshot) void api.pluginScreenshot(p.id).then(setImg).catch(() => setImg(null)); }, [p.id, p.builtin, p.screenshot]);
  if (img) return <img src={img} className="h-24 w-full rounded-xl object-cover" alt="" />;
  const pe = p.previewEffect;
  const eff = pe?.startsWith("plugin:") ? effects.find((e) => e.pluginId === pe.slice(7)) : effects.find((e) => e.id === pe);
  return (
    <div className="relative h-24 overflow-hidden rounded-xl border border-ink-700 bg-ink-900">
      {eff ? (
        <div className="absolute inset-0 flex flex-col justify-center gap-1.5 px-3">
          <EffectPreview spec={{ kind: eff.id, params: { ...eff.defaults, ...(eff.category === "audio" || eff.category === "screen" ? { } : {}) } }} leds={40} className="h-3" id={`store-${p.id}`} />
          <EffectPreview spec={{ kind: eff.id, params: { ...eff.defaults, direction: "left" } }} leds={40} className="h-3" id={`store2-${p.id}`} />
          <EffectPreview spec={{ kind: eff.id, params: eff.defaults }} leds={40} className="h-3" id={`store3-${p.id}`} />
        </div>
      ) : (
        <div className="flex h-full items-center justify-center text-violet-400/70"><Puzzle size={34} /></div>
      )}
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-ink-900/80 to-transparent" />
    </div>
  );
}

export function Plugins() {
  const { plugins, run, refreshPlugins, go, toast } = useApp();
  const [pending, setPending] = useState<{ path: string; preview: PackagePreview } | null>(null);
  const [confirm, setConfirm] = useState<PluginListing | null>(null);
  const toggle = async (p: PluginListing, install: boolean) => {
    await run(() => (p.builtin ? api.setPluginInstalled(p.id, install) : api.uninstallPlugin(p.id)), install ? `${p.name} installed` : `${p.name} removed`);
    await refreshPlugins();
  };
  const fromFile = async () => {
    const path = await open({ multiple: false, filters: [{ name: "CHROMA CORE plugin", extensions: ["ccplugin"] }] });
    if (typeof path !== "string") return;
    try { setPending({ path, preview: await api.inspectPlugin(path) }); } catch (e) { toast("error", `Package rejected: ${errText(e)}`); }
  };
  return (
    <div>
      <PageHeader title="Plugin Store" subtitle="Extensions with explicit permissions, version checks and integrity verification."
        right={<button className="btn-primary" onClick={fromFile}><FileUp size={15} /> Install from file</button>} />
      <div className="grid grid-cols-2 gap-4 xl:grid-cols-3">
        {plugins.map((p) => (
          <Card key={p.id} className="flex flex-col p-4 animate-fade-up">
            <Shot p={p} />
            <div className="mt-3 flex items-start justify-between gap-2">
              <div className="min-w-0">
                <h3 className="truncate font-medium text-white">{p.name}</h3>
                <div className="text-xs text-zinc-500">{p.author} · v{p.version}</div>
              </div>
              {p.builtin ? <Badge tone="violet">Official</Badge> : <Badge tone="blue">Third-party</Badge>}
            </div>
            <p className="mt-2 flex-1 text-xs leading-relaxed text-zinc-400">{p.description}</p>
            <div className="mt-3 text-[11px] text-zinc-500"><span className="text-zinc-400">Compatibility:</span> {p.compatibility}</div>
            {p.permissions.length > 0 && (
              <div className="mt-2 flex flex-wrap gap-1">{p.permissions.map((x) => <span key={x.id} title={x.description} className="chip border-ink-600 bg-ink-800 font-mono text-zinc-400">{x.id}</span>)}</div>
            )}
            {p.error && <p className="mt-2 text-[11px] text-red-300">{p.error}</p>}
            <div className="mt-4 flex gap-2">
              {p.installed ? (
                <button className="btn-ghost btn-sm flex-1" onClick={() => toggle(p, false)}>Uninstall</button>
              ) : (
                <button className="btn-primary btn-sm flex-1" onClick={() => (p.permissions.length ? setConfirm(p) : toggle(p, true))}>Install</button>
              )}
              <button className="btn-ghost btn-sm" disabled={!p.installed} title="Configure" onClick={() => go(SETTINGS_PAGE[p.id] ?? "lighting")}><Settings2 size={13} /></button>
            </div>
          </Card>
        ))}
      </div>
      <Card className="mt-6 p-5 text-sm text-zinc-400">
        <div className="mb-1 flex items-center gap-2 font-medium text-zinc-200"><ShieldCheck size={16} className="text-emerald-400" /> How plugins are kept safe</div>
        Third-party plugins are WebAssembly modules that can only compute colours: no files, network, processes or hardware. Each package declares its permissions and API version, and its code checksum is verified on install and on every start. Developer guide: <span className="font-mono text-zinc-300">docs/PLUGIN_API.md</span>. Plugins compiled for OpenRGB (Qt/C++) cannot be loaded here; keep using them inside OpenRGB.
      </Card>

      <Modal open={!!confirm} onClose={() => setConfirm(null)} title={`Install ${confirm?.name}`}
        footer={<><button className="btn-ghost" onClick={() => setConfirm(null)}>Cancel</button><button className="btn-primary" onClick={async () => { await toggle(confirm!, true); setConfirm(null); }}>Allow & install</button></>}>
        <p className="mb-3 text-sm text-zinc-400">This plugin will be allowed to:</p>
        <ul className="space-y-2">{confirm?.permissions.map((x) => <li key={x.id} className="rounded-lg border border-ink-700 bg-ink-800/60 px-3 py-2 text-sm"><span className="font-mono text-xs text-violet-300">{x.id}</span><div className="text-zinc-300">{x.description}</div></li>)}</ul>
      </Modal>

      <Modal open={!!pending} onClose={() => setPending(null)} title="Install third-party plugin"
        footer={<><button className="btn-ghost" onClick={() => setPending(null)}>Cancel</button><button className="btn-primary" onClick={async () => {
          const pr = pending!;
          await run(() => api.installPlugin(pr.path, pr.preview.permissions.map((x) => x.id)), `${pr.preview.manifest.name} installed`);
          setPending(null); await refreshPlugins();
        }}>Allow & install</button></>}>
        {pending && (
          <div className="space-y-3 text-sm">
            <div><div className="font-medium text-white">{pending.preview.manifest.name} <span className="text-zinc-500">v{pending.preview.manifest.version}</span></div><div className="text-xs text-zinc-500">{pending.preview.manifest.id} · by {pending.preview.manifest.author} · API {pending.preview.manifest.api}</div></div>
            <p className="text-zinc-400">{pending.preview.manifest.description}</p>
            <Badge tone="green">Checksum verified · sandbox validated</Badge>
            <div className="label">Permissions requested</div>
            <ul className="space-y-1.5">{pending.preview.permissions.map((x) => <li key={x.id} className="rounded-lg border border-ink-700 bg-ink-800/60 px-3 py-2"><span className="font-mono text-xs text-violet-300">{x.id}</span> — <span className="text-zinc-300">{x.description}</span></li>)}</ul>
            <div className="text-xs text-zinc-500">Files: {pending.preview.files.join(", ")} · {(pending.preview.totalBytes / 1024).toFixed(1)} KB</div>
          </div>
        )}
      </Modal>
    </div>
  );
}
