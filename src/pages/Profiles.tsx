import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Copy, Download, Pencil, Play, Plus, RotateCcw, Server, Trash2, Upload, X } from "lucide-react";
import { api, errText } from "../lib/api";
import { useApp } from "../lib/store";
import type { Profile, ScheduleRule } from "../lib/types";
import { EffectPreview } from "../components/LedStrip";
import { Badge, Card, Field, Modal, PageHeader, SectionTitle, Toggle } from "../components/ui";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function Editor({ profile, onClose }: { profile: Profile; onClose: () => void }) {
  const { run, refreshProfiles, plugins, toast } = useApp();
  const [p, setP] = useState(profile);
  const [exe, setExe] = useState("");
  const sched = plugins.find((x) => x.id === "com.chromacore.scheduler")?.installed;
  const game = plugins.find((x) => x.id === "com.chromacore.gamesync")?.installed;
  const setRule = (i: number, r: ScheduleRule) => setP({ ...p, auto: { ...p.auto, schedules: p.auto.schedules.map((x, j) => (j === i ? r : x)) } });
  const saveIt = async () => {
    const r = await run(() => api.saveProfile(p), "Profile saved");
    if (r) { await refreshProfiles(); onClose(); }
  };
  const captureCurrent = async () => {
    try {
      const cur = await api.lighting();
      setP({ ...p, lighting: cur.lighting });
      toast("info", "Current lighting copied into this profile (save to keep it)");
    } catch (e) { toast("error", errText(e)); }
  };
  return (
    <Modal open onClose={onClose} title={`Edit · ${profile.name}`} wide footer={<><button className="btn-ghost" onClick={onClose}>Cancel</button><button className="btn-primary" onClick={saveIt}>Save profile</button></>}>
      <div className="space-y-5">
        <div className="grid grid-cols-2 gap-4">
          <Field label="Name"><input className="input" value={p.name} maxLength={64} onChange={(e) => setP({ ...p, name: e.target.value })} /></Field>
          <Field label="Description"><input className="input" value={p.description} maxLength={512} onChange={(e) => setP({ ...p, description: e.target.value })} /></Field>
        </div>
        <div className="flex items-center justify-between rounded-xl border border-ink-700 bg-ink-800/50 p-3">
          <div className="text-sm">
            <div className="text-zinc-200">Lighting</div>
            <div className="text-xs text-zinc-500">{p.lighting.globalSync ? `Global Sync: ${p.lighting.globalSync.kind}` : "No Global Sync"} · {Object.keys(p.lighting.devices).length} device assignment(s)</div>
          </div>
          <button className="btn-ghost btn-sm" onClick={captureCurrent}>Use current lighting</button>
        </div>

        <div className="space-y-3">
          <div className="label">Automatic activation</div>
          <div className="flex items-center justify-between text-sm"><span className="text-zinc-300">Activate when CHROMA CORE starts</span><Toggle checked={p.auto.onStartup} onChange={(v) => setP({ ...p, auto: { ...p.auto, onStartup: v } })} /></div>

          <div className="rounded-xl border border-ink-700 p-3">
            <div className="mb-2 flex items-center justify-between text-sm">
              <span className="text-zinc-300">Schedules {!sched && <Badge tone="amber">needs Profile Scheduler plugin</Badge>}</span>
              <button className="btn-ghost btn-sm" onClick={() => setP({ ...p, auto: { ...p.auto, schedules: [...p.auto.schedules, { days: [], start: "20:00", end: "23:30" }] } })}><Plus size={13} /> Add</button>
            </div>
            {p.auto.schedules.map((r, i) => (
              <div key={i} className="mt-2 flex flex-wrap items-center gap-2">
                {DAYS.map((d, di) => (
                  <button key={d} onClick={() => setRule(i, { ...r, days: r.days.includes(di) ? r.days.filter((x) => x !== di) : [...r.days, di].sort() })}
                    className={`h-7 w-10 rounded-md border text-[11px] ${r.days.includes(di) ? "border-violet-500 bg-violet-500/20 text-violet-100" : "border-ink-600 text-zinc-500"}`}>{d}</button>
                ))}
                <input type="time" className="input h-8 w-28" value={r.start} onChange={(e) => setRule(i, { ...r, start: e.target.value })} />
                <span className="text-zinc-500">→</span>
                <input type="time" className="input h-8 w-28" value={r.end} onChange={(e) => setRule(i, { ...r, end: e.target.value })} />
                <button className="text-zinc-500 hover:text-red-400" onClick={() => setP({ ...p, auto: { ...p.auto, schedules: p.auto.schedules.filter((_, j) => j !== i) } })}><Trash2 size={14} /></button>
              </div>
            ))}
            {p.auto.schedules.length === 0 && <p className="text-xs text-zinc-500">No days selected = every day. Overnight ranges (22:00 → 07:00) are supported.</p>}
          </div>

          <div className="rounded-xl border border-ink-700 p-3">
            <div className="mb-2 text-sm text-zinc-300">While these games are running {!game && <Badge tone="amber">needs Game Sync plugin</Badge>}</div>
            <div className="flex flex-wrap gap-2">
              {p.auto.processes.map((x) => (
                <span key={x} className="chip border-ink-600 bg-ink-800 text-zinc-300">{x}<button onClick={() => setP({ ...p, auto: { ...p.auto, processes: p.auto.processes.filter((y) => y !== x) } })}><X size={11} /></button></span>
              ))}
            </div>
            <div className="mt-2 flex gap-2">
              <input className="input h-8" placeholder="game.exe" value={exe} onChange={(e) => setExe(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && exe.trim()) { setP({ ...p, auto: { ...p.auto, processes: [...p.auto.processes, exe.trim()] } }); setExe(""); } }} />
              <button className="btn-ghost btn-sm" disabled={!exe.trim()} onClick={() => { setP({ ...p, auto: { ...p.auto, processes: [...p.auto.processes, exe.trim()] } }); setExe(""); }}>Add</button>
            </div>
          </div>
        </div>
      </div>
    </Modal>
  );
}

