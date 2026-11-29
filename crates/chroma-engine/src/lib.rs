//! CHROMA CORE runtime, independent of the UI shell (Tauri).

pub mod audio;
pub mod conflicts;
pub mod device;
pub mod engine;
pub mod error;
pub mod lighting;
pub mod monitor;
pub mod plugins;
pub mod profiles;
pub mod scheduler;
pub mod screen;
pub mod store;

pub use error::{EngineError, Result};

/// Highest OpenRGB SDK protocol version spoken by this build.
pub const OPENRGB_MAX_PROTOCOL: u32 = openrgb_sdk::MAX_PROTOCOL_VERSION;
