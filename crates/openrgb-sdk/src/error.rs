use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("connection to the OpenRGB SDK server timed out")]
    Timeout,
    #[error("not connected to the OpenRGB SDK server")]
    Disconnected,
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("packet truncated while reading {0}")]
    Truncated(&'static str),
    #[error("operation requires protocol version {required}, server negotiated {negotiated}")]
    Unsupported { required: u32, negotiated: u32 },
    #[error("invalid command: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;