function ServerProfiles() {
  const { status, protocol, run } = useApp();
  const [list, setList] = useState<string[]>([]);
  const [name, setName] = useState("");
  const ok = status.state === "connected" && (protocol ?? 0) >= 2;
  const load = async () => { if (ok) setList((await run(api.serverProfiles)) ?? []); };
  useEffect(() => { void load(); }, [ok]); // eslint-disable-line
  return (
    <Card className="mt-6 p-5">
      <SectionTitle title="OpenRGB profiles" subtitle="Profiles stored inside OpenRGB itself (SDK protocol 2+). Loading one hands every device back to OpenRGB." right={<Server size={16} className="text-zinc-600" />} />
      {!ok ? <p className="text-sm text-zinc-500">Connect to OpenRGB 0.6 or newer to manage its profiles.</p> : (
        <>
          <div className="flex flex-wrap gap-2">
            {list.map((n) => (
              <div key={n} className="flex items-center gap-1 rounded-xl border border-ink-600 bg-ink-800 py-1 pl-3 pr-1 text-sm">
                <span className="text-zinc-200">{n}</span>
                <button className="btn-ghost btn-sm !h-7" onClick={() => run(() => api.loadServerProfile(n), `Loaded ${n}`)}>Load</button>
                <button className="rounded-md p-1.5 text-zinc-500 hover:text-red-400" onClick={async () => { await run(() => api.deleteServerProfile(n), "Deleted"); void load(); }}><Trash2 size={13} /></button>
              </div>
            ))}
            {list.length === 0 && <span className="text-sm text-zinc-500">No OpenRGB profiles yet.</span>}
          </div>
          <div className="mt-4 flex max-w-md gap-2">
            <input className="input" placeholder="Save devices' current state as…" value={name} onChange={(e) => setName(e.target.value)} />
            <button className="btn-ghost" disabled={!name.trim()} onClick={async () => { await run(() => api.saveServerProfile(name), "Saved in OpenRGB"); setName(""); void load(); }}>Save</button>
          </div>
        </>
      )}
    </Card>
  );
}

