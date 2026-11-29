import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

export function TitleBar() {
  const w = getCurrentWindow();
  const btn = "flex h-9 w-11 items-center justify-center text-zinc-500 transition hover:bg-ink-700 hover:text-white";
  return (
    <div data-tauri-drag-region className="flex h-9 shrink-0 items-center justify-between border-b border-ink-800 bg-ink-950/90">
      <div data-tauri-drag-region className="flex items-center gap-2 pl-4 text-[11px] font-semibold tracking-[0.25em] text-zinc-500">
        <span className="h-2 w-2 rounded-full bg-gradient-to-r from-violet-500 to-azure-500" />
        CHROMA CORE
      </div>
      <div className="flex">
        <button className={btn} onClick={() => void w.minimize()} aria-label="Minimize"><Minus size={14} /></button>
        <button className={btn} onClick={() => void w.toggleMaximize()} aria-label="Maximize"><Square size={12} /></button>
        <button className={`${btn} hover:!bg-red-600`} onClick={() => void w.close()} aria-label="Close"><X size={15} /></button>
      </div>
    </div>
  );
}
