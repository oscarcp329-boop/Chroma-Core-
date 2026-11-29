import { invoke } from "@tauri-apps/api/core";
import type * as T from "./types";

// Thin typed wrappers over the Tauri commands (src-tauri/src/commands.rs).
export const api = {
  appInfo: () => invoke<T.AppInfo>("app_info"),
  status: () => invoke<T.StatusView>("get_status"),
  connectNow: () => invoke<void>("connect_now"),
  engineSettings: () => invoke<T.EngineSettings>("get_engine_settings"),
  setEngineSettings: (settings: T.EngineSettings) => invoke<T.EngineSettings>("set_engine_settings", { settings }),
  uiSettings: () => invoke<T.UiSettings>("get_ui_settings"),
  setUiSettings: (settings: T.UiSettings) => invoke<void>("set_ui_settings", { settings }),

  devices: () => invoke<T.DeviceView[]>("list_devices"),
  rescan: () => invoke<void>("rescan_devices"),
  setAssignment: (key: string, assignment: T.DeviceAssignment | null) => invoke<void>("set_assignment", { key, assignment }),
  setGlobalSync: (spec: T.EffectSpec | null) => invoke<void>("set_global_sync", { spec }),
  setSyncMember: (key: string, member: boolean) => invoke<void>("set_sync_member", { key, member }),
  resizeZone: (key: string, zone: number, size: number) => invoke<void>("resize_zone", { key, zone, size }),
  saveModeToDevice: (key: string) => invoke<void>("save_mode_to_device", { key }),
  restoreRecovery: (keys: string[] | null) => invoke<number>("restore_recovery", { keys }),
  captureRecovery: () => invoke<number>("capture_recovery"),

  effects: () => invoke<T.EffectView[]>("list_effects"),
  previewBatch: (requests: { id: string; spec: T.EffectSpec; leds: number }[]) =>
    invoke<([number, number, number][] | null)[]>("preview_batch", { requests }),
  lighting: () => invoke<{ lighting: T.LightingState; activeProfile: string | null }>("get_lighting"),

  profiles: () => invoke<T.Profile[]>("list_profiles"),
  saveProfile: (profile: T.Profile) => invoke<T.Profile>("save_profile", { profile }),
  createProfileFromCurrent: (name: string, description: string) => invoke<T.Profile>("create_profile_from_current", { name, description }),
  duplicateProfile: (id: string) => invoke<T.Profile>("duplicate_profile", { id }),
  deleteProfile: (id: string) => invoke<void>("delete_profile", { id }),
  activateProfile: (id: string) => invoke<void>("activate_profile", { id }),
  exportProfile: (id: string, path: string) => invoke<void>("export_profile", { id, path }),
  importProfile: (path: string) => invoke<T.Profile>("import_profile", { path }),
  restoreBuiltinProfiles: () => invoke<void>("restore_builtin_profiles"),
  serverProfiles: () => invoke<string[]>("list_server_profiles"),
  loadServerProfile: (name: string) => invoke<void>("load_server_profile", { name }),
  saveServerProfile: (name: string) => invoke<void>("save_server_profile", { name }),
  deleteServerProfile: (name: string) => invoke<void>("delete_server_profile", { name }),

  metrics: () => invoke<T.Metric[]>("get_metrics"),
  monitorSettings: () => invoke<T.MonitorSettings>("get_monitor_settings"),
  setMonitorSettings: (settings: T.MonitorSettings) => invoke<T.MonitorSettings>("set_monitor_settings", { settings }),

  audioDevices: () => invoke<T.AudioDeviceInfo[]>("list_audio_devices"),
  audioStatus: () => invoke<T.AudioStatus>("get_audio_status"),
  audioSettings: () => invoke<T.AudioSettings>("get_audio_settings"),
  setAudioSettings: (settings: T.AudioSettings) => invoke<void>("set_audio_settings", { settings }),

  plugins: () => invoke<T.PluginListing[]>("list_plugins"),
  setPluginInstalled: (id: string, installed: boolean) => invoke<void>("set_plugin_installed", { id, installed }),
  inspectPlugin: (path: string) => invoke<T.PackagePreview>("inspect_plugin_package", { path }),
  installPlugin: (path: string, permissions: string[]) => invoke<T.PluginListing>("install_plugin_package", { path, permissions }),
  uninstallPlugin: (id: string) => invoke<void>("uninstall_plugin", { id }),
  pluginScreenshot: (id: string) => invoke<string | null>("plugin_screenshot", { id }),
};

export function errText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
