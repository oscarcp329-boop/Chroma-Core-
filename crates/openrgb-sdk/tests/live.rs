//! Live test against a real OpenRGB SDK server. Ignored by default.
//!
//!   OPENRGB_LIVE=127.0.0.1:6742 cargo test -p openrgb-sdk --test live -- --ignored --nocapture
//!
//! Writes colours to devices that have a Direct mode, reads them back from
//! the server to verify, then restores each device's original mode/colours.

use openrgb_sdk::*;
use std::time::Duration;

fn target() -> Option<(String, u16)> {
    let v = std::env::var("OPENRGB_LIVE").ok()?;
    let (h, p) = v.rsplit_once(':')?;
    Some((h.to_string(), p.parse().ok()?))
}

#[tokio::test]
#[ignore]
async fn live_server_roundtrip() {
    let Some((host, port)) = target() else {
        eprintln!("OPENRGB_LIVE not set; skipping");
        return;
    };
    let c = Client::connect(&ConnectOptions { host, port, client_name: "CHROMA CORE live test".into(), ..Default::default() })
        .await
        .expect("connect");
    println!("negotiated protocol {}", c.protocol_version());
    let devs = c.controllers().await.expect("controllers");
    println!("{} device(s)", devs.len());
    for d in &devs {
        println!(
            "  [{}] {:?} '{}' vendor='{}' loc='{}' leds={} zones={} modes={:?} direct={:?}",
            d.index, d.device_type, d.name, d.vendor, d.location, d.colors.len(), d.zones.len(),
            d.modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), d.direct_mode_index()
        );
    }
    if c.protocol_version() >= 2 {
        println!("server profiles: {:?}", c.profiles().await.expect("profiles"));
    }
    for d in devs.iter().filter(|d| d.direct_mode_index().is_some() && !d.colors.is_empty()) {
        let test: Vec<Color> = (0..d.colors.len()).map(|i| Color::new((i * 37 % 256) as u8, 128, 255 - (i % 256) as u8)).collect();
        c.set_custom_mode(d.index).await.unwrap();
        c.update_leds(d.index, &test).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let back = c.controller(d.index).await.unwrap();
        assert_eq!(back.colors, test, "colours read back from '{}' differ", d.name);
        println!("  ✓ '{}': {} LED colours written and verified", d.name, test.len());
        // Restore original state.
        let idx = d.active_mode;
        if let Some(m) = usize::try_from(idx).ok().and_then(|i| d.modes.get(i)) {
            c.update_mode(d.index, idx, m).await.unwrap();
        }
        c.update_leds(d.index, &d.colors).await.unwrap();
    }
}
