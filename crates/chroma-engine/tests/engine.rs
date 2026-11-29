//! End-to-end engine test against an in-process fake OpenRGB SDK server.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chroma_effects::{EffectParams, EffectSpec, Rgb};
use chroma_engine::device::Compatibility;
use chroma_engine::engine::{ConnectionStatus, Drive, Engine, EngineSettings};
use chroma_engine::lighting::{DeviceAssignment, HardwareModeSettings};
use chroma_engine::plugins::PluginManager;
use chroma_engine::store::Store;
use openrgb_sdk::codec;
use openrgb_sdk::packet::{self, id, Header, HEADER_LEN};
use openrgb_sdk::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn mode(name: &str, flags: u32) -> Mode {
    Mode {
        name: name.into(), value: 0, flags, speed_min: 0, speed_max: 4, brightness_min: 0, brightness_max: 100,
        colors_min: 1, colors_max: 1, speed: 2, brightness: 100, direction: 0,
        color_mode: ColorMode::ModeSpecific, colors: vec![Color::new(255, 255, 255)],
    }
}

fn devices() -> Vec<Controller> {
    let zone = |n: &str, c: u32, min: u32, max: u32| Zone {
        name: n.into(), zone_type: ZoneType::Linear, leds_min: min, leds_max: max, leds_count: c,
        matrix: None, segments: vec![], flags: 0,
    };
    let ram = Controller {
        index: 0, device_type: DeviceType::Dram, name: "Trident Z RGB".into(), vendor: "G.Skill".into(),
        description: String::new(), version: String::new(), serial: String::new(),
        location: "I2C: PIIX4, address 0x70".into(), active_mode: 1,
        modes: vec![
            Mode { colors_min: 0, colors_max: 0, color_mode: ColorMode::PerLed, colors: vec![], ..mode("Direct", mode_flags::HAS_PER_LED_COLOR) },
            mode("Breathing", mode_flags::HAS_SPEED | mode_flags::HAS_MODE_SPECIFIC_COLOR),
        ],
        zones: vec![zone("DRAM", 4, 4, 4), zone("ARGB Header", 3, 0, 60)],
        leds: (0..7).map(|i| Led { name: format!("L{i}"), value: i }).collect(),
        colors: vec![Color::new(1, 2, 3); 7], led_alt_names: vec![], flags: 0,
    };
    let gpu = Controller {
        index: 1, device_type: DeviceType::Gpu, name: "GPU".into(), vendor: "Vendor".into(),
        description: String::new(), version: String::new(), serial: String::new(), location: "I2C: NVIDIA".into(),
        active_mode: 0,
        modes: vec![
            mode("Static", mode_flags::HAS_MODE_SPECIFIC_COLOR),
            mode("Rainbow", mode_flags::HAS_SPEED | mode_flags::HAS_BRIGHTNESS),
        ],
        zones: vec![zone("GPU", 1, 1, 1)],
        leds: vec![Led { name: "GPU".into(), value: 0 }],
        colors: vec![Color::new(0, 0, 0)], led_alt_names: vec![], flags: 0,
    };
    vec![ram, gpu]
}

type Log = Arc<Mutex<Vec<(u32, u32, Vec<u8>)>>>;

async fn server(log: Log) -> (u16, tokio::sync::mpsc::Sender<()>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let (kill_tx, mut kill_rx) = tokio::sync::mpsc::channel::<()>(4);
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let mut ver = 0;
            loop {
                let mut hb = [0u8; HEADER_LEN];
                tokio::select! {
                    r = s.read_exact(&mut hb) => if r.is_err() { break },
                    _ = kill_rx.recv() => break,
                }
                let h = Header::decode(&hb).unwrap();
                let mut p = vec![0; h.size as usize];
                s.read_exact(&mut p).await.unwrap();
                log.lock().unwrap().push((h.device, h.id, p.clone()));
                let reply = match h.id {
                    id::REQUEST_PROTOCOL_VERSION => { ver = 4; Some(4u32.to_le_bytes().to_vec()) }
                    id::REQUEST_CONTROLLER_COUNT => Some(2u32.to_le_bytes().to_vec()),
                    id::REQUEST_CONTROLLER_DATA => Some(codec::encode_controller(&devices()[h.device as usize], ver)),
                    _ => None,
                };
                if let Some(r) = reply {
                    s.write_all(&packet::build(h.device, h.id, &r)).await.unwrap();
                }
            }
        }
    });
    (port, kill_tx)
}

async fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..200 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("timed out waiting for {what}");
}

