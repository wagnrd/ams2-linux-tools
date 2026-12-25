//! Error type shared by the `core` crate.
//!
//! Errors carry enough context to tell the user *which* file or input failed
//! (P1: operations must leave a trail that lets the user reconstruct state).

use std::fmt;
use std::path::PathBuf;

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// All errors produced by domain logic.
#[derive(Debug)]
pub enum Error {
    /// Filesystem failure, optionally annotated with the path involved.
    Io {
        path: Option<PathBuf>,
        source: std::io::Error,
    },
    /// Valve KeyValues (VDF) text parse failure.
    Vdf(String),
    /// State-document JSON parse/serialisation failure.
    Json(String),
    /// Executable didn't look like a PE file or had an unsupported machine type.
    InvalidExecutable(String),
    /// AMS2 could not be found in any Steam library.
    GameNotFound(String),
    /// The game directory exists but contains no known AMS2 executable.
    ExecutableNotFound(PathBuf),
    /// Archive problem (structure, missing entry, size limit, CRC mismatch).
    Archive(String),
    /// ReShade payload problem (unsupported architecture, not a DLL, wrong arch).
    Payload(String),
    /// Download/verification problem for the pinned ReShade setup executable.
    Download(String),
    /// Persistent state file problem (corrupt, unsupported version, non-UTF-8 path).
    State(String),
    /// A target path exists but is not a regular file where one is required.
    Conflict { path: PathBuf, reason: String },
}

impl Error {
    /// Wrap an I/O error with the path it happened on.
    #[must_use]
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: Some(path.into()),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io {
                path: Some(path),
                source,
            } => write!(f, "I/O error on {}: {source}", path.display()),
            Error::Io { path: None, source } => write!(f, "I/O error: {source}"),
            Error::Vdf(msg) => write!(f, "invalid VDF: {msg}"),
            Error::Json(msg) => write!(f, "invalid JSON: {msg}"),
            Error::InvalidExecutable(msg) => write!(f, "invalid executable: {msg}"),
            Error::GameNotFound(msg) => write!(f, "game not found: {msg}"),
            Error::ExecutableNotFound(dir) => {
                write!(
                    f,
                    "no AMS2 executable (AMS2AVX.exe / AMS2.exe) found in {}",
                    dir.display()
                )
            }
            Error::Archive(msg) => write!(f, "archive error: {msg}"),
            Error::Payload(msg) => write!(f, "payload error: {msg}"),
            Error::Download(msg) => write!(f, "download error: {msg}"),
            Error::State(msg) => write!(f, "state error: {msg}"),
            Error::Conflict { path, reason } => {
                write!(f, "conflict at {}: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(source: std::io::Error) -> Self {
        Error::Io { path: None, source }
    }
}
