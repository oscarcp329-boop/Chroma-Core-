import { useEffect, useRef } from "react";
import { frames, previewBus } from "../lib/bus";
import type { EffectSpec } from "../lib/types";

type C3 = [number, number, number];

function draw(canvas: HTMLCanvasElement | null, cols: C3[]) {
  if (!canvas) return;
  const dpr = window.devicePixelRatio || 1;
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (canvas.width !== w * dpr) { canvas.width = w * dpr; canvas.height = h * dpr; }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  const n = Math.max(cols.length, 1);
  const cell = w / n;
  const gap = cell > 6 ? 2 : cell > 3 ? 1 : 0;
  for (let i = 0; i < cols.length; i++) {
    const [r, g, b] = cols[i];
    ctx.fillStyle = `rgb(${r},${g},${b})`;
    ctx.shadowColor = `rgba(${r},${g},${b},.8)`;
    ctx.shadowBlur = Math.min(10, cell);
    ctx.beginPath();
    ctx.roundRect(i * cell + gap / 2, 0, Math.max(cell - gap, 1), h, Math.min(4, cell / 2));
    ctx.fill();
  }
}

/** Real frames being sent to a device (from the engine). */
export function LiveStrip({ deviceKey, className = "h-3" }: { deviceKey: string; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => frames.subscribe(deviceKey, (c) => draw(ref.current, c)), [deviceKey]);
  return <canvas ref={ref} className={`w-full ${className}`} />;
}

let seq = 0;
/** Effect preview computed by the Rust effects engine; only runs while visible. */
export function EffectPreview({ spec, leds = 32, className = "h-3", id }: { spec: EffectSpec; leds?: number; className?: string; id?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const pid = useRef(id ?? `pv-${++seq}`);
  const specRef = useRef(spec);
  specRef.current = spec;
  useEffect(() => previewBus.update(pid.current, spec), [spec]);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let unreg: (() => void) | null = null;
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !unreg) {
        unreg = previewBus.register({ id: pid.current, spec: specRef.current, leds, cb: (c) => draw(ref.current, c) });
      } else if (!e.isIntersecting && unreg) {
        unreg();
        unreg = null;
      }
    });
    io.observe(el);
    return () => { io.disconnect(); unreg?.(); };
  }, [leds]);
  return <canvas ref={ref} className={`w-full ${className}`} />;
}