fn count(log: &Log, dev: u32, pkt: u32) -> usize {
    log.lock().unwrap().iter().filter(|p| p.0 == dev && p.1 == pkt).count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn full_engine_flow() {
    let log: Log = Default::default();
    let (port, kill) = server(log.clone()).await;
    let tmp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::in_memory().unwrap());
    let plugins = Arc::new(PluginManager::new(tmp.path().join("plugins"), store.clone()).unwrap());
    let engine = Engine::new(store, plugins);
    engine.set_settings(EngineSettings { port, ..Default::default() }).unwrap();
    engine.start();

    wait_for("connection", || matches!(engine.status(), ConnectionStatus::Connected { protocol: 4, .. })).await;
    wait_for("devices", || engine.devices().len() == 2).await;
    let devs = engine.devices();
    let (ram, gpu) = (devs[0].info.key.clone(), devs[1].info.key.clone());
    assert_eq!(devs[0].info.compatibility, Compatibility::Full);
    assert_eq!(devs[1].info.compatibility, Compatibility::HardwareModesOnly);
    assert!(devs.iter().all(|d| d.drive == Drive::Unmanaged), "never touches devices on its own");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(count(&log, 0, id::UPDATE_LEDS), 0, "no writes before the user asks");

    // GLOBAL SYNC: Direct device streams, hardware-only device gets its Rainbow mode.
    engine
        .set_global_sync(Some(EffectSpec { kind: "rainbow".into(), params: EffectParams::default() }))
        .await
        .unwrap();
    wait_for("streamed frames", || count(&log, 0, id::UPDATE_LEDS) >= 3).await;
    assert!(count(&log, 0, id::SET_CUSTOM_MODE) >= 1);
    {
        let l = log.lock().unwrap();
        let frame = l.iter().rev().find(|p| p.0 == 0 && p.1 == id::UPDATE_LEDS).unwrap();
        let mut r = codec::Reader::new(&frame.2);
        r.u32("").unwrap();
        assert_eq!(r.u16("").unwrap(), 7, "exactly the device's LED count");
        let m = l.iter().find(|p| p.0 == 1 && p.1 == id::UPDATE_MODE).expect("hardware fallback");
        let mut r = codec::Reader::new(&m.2);
        r.u32("").unwrap();
        assert_eq!(r.i32("").unwrap(), 1, "Rainbow is mode index 1");
    }
    assert_eq!(count(&log, 1, id::UPDATE_LEDS), 0, "never streams to a device without Direct mode");
    let d = engine.devices();
    assert_eq!(d[0].drive, Drive::GlobalSync);
    assert_eq!(d[1].drive, Drive::HardwareMode);

    // Validation.
    let bad = engine
        .assign(&gpu, Some(DeviceAssignment::HardwareMode { settings: HardwareModeSettings { mode: "Nope".into(), speed: None, brightness: None, direction: None, colors: vec![] } }))
        .await;
    assert!(bad.is_err());
    assert!(engine.assign(&gpu, Some(DeviceAssignment::Off)).await.is_err(), "no Direct mode");
    assert!(engine.assign(&ram, Some(DeviceAssignment::ZoneColors { colors: vec![Rgb::WHITE] })).await.is_err(), "needs 2 zone colours");
    assert!(engine.resize_zone(&ram, 0, 10).await.is_err(), "fixed zone");
    assert!(engine.resize_zone(&ram, 1, 61).await.is_err(), "over max");
    engine.resize_zone(&ram, 1, 30).await.unwrap();
    wait_for("resize", || count(&log, 0, id::RESIZE_ZONE) == 1).await;

    // Per-device static colours override sync for that device.
    engine.assign(&ram, Some(DeviceAssignment::ZoneColors { colors: vec![Rgb::new(255, 0, 0), Rgb::new(0, 255, 0)] })).await.unwrap();
    wait_for("static colours", || {
        let l = log.lock().unwrap();
        l.iter().rev().find(|p| p.0 == 0 && p.1 == id::UPDATE_LEDS).is_some_and(|f| {
            let mut r = codec::Reader::new(&f.2);
            r.u32("").unwrap();
            r.u16("").unwrap();
            let c: Vec<Color> = (0..7).map(|_| r.color("").unwrap()).collect();
            c[..4].iter().all(|x| *x == Color::new(255, 0, 0)) && c[4..].iter().all(|x| *x == Color::new(0, 255, 0))
        })
    })
    .await;

    // Recovery: restores the original active mode (Breathing = index 1).
    let n = engine.restore_recovery(Some(vec![ram.clone()])).await.unwrap();
    assert_eq!(n, 1);
    wait_for("restore", || {
        log.lock().unwrap().iter().any(|p| p.0 == 0 && p.1 == id::UPDATE_MODE && {
            let mut r = codec::Reader::new(&p.2);
            r.u32("").unwrap();
            r.i32("").unwrap() == 1
        })
    })
    .await;
    assert_eq!(engine.devices()[0].drive, Drive::Unmanaged);

    // Disconnect + automatic reconnection.
    kill.send(()).await.unwrap();
    wait_for("disconnect noticed", || !matches!(engine.status(), ConnectionStatus::Connected { .. })).await;
    wait_for("reconnected", || matches!(engine.status(), ConnectionStatus::Connected { .. }) && engine.devices().len() == 2).await;
}
