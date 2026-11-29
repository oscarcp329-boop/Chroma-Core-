use super::Permission::{self, *};

pub const EFFECTS: &str = "com.chromacore.effects";
pub const HW_MONITOR: &str = "com.chromacore.hwmonitor";
pub const AUDIO: &str = "com.chromacore.audio";
pub const GAME_SYNC: &str = "com.chromacore.gamesync";
pub const AMBIENT: &str = "com.chromacore.ambient";
pub const TEMP_SYNC: &str = "com.chromacore.tempsync";
pub const SCHEDULER: &str = "com.chromacore.scheduler";
pub const CUSTOM_EFFECTS: &str = "com.chromacore.custom-effects";

pub struct BuiltinPlugin {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub permissions: &'static [Permission],
    pub compatibility: &'static str,
    pub requires: &'static [&'static str],
    pub default_installed: bool,
    pub preview_effect: Option<&'static str>,
    pub has_settings: bool,
}

pub const BUILTINS: &[BuiltinPlugin] = &[
    BuiltinPlugin {
        id: EFFECTS,
        name: "Effects Plugin",
        description: "Advanced effects pack: Meteor, Fire, Aurora, Twinkle, Spectrum, Ripple, Gradient Wave, Dual Color Wave and Matrix.",
        permissions: &[EffectsRender],
        compatibility: "Any device with a Direct (per-LED) mode",
        requires: &[],
        default_installed: true,
        preview_effect: Some("fire"),
        has_settings: false,
    },
    BuiltinPlugin {
        id: HW_MONITOR,
        name: "Hardware Monitor Plugin",
        description: "CPU/GPU temperature and load, RAM usage. Sources: sysinfo, NVIDIA NVML, optional LibreHardwareMonitor.",
        permissions: &[SensorsRead],
        compatibility: "Windows 10/11 · NVIDIA GPUs via NVML · CPU temperature needs LibreHardwareMonitor",
        requires: &[],
        default_installed: true,
        preview_effect: None,
        has_settings: true,
    },
    BuiltinPlugin {
        id: AUDIO,
        name: "Audio Visualizer Plugin",
        description: "Captures system audio (WASAPI loopback) or a microphone and drives Bass Reactive, Spectrum, Equalizer, Music Wave and Audio Pulse.",
        permissions: &[AudioRead],
        compatibility: "Windows (WASAPI) for system audio; any OS for input devices",
        requires: &[],
        default_installed: false,
        preview_effect: Some("audio_spectrum"),
        has_settings: true,
    },
    BuiltinPlugin {
        id: GAME_SYNC,
        name: "Game Sync Plugin",
        description: "Activates a profile while a chosen game (executable) is running and restores the previous one on exit.",
        permissions: &[ProcessList],
        compatibility: "Any game; detection by process name",
        requires: &[],
        default_installed: true,
        preview_effect: Some("wave"),
        has_settings: false,
    },
    BuiltinPlugin {
        id: AMBIENT,
        name: "Ambient Lighting Plugin",
        description: "Samples the top edge of your primary monitor and mirrors it on your LEDs.",
        permissions: &[ScreenCapture],
        compatibility: "Windows · primary monitor · GDI capture (exclusive fullscreen games may appear black)",
        requires: &[],
        default_installed: false,
        preview_effect: Some("aurora"),
        has_settings: false,
    },
    BuiltinPlugin {
        id: TEMP_SYNC,
        name: "Temperature Sync Plugin",
        description: "Sensor Reactive effect: map any real sensor to colours with your own thresholds (e.g. blue → yellow → red).",
        permissions: &[SensorsRead],
        compatibility: "Requires Hardware Monitor and a sensor that is actually readable",
        requires: &[HW_MONITOR],
        default_installed: true,
        preview_effect: None,
        has_settings: false,
    },
    BuiltinPlugin {
        id: SCHEDULER,
        name: "Profile Scheduler",
        description: "Activates profiles automatically by day of week and time range.",
        permissions: &[],
        compatibility: "All systems",
        requires: &[],
        default_installed: true,
        preview_effect: None,
        has_settings: false,
    },
    BuiltinPlugin {
        id: CUSTOM_EFFECTS,
        name: "Custom Effects Plugin",
        description: "Runtime for third-party effects: sandboxed WebAssembly modules installed from .ccplugin packages.",
        permissions: &[EffectsRender],
        compatibility: "Plugin API 1.x packages",
        requires: &[],
        default_installed: false,
        preview_effect: Some("ripple"),
        has_settings: false,
    },
];
