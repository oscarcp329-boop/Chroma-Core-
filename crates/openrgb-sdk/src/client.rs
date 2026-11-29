//! Async TCP client. One connection, one background reader task.
//!
//! Requests that expect a reply are serialised (the protocol has no request
//! IDs, so replies are matched by packet id in order). Server-initiated
//! packets such as DEVICE_LIST_UPDATED are delivered on a broadcast channel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, Mutex};
use tokio::task::JoinHandle;

use crate::codec::{self, Writer};
use crate::error::{Error, Result};
use crate::packet::{self, id, Header, HEADER_LEN};
use crate::types::{Color, Controller, Mode};
use crate::MAX_PROTOCOL_VERSION;

#[derive(Debug, Clone)]
pub struct ConnectOptions {
    pub host: String,
    pub port: u16,
    pub client_name: String,
    /// Timeout for the TCP connect and for every request/response exchange.
    pub timeout: Duration,
}

impl Default for ConnectOptions {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: crate::DEFAULT_PORT,
            client_name: "CHROMA CORE".into(),
            timeout: Duration::from_secs(5),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    /// The server's device list changed; every cached controller is stale.
    DeviceListUpdated,
    /// The connection was closed or failed.
    Disconnected(String),
}

type Frame = (Header, Vec<u8>);

struct Inner {
    writer: Mutex<OwnedWriteHalf>,
    /// Holding this lock == owning the request/response channel.
    responses: Mutex<mpsc::UnboundedReceiver<Frame>>,
    protocol: std::sync::atomic::AtomicU32,
    connected: Arc<AtomicBool>,
    notify: broadcast::Sender<Notification>,
    reader: std::sync::Mutex<Option<JoinHandle<()>>>,
    timeout: Duration,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(h) = self.reader.lock().ok().and_then(|mut g| g.take()) {
            h.abort();
        }
    }
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

async fn read_frame(rd: &mut OwnedReadHalf) -> Result<Frame> {
    let mut hb = [0u8; HEADER_LEN];
    rd.read_exact(&mut hb).await?;
    let header = Header::decode(&hb)?;
    let mut payload = vec![0u8; header.size as usize];
    rd.read_exact(&mut payload).await?;
    Ok((header, payload))
}

impl Client {
    /// Connect, negotiate the protocol version and announce the client name.
    pub async fn connect(opts: &ConnectOptions) -> Result<Self> {
        let addr = format!("{}:{}", opts.host, opts.port);
        let stream = tokio::time::timeout(opts.timeout, TcpStream::connect(&addr))
            .await
            .map_err(|_| Error::Timeout)??;
        stream.set_nodelay(true)?;
        let (mut rd, wr) = stream.into_split();
        let (tx, rx) = mpsc::unbounded_channel();
        let (notify, _) = broadcast::channel(32);
        let connected = Arc::new(AtomicBool::new(true));

        let n2 = notify.clone();
        let c2 = connected.clone();
        let reader = tokio::spawn(async move {
            let reason = loop {
                match read_frame(&mut rd).await {
                    Ok((h, p)) if h.id == id::DEVICE_LIST_UPDATED => {
                        let _ = n2.send(Notification::DeviceListUpdated);
                        let _ = p;
                    }
                    Ok(frame) => {
                        if tx.send(frame).is_err() {
                            break "client dropped".to_string();
                        }
                    }
                    Err(e) => break e.to_string(),
                }
            };
            c2.store(false, Ordering::SeqCst);
            tracing::warn!("OpenRGB connection closed: {reason}");
            let _ = n2.send(Notification::Disconnected(reason));
        });

        let client = Client {
            inner: Arc::new(Inner {
                writer: Mutex::new(wr),
                responses: Mutex::new(rx),
                protocol: 0.into(),
                connected,
                notify,
                reader: std::sync::Mutex::new(Some(reader)),
                timeout: opts.timeout,
            }),
        };

        // Version negotiation: a v0 server never answers, so a short timeout
        // means "protocol 0".
        let server_ver = match client
            .exchange_with_timeout(
                0,
                id::REQUEST_PROTOCOL_VERSION,
                &MAX_PROTOCOL_VERSION.to_le_bytes(),
                Duration::from_millis(1500),
            )
            .await
        {
            Ok(p) if p.len() >= 4 => u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            Ok(_) => return Err(Error::Protocol("short protocol version reply".into())),
            Err(Error::Timeout) => 0,
            Err(e) => return Err(e),
        };
        let ver = server_ver.min(MAX_PROTOCOL_VERSION);
        client.inner.protocol.store(ver, Ordering::SeqCst);
        client.send(0, id::SET_CLIENT_NAME, &codec::cstring(&opts.client_name)).await?;
        tracing::info!("connected to OpenRGB at {addr}, server protocol {server_ver}, using {ver}");
        Ok(client)
    }

    pub fn protocol_version(&self) -> u32 {
        self.inner.protocol.load(Ordering::SeqCst)
    }

