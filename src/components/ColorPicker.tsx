import { useEffect, useState } from "react";
import { HexColorPicker } from "react-colorful";
import { fromHex, SWATCHES, toHex } from "../lib/color";
import type { Rgb } from "../lib/types";

/** HSV picker + HEX + RGB inputs + swatches. */
export function ColorPicker({ value, onChange }: { value: Rgb; onChange: (c: Rgb) => void }) {
  const [hex, setHex] = useState(toHex(value));
  useEffect(() => setHex(toHex(value)), [value]);
  const setChan = (k: keyof Rgb, v: string) => {
    const n = Math.max(0, Math.min(255, Number(v) || 0));
    onChange({ ...value, [k]: n });
  };
  return (
    <div className="space-y-3">
      <HexColorPicker color={toHex(value)} onChange={(h) => { const c = fromHex(h); if (c) onChange(c); }} />
      <div className="grid grid-cols-[1.4fr_1fr_1fr_1fr] gap-2">
        <label>
          <span className="label">HEX</span>
          <input
            className="input mt-1 font-mono uppercase"
            value={hex}
            maxLength={7}
            onChange={(e) => { setHex(e.target.value); const c = fromHex(e.target.value); if (c) onChange(c); }}
            onBlur={() => setHex(toHex(value))}
          />
        </label>
        {(["r", "g", "b"] as const).map((k) => (
          <label key={k}>
            <span className="label">{k.toUpperCase()}</span>
            <input className="input mt-1 font-mono" type="number" min={0} max={255} value={value[k]} onChange={(e) => setChan(k, e.target.value)} />
          </label>
        ))}
      </div>
      <div className="flex flex-wrap gap-1.5">
        {SWATCHES.map((s) => (
          <button
            key={s}
            title={s}
            onClick={() => { const c = fromHex(s); if (c) onChange(c); }}
            className={`h-6 w-6 rounded-md border transition hover:scale-110 ${toHex(value) === s ? "border-white" : "border-ink-500"}`}
            style={{ background: s }}
          />
        ))}
      </div>
    </div>
  );
}

/** Swatch button that opens a picker popover. */
export function ColorSwatch({ value, onChange, onRemove, size = "h-9 w-9" }: { value: Rgb; onChange: (c: Rgb) => void; onRemove?: () => void; size?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <button
        className={`${size} rounded-xl border border-ink-500 shadow-inner transition hover:scale-105`}
        style={{ background: toHex(value) }}
        onClick={() => setOpen(!open)}
        title={toHex(value)}
      />
      {open && (
        <>
          <div className="fixed inset-0 z-40" onMouseDown={() => setOpen(false)} />
          <div className="card absolute left-0 top-11 z-50 w-72 p-3 animate-fade-up">
            <ColorPicker value={value} onChange={onChange} />
            {onRemove && (
              <button className="btn-danger btn-sm mt-3 w-full" onClick={() => { onRemove(); setOpen(false); }}>
                Remove colour
              </button>
            )}
          </div>
        </>
      )}
    </div>
  );
}
