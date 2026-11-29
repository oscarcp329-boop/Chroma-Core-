// Mirrors the serde types of the Rust engine. See docs/IPC.md.

export interface Rgb { r: number; g: number; b: number }

export type DeviceType =
  | "motherboard" | "dram" | "gpu" | "cooler" | "ledStrip" | "keyboard" | "mouse" | "mousemat"
  | "headset" | "headsetStand" | "gamepad" | "light" | "speaker" | "virtual" | "storage" | "case"
  | "microphone" | "accessory" | "keypad" | { other: number };

export type ColorMode = "none" | "perLed" | "modeSpecific" | "random" | { other: number };
export type ZoneType = "single" | "linear" | "matrix" | { other: number };

export interface Mode {
  name: string; value: number; flags: number;
  speedMin: number; speedMax: number; brightnessMin: number; brightnessMax: number;
  colorsMin: number; colorsMax: number; speed: number; brightness: number; direction: number;
  colorMode: ColorMode; colors: Rgb[];
}

export interface Zone {
  name: string; zoneType: ZoneType; ledsMin: number; ledsMax: number; ledsCount: number;
  matrix: { height: number; width: number; map: number[] } | null;
  segments: { name: string; segmentType: number; startIdx: number; ledsCount: number }[];
  flags: number;
}

export interface Controller {
  index: number; deviceType: DeviceType; name: string; vendor: string; description: string;
  version: string; serial: string; location: string; activeMode: number;
  modes: Mode[]; zones: Zone[]; leds: { name: string; value: number }[]; colors: Rgb[];
  ledAltNames: string[]; flags: number;
}

export type Compatibility = "full" | "hardwareModesOnly" | "notControllable";
export type Drive = "unmanaged" | "globalSync" | "effect" | "static" | "hardwareMode" | "off";

export interface DeviceView {
  key: string; index: number; kind: DeviceType; kindLabel: string; name: string; vendor: string;
  description: string; version: string; serial: string; location: string; bus: string;
  ledCount: number; compatibility: Compatibility; directMode: number | null; controller: Controller;
  drive: Drive; status: string | null; hasRecovery: boolean;
}

export type Direction = "right" | "left" | "up" | "down" | "outward" | "inward";

export interface ColorStop { value: number; color: Rgb }
export interface MetricBinding { metric: string; stops: ColorStop[] }

export interface EffectParams {
  colors: Rgb[]; speed: number; intensity: number; size: number; brightness: number; saturation: number;
  direction: Direction; transitionMs: number; metric: MetricBinding | null; plugin: string | null;
}

export interface EffectSpec { kind: string; params: EffectParams }

export type EffectCategory = "basic" | "advanced" | "audio" | "sensor" | "screen" | "plugin";

export interface EffectView {
  id: string; name: string; category: EffectCategory; description: string;
  requires: "audio" | "sensors" | "screen" | null; uses: string[]; defaults: EffectParams;
  requiredPlugin: string | null; available: boolean; pluginId: string | null;
}

export interface HardwareModeSettings {
  mode: string; speed: number | null; brightness: number | null; direction: number | null; colors: Rgb[];
}

export type DeviceAssignment =
  | { type: "effect"; spec: EffectSpec }
  | { type: "zoneColors"; colors: Rgb[] }
  | { type: "hardwareMode"; settings: HardwareModeSettings }
  | { type: "off" };

export interface LightingState {
  globalSync: EffectSpec | null;
  syncExcluded: string[];
  devices: Record<string, DeviceAssignment>;
}

export type ConnectionStatus =
  | { state: "disconnected" }
  | { state: "connecting"; address: string; attempt: number }
  | { state: "connected"; address: string; protocol: number }
  | { state: "error"; address: string; message: string; retryInMs: number | null };

export interface DeviceFrame { key: string; colors: [number, number, number][] }

export type EngineEvent =
  | { type: "status"; payload: ConnectionStatus }
  | { type: "devicesChanged" }
  | { type: "lightingChanged"; payload: { activeProfile: string | null } }
  | { type: "frames"; payload: DeviceFrame[] }
  | { type: "error"; payload: string };

export interface Conflict { process: string; product: string; advice: string }

export interface ScheduleRule { days: number[]; start: string; end: string }
export interface AutoActivation { onStartup: boolean; schedules: ScheduleRule[]; processes: string[] }

export interface Profile {
  id: string; name: string; description: string; builtin: boolean; lighting: LightingState;
  auto: AutoActivation; createdAt: string; updatedAt: string;
}

export interface EngineSettings {
  host: string; port: number; clientName: string; autoConnect: boolean; fps: number;
  deviceFps: Record<string, number>; restoreOnExit: boolean;
}

export interface UiSettings { closeToTray: boolean; startMinimized: boolean }

export interface Metric { id: string; label: string; unit: string; value: number | null; source: string | null; note: string | null }
export interface MonitorSettings { lhmEnabled: boolean; lhmUrl: string; intervalMs: number }

export interface AudioFeatures { active: boolean; level: number; bass: number; mid: number; treble: number; bands: number[]; beat: boolean }
export type AudioSourceKind = "loopback" | "input";
export interface AudioDeviceInfo { name: string; kind: AudioSourceKind; isDefault: boolean }
export interface AudioSettings { enabled: boolean; device: string | null; kind: AudioSourceKind | null; gain: number; smoothing: number }
export interface AudioStatus { running: boolean; device: string | null; kind: AudioSourceKind | null; sampleRate: number | null; error: string | null; loopbackSupported: boolean }

export interface PermissionInfo { id: string; description: string }
export interface PluginListing {
  id: string; name: string; description: string; author: string; version: string; builtin: boolean;
  installed: boolean; permissions: PermissionInfo[]; compatibility: string; requires: string[];
  previewEffect: string | null; screenshot: string | null; hasSettings: boolean; error: string | null;
}
export interface PackagePreview {
  manifest: { id: string; name: string; description: string; author: string; version: string; api: string; entrySha256: string; license?: string | null; homepage?: string | null };
  permissions: PermissionInfo[]; files: string[]; totalBytes: number;
}

export interface AppInfo { version: string; platform: string; dataDir: string; pluginApi: string; maxSdkProtocol: number }
export interface StatusView { connection: ConnectionStatus; protocol: number | null; conflicts: Conflict[] }
