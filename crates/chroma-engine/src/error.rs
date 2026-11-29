use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("OpenRGB: {0}")]
    OpenRgb(#[from] openrgb_sdk::Error),
    #[error("not connected to OpenRGB")]
    NotConnected,
    #[error("device not found: {0}")]
    DeviceNotFound(String),
    #[error("validation failed: {0}")]
    Invalid(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("storage: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("plugin: {0}")]
    Plugin(String),
    #[error("audio: {0}")]
    Audio(String),
    #[error("{0}")]
    Effect(#[from] chroma_effects::EffectError),
}

pub type Result<T> = std::result::Result<T, EngineError>;

impl serde::Serialize for EngineError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
