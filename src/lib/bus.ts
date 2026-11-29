// Lightweight pub/sub for high-frequency data that must not re-render React trees.
import { api } from "./api";
import type { DeviceFrame, EffectSpec } from "./types";

type FrameCb = (colors: [number, number, number][]) => void;
const frameSubs = new Map<string, Set<FrameCb>>();
const lastFrames = new Map<string, [number, number, number][]>();

export const frames = {
  publish(list: DeviceFrame[]) {
    for (const f of list) {
      lastFrames.set(f.key, f.colors);
      frameSubs.get(f.key)?.forEach((cb) => cb(f.colors));
    }
  },
  subscribe(key: string, cb: FrameCb) {
    if (!frameSubs.has(key)) frameSubs.set(key, new Set());
    frameSubs.get(key)!.add(cb);
    const last = lastFrames.get(key);
    if (last) cb(last);
    return () => {
      frameSubs.get(key)?.delete(cb);
    };
  },
};

// Batched effect previews rendered by the real Rust effects engine.
interface Preview { id: string; spec: EffectSpec; leds: number; cb: FrameCb }
const previews = new Map<string, Preview>();
let running = false;

async function loop() {
  running = true;
  while (previews.size > 0) {
    const list = [...previews.values()];
    try {
      const out = await api.previewBatch(list.map(({ id, spec, leds }) => ({ id, spec, leds })));
      out.forEach((c, i) => c && list[i].cb(c));
    } catch {
      /* preview errors are non-fatal (e.g. plugin removed) */
    }
    await new Promise((r) => setTimeout(r, 50));
  }
  running = false;
}

export const previewBus = {
  register(p: Preview) {
    previews.set(p.id, p);
    if (!running) void loop();
    return () => {
      previews.delete(p.id);
    };
  },
  update(id: string, spec: EffectSpec) {
    const p = previews.get(id);
    if (p) p.spec = spec;
  },
};
