//! Wire-level tests against an in-process fake SDK server (test only).

use openrgb_sdk::codec::{self, Reader};
use openrgb_sdk::packet::{self, id, Header, HEADER_LEN};
use openrgb_sdk::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn sample(ver: u32) -> Controller {
    Controller {
        index: 0,
        device_type: DeviceType::Dram,
        name: "G.Skill Trident Z RGB".into(),
        vendor: if ver >= 1 { "G.Skill".into() } else { String::new() },
        description: "ENE SMBus DRAM".into(),
        version: "1.0".into(),
        serial: "".into(),
        location: "I2C: PIIX4, address 0x70".into(),
        active_mode: 1,
        modes: vec![
            Mode {
                name: "Direct".into(),
                value: 0xFFFF,
                flags: mode_flags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 0,
                brightness_min: 0,
                brightness_max: 0,
                colors_min: 0,
                colors_max: 0,
                speed: 0,
                brightness: 0,
                direction: 0,
                color_mode: ColorMode::PerLed,
                colors: vec![],
            },
            Mode {
                name: "Breathing".into(),
                value: 2,
                flags: mode_flags::HAS_SPEED | mode_flags::HAS_MODE_SPECIFIC_COLOR | if ver >= 3 { mode_flags::HAS_BRIGHTNESS } else { 0 },
                speed_min: 4,
                speed_max: 0,
                brightness_min: if ver >= 3 { 0 } else { 0 },
                brightness_max: if ver >= 3 { 100 } else { 0 },
                colors_min: 1,
                colors_max: 2,
                speed: 2,
                brightness: if ver >= 3 { 80 } else { 0 },
                direction: 0,
                color_mode: ColorMode::ModeSpecific,
                colors: vec![Color::new(255, 0, 128)],
            },
        ],
        zones: vec![Zone {
            name: "DRAM".into(),
            zone_type: ZoneType::Matrix,
            leds_min: 4,
            leds_max: 4,
            leds_count: 4,
            matrix: Some(MatrixMap { height: 2, width: 2, map: vec![0, 1, 2, MATRIX_NO_LED] }),
            segments: if ver >= 4 {
                vec![Segment { name: "Top".into(), segment_type: 1, start_idx: 0, leds_count: 2 }]
            } else {
                vec![]
            },
            flags: if ver >= 5 { 3 } else { 0 },
        }],
        leds: (0..4).map(|i| Led { name: format!("LED {i}"), value: i }).collect(),
        colors: vec![Color::new(1, 2, 3); 4],
        led_alt_names: if ver >= 5 { vec!["a".into()] } else { vec![] },
        flags: if ver >= 5 { 7 } else { 0 },
    }
}

#[test]
fn controller_roundtrip_all_versions() {
    for ver in 0..=MAX_PROTOCOL_VERSION {
        let c = sample(ver);
        let bytes = codec::encode_controller(&c, ver);
        let back = codec::decode_controller(&bytes, 0, ver).unwrap();
        assert_eq!(c, back, "version {ver}");
    }
}

#[test]
fn color_wire_format_is_rgb0_little_endian() {
    let c = Color::new(0x11, 0x22, 0x33);
    assert_eq!(c.to_wire(), 0x0033_2211);
    assert_eq!(Color::from_wire(0x0033_2211), c);
}

#[test]
fn update_leds_layout() {
    let p = codec::encode_update_leds(&[Color::new(255, 0, 0), Color::new(0, 255, 0)]);
    // data_size(4) + num_colors(2) + 2*4
    assert_eq!(p.len(), 14);
    let mut r = Reader::new(&p);
    assert_eq!(r.u32("").unwrap(), 14);
    assert_eq!(r.u16("").unwrap(), 2);
    assert_eq!(r.u32("").unwrap(), 0x0000_00FF);
}

#[test]
fn truncated_payload_is_rejected() {
    let bytes = codec::encode_controller(&sample(4), 4);
    for cut in [3usize, 10, bytes.len() / 2, bytes.len() - 1] {
        assert!(codec::decode_controller(&bytes[..cut], 0, 4).is_err());
    }
}

#[derive(Default)]
struct Seen {
    packets: Vec<(u32, u32, Vec<u8>)>,
}