    pub fn is_connected(&self) -> bool {
        self.inner.connected.load(Ordering::SeqCst)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Notification> {
        self.inner.notify.subscribe()
    }

    fn require(&self, v: u32) -> Result<()> {
        let n = self.protocol_version();
        if n < v {
            return Err(Error::Unsupported { required: v, negotiated: n });
        }
        Ok(())
    }

    async fn send(&self, device: u32, pkt: u32, payload: &[u8]) -> Result<()> {
        if !self.is_connected() {
            return Err(Error::Disconnected);
        }
        let bytes = packet::build(device, pkt, payload);
        let mut w = self.inner.writer.lock().await;
        tokio::time::timeout(self.inner.timeout, w.write_all(&bytes))
            .await
            .map_err(|_| Error::Timeout)??;
        Ok(())
    }

    async fn exchange(&self, device: u32, pkt: u32, payload: &[u8]) -> Result<Vec<u8>> {
        self.exchange_with_timeout(device, pkt, payload, self.inner.timeout).await
    }

    async fn exchange_with_timeout(
        &self,
        device: u32,
        pkt: u32,
        payload: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        let mut rx = self.inner.responses.lock().await;
        // Discard stale replies left over from a timed-out earlier request.
        while rx.try_recv().is_ok() {}
        self.send(device, pkt, payload).await?;
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            match tokio::time::timeout_at(deadline, rx.recv()).await {
                Err(_) => return Err(Error::Timeout),
                Ok(None) => return Err(Error::Disconnected),
                Ok(Some((h, p))) if h.id == pkt && h.device == device => return Ok(p),
                Ok(Some((h, _))) => {
                    tracing::debug!("ignoring unexpected packet {} for device {}", h.id, h.device)
                }
            }
        }
    }

    // ---- queries -------------------------------------------------------

    pub async fn controller_count(&self) -> Result<u32> {
        let p = self.exchange(0, id::REQUEST_CONTROLLER_COUNT, &[]).await?;
        if p.len() < 4 {
            return Err(Error::Truncated("controller count"));
        }
        Ok(u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
    }

    pub async fn controller(&self, index: u32) -> Result<Controller> {
        let ver = self.protocol_version();
        let req = if ver >= 1 { ver.to_le_bytes().to_vec() } else { Vec::new() };
        let p = self.exchange(index, id::REQUEST_CONTROLLER_DATA, &req).await?;
        codec::decode_controller(&p, index, ver)
    }

    pub async fn controllers(&self) -> Result<Vec<Controller>> {
        let n = self.controller_count().await?;
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            out.push(self.controller(i).await?);
        }
        Ok(out)
    }

    // ---- lighting commands (fire-and-forget per spec) --------------------

    pub async fn update_leds(&self, device: u32, colors: &[Color]) -> Result<()> {
        if colors.len() > u16::MAX as usize {
            return Err(Error::Invalid("too many LEDs".into()));
        }
        self.send(device, id::UPDATE_LEDS, &codec::encode_update_leds(colors)).await
    }

    pub async fn update_zone_leds(&self, device: u32, zone: u32, colors: &[Color]) -> Result<()> {
        if colors.len() > u16::MAX as usize {
            return Err(Error::Invalid("too many LEDs".into()));
        }
        self.send(device, id::UPDATE_ZONE_LEDS, &codec::encode_update_zone_leds(zone, colors)).await
    }

    pub async fn update_single_led(&self, device: u32, led: i32, color: Color) -> Result<()> {
        let mut w = Writer::new();
        w.i32(led).u32(color.to_wire());
        self.send(device, id::UPDATE_SINGLE_LED, &w.buf).await
    }

    /// Switch the device to its software-controlled ("Direct") mode.
    pub async fn set_custom_mode(&self, device: u32) -> Result<()> {
        self.send(device, id::SET_CUSTOM_MODE, &[]).await
    }

    pub async fn update_mode(&self, device: u32, mode_idx: i32, mode: &Mode) -> Result<()> {
        let ver = self.protocol_version();
        self.send(device, id::UPDATE_MODE, &codec::encode_update_mode(mode_idx, mode, ver)).await
    }

    /// Persist a mode to the device's flash. Requires protocol 3.
    pub async fn save_mode(&self, device: u32, mode_idx: i32, mode: &Mode) -> Result<()> {
        self.require(3)?;
        let ver = self.protocol_version();
        self.send(device, id::SAVE_MODE, &codec::encode_update_mode(mode_idx, mode, ver)).await
    }

    pub async fn resize_zone(&self, device: u32, zone: i32, size: i32) -> Result<()> {
        let mut w = Writer::new();
        w.i32(zone).i32(size);
        self.send(device, id::RESIZE_ZONE, &w.buf).await
    }

    /// Ask the server to re-run detection (protocol 5).
    pub async fn rescan_devices(&self) -> Result<()> {
        self.require(5)?;
        self.send(0, id::REQUEST_RESCAN_DEVICES, &[]).await
    }

    // ---- server-side profiles (protocol 2) ----------------------------

    pub async fn profiles(&self) -> Result<Vec<String>> {
        self.require(2)?;
        let p = self.exchange(0, id::PROFILE_LIST, &[]).await?;
        codec::decode_profile_list(&p)
    }

    pub async fn save_profile(&self, name: &str) -> Result<()> {
        self.require(2)?;
        self.send(0, id::PROFILE_SAVE, &codec::cstring(name)).await
    }

    /// Load a server profile. Per spec, callers must re-read controllers afterwards.
    pub async fn load_profile(&self, name: &str) -> Result<()> {
        self.require(2)?;
        self.send(0, id::PROFILE_LOAD, &codec::cstring(name)).await
    }

    pub async fn delete_profile(&self, name: &str) -> Result<()> {
        self.require(2)?;
        self.send(0, id::PROFILE_DELETE, &codec::cstring(name)).await
    }
}
