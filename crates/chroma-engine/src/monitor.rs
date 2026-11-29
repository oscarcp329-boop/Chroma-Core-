//! Hardware monitor. Every value comes from a real source; when no source
//! can provide a metric it is reported as unavailable with the reason.
//!
//! Sources:
//! * `sysinfo`  – CPU usage, RAM usage, CPU temperature where the OS exposes it.
//! * NVML       – NVIDIA GPU temperature / usage (ships with the NVIDIA driver).
//! * LibreHardwareMonitor web server (opt-in, `http://127.0.0.1:8085/data.json`)
//!   – CPU package temperature on Windows, AMD/Intel GPU sensors.
//! * FPS        – no source integrated yet (PresentMon planned), always unavailable.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub value: Option<f32>,
    pub source: Option<String>,
    /// Why the value is missing, when it is.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitorSettings {
    pub lhm_enabled: bool,
    pub lhm_url: String,
    pub interval_ms: u64,
}

impl MonitorSettings {
    pub fn normalized(mut self) -> Self {
        if self.lhm_url.is_empty() {
            self.lhm_url = "http://127.0.0.1:8085/data.json".into();
        }
        // Only loopback URLs: the monitor must never talk to remote hosts.
        let ok = self.lhm_url.starts_with("http://127.0.0.1:") || self.lhm_url.starts_with("http://localhost:");
        if !ok {
            self.lhm_url = "http://127.0.0.1:8085/data.json".into();
        }
        self.interval_ms = self.interval_ms.clamp(500, 10_000);
        if self.interval_ms == 0 {
            self.interval_ms = 1000;
        }
        self
    }
}

#[derive(Clone, Default)]
pub struct MonitorHub {
    metrics: Arc<RwLock<Vec<Metric>>>,
    settings: Arc<RwLock<MonitorSettings>>,
}

impl MonitorHub {
    pub fn snapshot(&self) -> Vec<Metric> {
        self.metrics.read().map(|m| m.clone()).unwrap_or_default()
    }

    /// Only metrics that have a real value, for effects.
    pub fn values(&self) -> HashMap<String, f32> {
        self.snapshot().into_iter().filter_map(|m| m.value.map(|v| (m.id.to_string(), v))).collect()
    }

    pub fn settings(&self) -> MonitorSettings {
        self.settings.read().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_settings(&self, s: MonitorSettings) {
        if let Ok(mut g) = self.settings.write() {
            *g = s.normalized();
        }
    }

    /// Start the polling thread.
    pub fn start(&self) {
        let hub = self.clone();
        std::thread::Builder::new()
            .name("chroma-monitor".into())
            .spawn(move || {
                let mut sys = sysinfo::System::new();
                let mut comps = sysinfo::Components::new_with_refreshed_list();
                let nvml = nvml_wrapper::Nvml::init().map_err(|e| e.to_string());
                loop {
                    let settings = hub.settings();
                    let m = collect(&mut sys, &mut comps, nvml.as_ref(), &settings);
                    if let Ok(mut g) = hub.metrics.write() {
                        *g = m;
                    }
                    std::thread::sleep(Duration::from_millis(settings.interval_ms.max(500)));
                }
            })
            .expect("spawn monitor thread");
    }
}

fn metric(id: &'static str, label: &'static str, unit: &'static str) -> Metric {
    Metric { id, label, unit, value: None, source: None, note: None }
}

fn set(m: &mut Metric, v: f32, src: &str) {
    if v.is_finite() {
        m.value = Some(v);
        m.source = Some(src.into());
        m.note = None;
    }
}

fn collect(
    sys: &mut sysinfo::System,
    comps: &mut sysinfo::Components,
    nvml: Result<&nvml_wrapper::Nvml, &String>,
    s: &MonitorSettings,
) -> Vec<Metric> {
    let mut cpu_usage = metric("cpu.usage", "CPU usage", "%");
    let mut cpu_temp = metric("cpu.temp", "CPU temperature", "°C");
    let mut gpu_temp = metric("gpu.temp", "GPU temperature", "°C");
    let mut gpu_usage = metric("gpu.usage", "GPU usage", "%");
    let mut ram_usage = metric("ram.usage", "RAM usage", "%");
    let mut fps = metric("fps", "FPS", "fps");

    sys.refresh_cpu_usage();
    sys.refresh_memory();
    set(&mut cpu_usage, sys.global_cpu_usage(), "sysinfo");
    if sys.total_memory() > 0 {
        set(&mut ram_usage, sys.used_memory() as f32 / sys.total_memory() as f32 * 100.0, "sysinfo");
    }

    comps.refresh();
    let cpu_comp = comps.iter().find(|c| {
        let l = c.label().to_ascii_lowercase();
        ["package", "tctl", "tdie", "cpu"].iter().any(|k| l.contains(k))
    });
    if let Some(c) = cpu_comp {
        let t = c.temperature();
        if t > 0.0 && t < 150.0 {
            set(&mut cpu_temp, t, &format!("sysinfo ({})", c.label()));
        }
    }
    if cpu_temp.value.is_none() {
        cpu_temp.note = Some(if cfg!(windows) {
            "Windows does not expose CPU temperature to user applications. Run LibreHardwareMonitor with its web server enabled and turn on the LHM source.".into()
        } else {
            "No CPU temperature sensor exposed by the OS.".into()
        });
    }

    match nvml {
        Ok(nv) => match nv.device_by_index(0) {
            Ok(dev) => {
                if let Ok(t) = dev.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu) {
                    set(&mut gpu_temp, t as f32, "NVIDIA NVML");
                }
                if let Ok(u) = dev.utilization_rates() {
                    set(&mut gpu_usage, u.gpu as f32, "NVIDIA NVML");
                }
            }
            Err(e) => gpu_temp.note = Some(format!("NVML: {e}")),
        },
        Err(e) => {
            let n = format!("NVIDIA NVML unavailable ({e}). AMD/Intel GPUs need the LibreHardwareMonitor source.");
            gpu_temp.note = Some(n.clone());
            gpu_usage.note = Some(n);
        }
    }