/// Fake server speaking `server_ver` (None = v0 server that ignores packet 40).
async fn spawn_server(server_ver: Option<u32>, seen: Arc<Mutex<Seen>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut negotiated = 0;
        loop {
            let mut hb = [0u8; HEADER_LEN];
            if s.read_exact(&mut hb).await.is_err() {
                return;
            }
            let h = Header::decode(&hb).unwrap();
            let mut p = vec![0; h.size as usize];
            s.read_exact(&mut p).await.unwrap();
            seen.lock().unwrap().packets.push((h.device, h.id, p.clone()));
            let reply = match h.id {
                id::REQUEST_PROTOCOL_VERSION => match server_ver {
                    Some(v) => {
                        let client = u32::from_le_bytes(p[..4].try_into().unwrap());
                        negotiated = v.min(client);
                        Some(v.to_le_bytes().to_vec())
                    }
                    None => None,
                },
                id::REQUEST_CONTROLLER_COUNT => Some(1u32.to_le_bytes().to_vec()),
                id::REQUEST_CONTROLLER_DATA => {
                    let v = if p.len() >= 4 { u32::from_le_bytes(p[..4].try_into().unwrap()) } else { 0 };
                    assert_eq!(v, negotiated);
                    Some(codec::encode_controller(&sample(v), v))
                }
                id::PROFILE_LIST => {
                    let mut w = codec::Writer::new();
                    w.u16(2).string("Gaming").string("Night");
                    Some(w.finish_sized())
                }
                id::UPDATE_LEDS => {
                    // Push an unsolicited notification to exercise the reader.
                    s.write_all(&packet::build(0, id::DEVICE_LIST_UPDATED, &[])).await.unwrap();
                    None
                }
                _ => None,
            };
            if let Some(r) = reply {
                s.write_all(&packet::build(h.device, h.id, &r)).await.unwrap();
            }
        }
    });
    port
}

fn opts(port: u16) -> ConnectOptions {
    ConnectOptions { port, ..Default::default() }
}

#[tokio::test]
async fn negotiates_min_version_and_reads_devices() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let port = spawn_server(Some(6), seen.clone()).await;
    let c = Client::connect(&opts(port)).await.unwrap();
    assert_eq!(c.protocol_version(), 5, "capped at our max");
    let devs = c.controllers().await.unwrap();
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0].name, "G.Skill Trident Z RGB");
    assert_eq!(devs[0].direct_mode_index(), Some(0));
    assert_eq!(c.profiles().await.unwrap(), vec!["Gaming", "Night"]);

    let mut notes = c.subscribe();
    c.update_leds(0, &[Color::new(9, 9, 9); 4]).await.unwrap();
    assert_eq!(notes.recv().await.unwrap(), Notification::DeviceListUpdated);

    let s = seen.lock().unwrap();
    let name = s.packets.iter().find(|p| p.1 == id::SET_CLIENT_NAME).unwrap();
    assert_eq!(name.2, b"CHROMA CORE\0");
}

#[tokio::test]
async fn old_server_falls_back_to_v0() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let port = spawn_server(None, seen.clone()).await;
    let c = Client::connect(&opts(port)).await.unwrap();
    assert_eq!(c.protocol_version(), 0);
    let d = c.controller(0).await.unwrap();
    assert_eq!(d.vendor, "");
    assert!(matches!(c.profiles().await, Err(Error::Unsupported { required: 2, .. })));
}

#[tokio::test]
async fn reports_disconnect() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut hb = [0u8; HEADER_LEN];
        s.read_exact(&mut hb).await.unwrap();
        let h = Header::decode(&hb).unwrap();
        let mut p = vec![0; h.size as usize];
        s.read_exact(&mut p).await.unwrap();
        s.write_all(&packet::build(0, id::REQUEST_PROTOCOL_VERSION, &5u32.to_le_bytes())).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        drop(s);
    });
    let c = Client::connect(&opts(port)).await.unwrap();
    let mut n = c.subscribe();
    assert!(matches!(n.recv().await.unwrap(), Notification::Disconnected(_)));
    assert!(!c.is_connected());
    assert!(matches!(c.controller_count().await, Err(Error::Disconnected)));
}

#[tokio::test]
async fn connect_refused_is_an_error() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    assert!(Client::connect(&opts(port)).await.is_err());
}
