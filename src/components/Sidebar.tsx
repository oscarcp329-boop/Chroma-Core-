import { Activity, AudioLines, Cpu, LayoutDashboard, Layers, Puzzle, Settings, Sparkles } from "lucide-react";
import { useApp, type Page } from "../lib/store";

const NAV: { id: Page; label: string; icon: typeof Cpu }[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "devices", label: "Devices", icon: Cpu },
  { id: "lighting", label: "Lighting & Effects", icon: Sparkles },
  { id: "profiles", label: "Profiles", icon: Layers },
  { id: "monitor", label: "Hardware Monitor", icon: Activity },
  { id: "audio", label: "Audio Reactive", icon: AudioLines },
  { id: "plugins", label: "Plugin Store", icon: Puzzle },
  { id: "settings", label: "Settings", icon: Settings },
];

export function Sidebar() {
  const { page, go, status, devices, protocol } = useApp();
  const dot =
    status.state === "connected" ? "bg-emerald-400" : status.state === "connecting" ? "bg-amber-400 animate-pulse-dot" : status.state === "error" ? "bg-red-500" : "bg-zinc-600";
  const label =
    status.state === "connected" ? `OpenRGB · protocol ${protocol}` : status.state === "connecting" ? "Connecting…" : status.state === "error" ? "Not connected" : "Disconnected";
  return (
    <aside className="flex w-60 shrink-0 flex-col border-r border-ink-800 bg-ink-950/70 px-3 py-5">
      <div className="mb-7 flex items-center gap-3 px-2">
        <div className="relative h-9 w-9 rounded-xl bg-gradient-to-br from-violet-600 to-azure-600 p-[2px] shadow-glow">
          <div className="flex h-full w-full items-center justify-center rounded-[10px] bg-ink-900">
            <div className="h-3 w-3 rounded-full bg-white shadow-[0_0_12px_4px_rgba(139,92,246,.7)]" />
          </div>
        </div>
        <div>
          <div className="font-display text-[15px] font-bold tracking-wide text-white">CHROMA CORE</div>
          <div className="text-[10px] uppercase tracking-[0.2em] text-zinc-500">RGB Control</div>
        </div>
      </div>
      <nav className="flex-1 space-y-1">
        {NAV.map(({ id, label: l, icon: I }) => {
          const active = page === id;
          return (
            <button
              key={id}
              onClick={() => go(id)}
              className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm transition ${
                active ? "bg-gradient-to-r from-violet-600/20 to-azure-600/5 text-white" : "text-zinc-400 hover:bg-ink-800 hover:text-zinc-100"
              }`}
            >
              {active && <span className="absolute left-0 top-2 bottom-2 w-[3px] rounded-full bg-gradient-to-b from-violet-500 to-azure-500" />}
              <I size={17} className={active ? "text-violet-300" : "text-zinc-500 group-hover:text-zinc-300"} />
              {l}
              {id === "devices" && devices.length > 0 && <span className="ml-auto rounded-md bg-ink-700 px-1.5 text-[11px] text-zinc-300">{devices.length}</span>}
            </button>
          );
        })}
      </nav>
      <button onClick={() => go("settings")} className="mt-4 flex items-center gap-2.5 rounded-xl border border-ink-700 bg-ink-850 px-3 py-2.5 text-left hover:border-ink-600">
        <span className={`h-2 w-2 shrink-0 rounded-full ${dot}`} />
        <span className="truncate text-xs text-zinc-400">{label}</span>
      </button>
    </aside>
  );
}
