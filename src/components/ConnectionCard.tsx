import { Plug, RefreshCw, Server } from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/store";
import { Badge, Card } from "./ui";

export function ConnectionCard() {
  const { status, protocol, run, devices, go } = useApp();
  const connected = status.state === "connected";
  return (
    <Card className="relative overflow-hidden p-5">
      <div className="pointer-events-none absolute -right-16 -top-16 h-48 w-48 rounded-full bg-violet-600/10 blur-3xl" />
      <div className="flex items-start gap-4">
        <div className={`rounded-2xl border p-3 ${connected ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300" : "border-ink-600 bg-ink-800 text-zinc-400"}`}>
          <Server size={22} />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="font-display text-lg font-semibold text-white">OpenRGB SDK Server</h3>
            {connected ? <Badge tone="green">Connected</Badge> : status.state === "connecting" ? <Badge tone="amber">Connecting · attempt {status.attempt}</Badge> : <Badge tone="red">Not connected</Badge>}
          </div>
          <p className="mt-1 text-sm text-zinc-400">
            {connected && <>Talking to <span className="font-mono text-zinc-200">{status.address}</span> using SDK protocol v{protocol}. {devices.length} device(s) reported.</>}
            {status.state === "error" && <>Could not reach <span className="font-mono text-zinc-200">{status.address}</span>: {status.message}.{status.retryInMs ? ` Retrying in ${Math.round(status.retryInMs / 1000)} s.` : ""}</>}
            {status.state === "connecting" && <>Connecting to <span className="font-mono text-zinc-200">{status.address}</span>…</>}
            {status.state === "disconnected" && <>Automatic connection is off.</>}
          </p>
          {!connected && (
            <ol className="mt-3 list-decimal space-y-1 pl-5 text-xs text-zinc-500">
              <li>Install OpenRGB 0.9 or newer from openrgb.org and run it once as administrator so it can detect SMBus devices (RAM, motherboard).</li>
              <li>In OpenRGB open <b className="text-zinc-300">SDK Server</b> and press <b className="text-zinc-300">Start Server</b> (port 6742), or launch it with <code className="text-zinc-300">--server --startminimized</code>.</li>
              <li>Close other RGB software (Mystic Light, iCUE, Armoury Crate…) so it doesn't fight for the same controllers.</li>
            </ol>
          )}
        </div>
        <div className="flex shrink-0 gap-2">
          {connected ? (
            <button className="btn-ghost" onClick={() => run(api.rescan, "Device list refreshed")}><RefreshCw size={15} /> Rescan</button>
          ) : (
            <button className="btn-primary" onClick={() => run(api.connectNow)}><Plug size={15} /> Connect</button>
          )}
          <button className="btn-ghost" onClick={() => go("settings")}>Settings</button>
        </div>
      </div>
    </Card>
  );
}
