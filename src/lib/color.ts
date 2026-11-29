import type { Rgb } from "./types";

export const rgb = (r: number, g: number, b: number): Rgb => ({ r, g, b });
const h2 = (n: number) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
export const toHex = (c: Rgb) => `#${h2(c.r)}${h2(c.g)}${h2(c.b)}`.toUpperCase();
export function fromHex(s: string): Rgb | null {
  let h = s.trim().replace(/^#/, "");
  if (h.length === 3) h = h.split("").map((c) => c + c).join("");
  if (!/^[0-9a-fA-F]{6}$/.test(h)) return null;
  const v = parseInt(h, 16);
  return { r: (v >> 16) & 255, g: (v >> 8) & 255, b: v & 255 };
}
export const css = (c: Rgb | [number, number, number]) =>
  Array.isArray(c) ? `rgb(${c[0]},${c[1]},${c[2]})` : `rgb(${c.r},${c.g},${c.b})`;
export const gradientCss = (cols: Rgb[]) =>
  cols.length === 0 ? "linear-gradient(90deg,#7C3AED,#2563EB)" : cols.length === 1 ? css(cols[0]) : `linear-gradient(90deg,${cols.map(css).join(",")})`;
export const SWATCHES = ["#FF1744", "#FF6A00", "#FFD600", "#00E676", "#00E5FF", "#2563EB", "#7C3AED", "#EC4899", "#FFFFFF", "#E6E6F0", "#FFB86B", "#000000"];