    if s.lhm_enabled {
        match lhm::read(&s.lhm_url) {
            Ok(r) => {
                if let Some(v) = r.cpu_temp {
                    set(&mut cpu_temp, v, "LibreHardwareMonitor");
                }
                if gpu_temp.value.is_none() {
                    if let Some(v) = r.gpu_temp {
                        set(&mut gpu_temp, v, "LibreHardwareMonitor");
                    }
                }
                if gpu_usage.value.is_none() {
                    if let Some(v) = r.gpu_load {
                        set(&mut gpu_usage, v, "LibreHardwareMonitor");
                    }
                }
            }
            Err(e) => {
                if cpu_temp.value.is_none() {
                    cpu_temp.note = Some(format!("LibreHardwareMonitor not reachable: {e}"));
                }
            }
        }
    }

    fps.note = Some("No FPS source integrated yet (PresentMon support is planned).".into());
    vec![cpu_temp, cpu_usage, gpu_temp, gpu_usage, ram_usage, fps]
}

/// Parser for LibreHardwareMonitor's `data.json` tree.
pub mod lhm {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    pub struct Node {
        #[serde(default)]
        pub text: String,
        #[serde(default)]
        pub value: String,
        #[serde(default)]
        pub image_u_r_l: String,
        #[serde(default)]
        pub children: Vec<Node>,
    }

    #[derive(Debug, Default, PartialEq)]
    pub struct Readings {
        pub cpu_temp: Option<f32>,
        pub gpu_temp: Option<f32>,
        pub gpu_load: Option<f32>,
    }

    fn num(s: &str) -> Option<f32> {
        let t: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-').collect();
        t.replace(',', ".").parse().ok()
    }

    enum Hw {
        Cpu,
        Gpu,
        Other,
    }

    fn walk(n: &Node, hw: &Hw, group: &str, out: &mut Readings) {
        let img = n.image_u_r_l.to_ascii_lowercase();
        let hw_here = if img.contains("cpu") {
            Hw::Cpu
        } else if img.contains("nvidia") || img.contains("ati") || img.contains("amd") && !img.contains("cpu") || img.contains("gpu") {
            Hw::Gpu
        } else {
            match hw {
                Hw::Cpu => Hw::Cpu,
                Hw::Gpu => Hw::Gpu,
                Hw::Other => Hw::Other,
            }
        };
        let group_here = if n.children.is_empty() { group } else { n.text.as_str() };
        if n.children.is_empty() {
            let t = n.text.to_ascii_lowercase();
            match (&hw_here, group) {
                (Hw::Cpu, "Temperatures") => {
                    let preferred = t.contains("package") || t.contains("tctl") || t.contains("tdie");
                    if preferred || out.cpu_temp.is_none() && t.contains("core") && t.contains("average") {
                        if let Some(v) = num(&n.value) {
                            out.cpu_temp = Some(v);
                        }
                    }
                }
                (Hw::Gpu, "Temperatures") if t.contains("gpu core") || t == "gpu" => {
                    out.gpu_temp = out.gpu_temp.or(num(&n.value));
                }
                (Hw::Gpu, "Load") if t.contains("gpu core") => {
                    out.gpu_load = out.gpu_load.or(num(&n.value));
                }
                _ => {}
            }
        }
        for c in &n.children {
            walk(c, &hw_here, group_here, out);
        }
    }

    pub fn parse(json: &str) -> Result<Readings, String> {
        let root: Node = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut r = Readings::default();
        walk(&root, &Hw::Other, "", &mut r);
        Ok(r)
    }

    pub fn read(url: &str) -> Result<Readings, String> {
        let body = ureq::get(url)
            .timeout(std::time::Duration::from_millis(800))
            .call()
            .map_err(|e| e.to_string())?
            .into_string()
            .map_err(|e| e.to_string())?;
        parse(&body)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn parses_lhm_tree() {
            let j = r#"{"Text":"Sensor","Children":[{"Text":"PC","Children":[
              {"Text":"Intel Core i7-9700K","ImageURL":"images_icon/cpu.png","Children":[
                {"Text":"Temperatures","Children":[
                  {"Text":"CPU Core #1","Value":"40.0 °C","Children":[]},
                  {"Text":"CPU Package","Value":"47,5 °C","Children":[]}]}]},
              {"Text":"NVIDIA GeForce RTX 2060","ImageURL":"images_icon/nvidia.png","Children":[
                {"Text":"Temperatures","Children":[{"Text":"GPU Core","Value":"55.0 °C","Children":[]}]},
                {"Text":"Load","Children":[{"Text":"GPU Core","Value":"12.0 %","Children":[]}]}]}]}]}"#;
            let r = super::parse(j).unwrap();
            assert_eq!(r.cpu_temp, Some(47.5));
            assert_eq!(r.gpu_temp, Some(55.0));
            assert_eq!(r.gpu_load, Some(12.0));
        }
    }
}
