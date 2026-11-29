import { Cpu, Fan, Gamepad2, Headphones, Keyboard, Lightbulb, MemoryStick, Monitor, Mouse, Box, Speaker, HardDrive, Mic, Rows3, CircuitBoard, Puzzle } from "lucide-react";
import type { DeviceType } from "../lib/types";

export function DeviceIcon({ kind, size = 18 }: { kind: DeviceType; size?: number }) {
  const k = typeof kind === "string" ? kind : "other";
  const I =
    { motherboard: CircuitBoard, dram: MemoryStick, gpu: Monitor, cooler: Fan, ledStrip: Rows3, keyboard: Keyboard, mouse: Mouse, mousemat: Rows3,
      headset: Headphones, headsetStand: Headphones, gamepad: Gamepad2, light: Lightbulb, speaker: Speaker, virtual: Puzzle, storage: HardDrive,
      case: Box, microphone: Mic, accessory: Puzzle, keypad: Keyboard, other: Cpu }[k] ?? Cpu;
  return <I size={size} />;
}
