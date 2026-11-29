//! Independent client for the OpenRGB SDK network protocol.
//!
//! Spec: <https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Documentation/OpenRGBSDK.md>
//!
//! This crate only speaks the documented TCP protocol. It never touches SMBus,
//! USB or vendor drivers: OpenRGB owns the hardware, CHROMA CORE drives OpenRGB.
//!
//! Supported protocol versions: 0 through [`MAX_PROTOCOL_VERSION`] (5).
//! Protocol 6 is documented as unreleased and changes device addressing, so it
//! is deliberately not negotiated yet.

pub mod client;
pub mod codec;
pub mod error;
pub mod packet;
pub mod types;

pub use client::{Client, ConnectOptions, Notification};
pub use error::{Error, Result};
pub use types::*;

/// Highest protocol version this client implements.
pub const MAX_PROTOCOL_VERSION: u32 = 5;
/// Default OpenRGB SDK server port.
pub const DEFAULT_PORT: u16 = 6742;
