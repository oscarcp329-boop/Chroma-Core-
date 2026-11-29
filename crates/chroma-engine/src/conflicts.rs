//! Detect other RGB software that may fight OpenRGB for the same devices.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub process: String,
    pub product: &'static str,
    pub advice: &'static str,
}

const KNOWN: &[(&str, &str)] = &[
    ("armourycrate.exe", "ASUS Armoury Crate"),
    ("lightingservice.exe", "ASUS Aura Lighting Service"),
    ("auraservice.exe", "ASUS Aura"),
    ("mysticlight.exe", "MSI Mystic Light"),
    ("msi.centralserver.exe", "MSI Center"),
    ("msi_center.exe", "MSI Center"),
    ("icue.exe", "Corsair iCUE"),
    ("signalrgb.exe", "SignalRGB"),
    ("razer synapse 3.exe", "Razer Synapse"),
    ("razerappengine.exe", "Razer Synapse"),
    ("rzchromasdkservice.exe", "Razer Chroma SDK"),
    ("lghub.exe", "Logitech G HUB"),
    ("lghub_agent.exe", "Logitech G HUB"),
    ("rgbfusion.exe", "Gigabyte RGB Fusion"),
    ("gcc.exe", "Gigabyte Control Center"),
    ("nzxt cam.exe", "NZXT CAM"),
    ("l-connect 3.exe", "Lian Li L-Connect"),
    ("trident z lighting control.exe", "G.Skill Trident Z Lighting Control"),
    ("t-force blitz.exe", "T-Force Blitz"),
    ("polychrome rgb.exe", "ASRock Polychrome"),
    ("steelseriesgg.exe", "SteelSeries GG"),
];

pub fn detect(sys: &sysinfo::System) -> Vec<Conflict> {
    let mut out: Vec<Conflict> = Vec::new();
    for p in sys.processes().values() {
        let name = p.name().to_string_lossy().to_ascii_lowercase();
        if let Some((_, product)) = KNOWN.iter().find(|(exe, _)| *exe == name) {
            if !out.iter().any(|c| c.product == *product) {
                out.push(Conflict {
                    process: p.name().to_string_lossy().into_owned(),
                    product,
                    advice: "Close it or disable its lighting control: two programs writing to the same controller cause flicker and lost settings.",
                });
            }
        }
    }
    out
}

/// Lowercase names of every running process (for Game Sync).
pub fn running_processes(sys: &sysinfo::System) -> std::collections::HashSet<String> {
    sys.processes().values().map(|p| p.name().to_string_lossy().to_ascii_lowercase()).collect()
}