export function Profiles() {
  const { profiles, activeProfile, run, refreshProfiles } = useApp();
  const [editing, setEditing] = useState<Profile | null>(null);
  const [newName, setNewName] = useState<string | null>(null);
  const act = async (fn: () => Promise<unknown>, ok?: string) => { await run(fn, ok); await refreshProfiles(); };

  const exportP = async (p: Profile) => {
    const path = await save({ defaultPath: `${p.name}.json`, filters: [{ name: "CHROMA CORE profile", extensions: ["json"] }] });
    if (path) await act(() => api.exportProfile(p.id, path), "Profile exported");
  };
  const importP = async () => {
    const path = await open({ multiple: false, filters: [{ name: "CHROMA CORE profile", extensions: ["json"] }] });
    if (typeof path === "string") await act(() => api.importProfile(path), "Profile imported");
  };

  return (
    <div>
      <PageHeader
        title="Profiles"
        subtitle="Complete lighting setups you can switch, schedule, share and restore."
        right={<>
          <button className="btn-ghost" onClick={importP}><Upload size={15} /> Import</button>
          <button className="btn-ghost" onClick={() => act(api.restoreBuiltinProfiles, "Built-in profiles restored")}><RotateCcw size={15} /> Built-ins</button>
          <button className="btn-primary" onClick={() => setNewName("My profile")}><Plus size={15} /> New from current</button>
        </>}
      />
      <div className="grid grid-cols-2 gap-4 xl:grid-cols-3">
        {profiles.map((p) => {
          const active = p.id === activeProfile;
          const auto = p.auto.onStartup || p.auto.schedules.length > 0 || p.auto.processes.length > 0;
          return (
            <Card key={p.id} className={`p-4 animate-fade-up ${active ? "!border-violet-500/60 shadow-glow" : ""}`}>
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex items-center gap-2"><h3 className="truncate font-medium text-white">{p.name}</h3>{active && <Badge tone="violet">Active</Badge>}</div>
                  <p className="mt-0.5 line-clamp-1 text-xs text-zinc-500">{p.description || "—"}</p>
                </div>
                <div className="flex gap-1">{p.builtin && <Badge>Built-in</Badge>}{auto && <Badge tone="blue">Auto</Badge>}</div>
              </div>
              <div className="my-4">
                {p.lighting.globalSync ? <EffectPreview spec={p.lighting.globalSync} leds={36} className="h-3" id={`prof-${p.id}`} /> : <div className="flex h-3 items-center text-[11px] text-zinc-600">Per-device lighting ({Object.keys(p.lighting.devices).length})</div>}
              </div>
              <div className="flex items-center gap-1.5">
                <button className="btn-primary btn-sm" onClick={() => act(() => api.activateProfile(p.id), `${p.name} activated`)}><Play size={13} /> Activate</button>
                <button className="btn-ghost btn-sm" title="Edit" onClick={() => setEditing(p)}><Pencil size={13} /></button>
                <button className="btn-ghost btn-sm" title="Duplicate" onClick={() => act(() => api.duplicateProfile(p.id), "Duplicated")}><Copy size={13} /></button>
                <button className="btn-ghost btn-sm" title="Export" onClick={() => exportP(p)}><Download size={13} /></button>
                <button className="btn-ghost btn-sm ml-auto hover:!text-red-400" title="Delete" onClick={() => act(() => api.deleteProfile(p.id), "Deleted")}><Trash2 size={13} /></button>
              </div>
            </Card>
          );
        })}
      </div>
      <ServerProfiles />
      {editing && <Editor profile={editing} onClose={() => setEditing(null)} />}
      <Modal open={newName !== null} onClose={() => setNewName(null)} title="New profile from current lighting"
        footer={<><button className="btn-ghost" onClick={() => setNewName(null)}>Cancel</button><button className="btn-primary" disabled={!newName?.trim()} onClick={async () => { await act(() => api.createProfileFromCurrent(newName!, ""), "Profile created"); setNewName(null); }}>Create</button></>}>
        <Field label="Name"><input autoFocus className="input" value={newName ?? ""} onChange={(e) => setNewName(e.target.value)} /></Field>
      </Modal>
    </div>
  );
}
