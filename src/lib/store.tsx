import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, errText } from "./api";
import { frames } from "./bus";
import type * as T from "./types";

export type Page = "dashboard" | "devices" | "lighting" | "profiles" | "monitor" | "audio" | "plugins" | "settings";

interface Toast { id: number; kind: "ok" | "error" | "info"; text: string }

interface Ctx {
  page: Page;
  go: (p: Page, focus?: string) => void;
  focus: string | null;
  status: T.ConnectionStatus;
  protocol: number | null;
  conflicts: T.Conflict[];
  devices: T.DeviceView[];
  lighting: T.LightingState;
  activeProfile: string | null;
  effects: T.EffectView[];
  plugins: T.PluginListing[];
  profiles: T.Profile[];
  metrics: T.Metric[];
  toasts: Toast[];
  toast: (kind: Toast["kind"], text: string) => void;
  /** Run an action, toast its error, refresh relevant state. */
  run: <R>(fn: () => Promise<R>, ok?: string) => Promise<R | undefined>;
  refresh: () => Promise<void>;
  refreshPlugins: () => Promise<void>;
  refreshProfiles: () => Promise<void>;
}

const C = createContext<Ctx | null>(null);
export const useApp = () => {
  const c = useContext(C);
  if (!c) throw new Error("no app context");
  return c;
};

const EMPTY: T.LightingState = { globalSync: null, syncExcluded: [], devices: {} };

export function AppProvider({ children }: { children: ReactNode }) {
  const [page, setPage] = useState<Page>("dashboard");
  const [focus, setFocus] = useState<string | null>(null);
  const [status, setStatus] = useState<T.ConnectionStatus>({ state: "disconnected" });
  const [protocol, setProtocol] = useState<number | null>(null);
  const [conflicts, setConflicts] = useState<T.Conflict[]>([]);
  const [devices, setDevices] = useState<T.DeviceView[]>([]);
  const [lighting, setLighting] = useState<T.LightingState>(EMPTY);
  const [activeProfile, setActiveProfile] = useState<string | null>(null);
  const [effects, setEffects] = useState<T.EffectView[]>([]);
  const [plugins, setPlugins] = useState<T.PluginListing[]>([]);
  const [profiles, setProfiles] = useState<T.Profile[]>([]);
  const [metrics, setMetrics] = useState<T.Metric[]>([]);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const tid = useRef(0);

  const toast = useCallback((kind: Toast["kind"], text: string) => {
    const id = ++tid.current;
    setToasts((t) => [...t.slice(-3), { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "error" ? 6500 : 3200);
  }, []);

  const refreshDevices = useCallback(async () => setDevices(await api.devices()), []);
  const refreshLighting = useCallback(async () => {
    const l = await api.lighting();
    setLighting(l.lighting);
    setActiveProfile(l.activeProfile);
  }, []);
  const refreshPlugins = useCallback(async () => {
    const [p, e] = await Promise.all([api.plugins(), api.effects()]);
    setPlugins(p);
    setEffects(e);
  }, []);
  const refreshProfiles = useCallback(async () => setProfiles(await api.profiles()), []);
  const refresh = useCallback(async () => {
    const s = await api.status();
    setStatus(s.connection);
    setProtocol(s.protocol);
    setConflicts(s.conflicts);
    await Promise.all([refreshDevices(), refreshLighting(), refreshPlugins(), refreshProfiles()]);
    setMetrics(await api.metrics());
  }, [refreshDevices, refreshLighting, refreshPlugins, refreshProfiles]);

  useEffect(() => {
    void refresh();
    const un: Promise<() => void>[] = [
      listen<T.EngineEvent>("engine", ({ payload: ev }) => {
        switch (ev.type) {
          case "status":
            setStatus(ev.payload);
            if (ev.payload.state === "connected") setProtocol(ev.payload.protocol);
            break;
          case "devicesChanged":
            void refreshDevices();
            break;
          case "lightingChanged":
            setActiveProfile(ev.payload.activeProfile);
            void refreshLighting();
            break;
          case "frames":
            frames.publish(ev.payload);
            break;
          case "error":
            toast("error", ev.payload);
            break;
        }
      }),
      listen<T.Metric[]>("metrics", ({ payload }) => setMetrics(payload)),
      listen<T.Conflict[]>("conflicts", ({ payload }) => setConflicts(payload)),
    ];
    return () => un.forEach((p) => void p.then((f) => f()));
  }, [refresh, refreshDevices, refreshLighting, toast]);

  const run = useCallback(
    async <R,>(fn: () => Promise<R>, ok?: string) => {
      try {
        const r = await fn();
        if (ok) toast("ok", ok);
        return r;
      } catch (e) {
        toast("error", errText(e));
        return undefined;
      } finally {
        void refreshDevices();
        void refreshLighting();
      }
    },
    [toast, refreshDevices, refreshLighting],
  );

  const go = useCallback((p: Page, f?: string) => {
    setPage(p);
    setFocus(f ?? null);
  }, []);

  const value = useMemo(
    () => ({ page, go, focus, status, protocol, conflicts, devices, lighting, activeProfile, effects, plugins, profiles, metrics, toasts, toast, run, refresh, refreshPlugins, refreshProfiles }),
    [page, go, focus, status, protocol, conflicts, devices, lighting, activeProfile, effects, plugins, profiles, metrics, toasts, toast, run, refresh, refreshPlugins, refreshProfiles],
  );
  return <C.Provider value={value}>{children}</C.Provider>;
}
