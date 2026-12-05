//! Error and result types for Tradux.

use std::fmt;
use std::io;

use crate::format::FormatId;
use crate::format::Medium;

/// Result alias using [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Errors returned by decoding, adapting, encoding, or graph routing.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Underlying I/O failure.
    Io(io::Error),
    /// A format identifier was not found in the registry.
    UnknownFormat(FormatId),
    /// No conversion path exists between the requested formats.
    NoPath {
        /// Source format.
        from: FormatId,
        /// Target format.
        to: FormatId,
    },
    /// A codec or adapter received a [`Medium`] it does not handle.
    IncompatibleMedium {
        /// Expected medium.
        expected: Medium,
        /// Actual medium supplied.
        actual: Medium,
    },
    /// A decoder failed to parse its input.
    Decode {
        /// Format being decoded.
        format: FormatId,
        /// Human-readable reason.
        message: String,
    },
    /// An encoder failed to serialise its input.
    Encode {
        /// Format being encoded.
        format: FormatId,
        /// Human-readable reason.
        message: String,
    },
    /// An adapter failed to transform between representations.
    Adapt {
        /// Adapter identifier.
        adapter: &'static str,
        /// Human-readable reason.
        message: String,
    },
    /// All candidate conversion paths failed at runtime.
    AllPathsFailed {
        /// Source format.
        from: FormatId,
        /// Target format.
        to: FormatId,
        /// Last error encountered before giving up.
        last_error: Box<Self>,
    },
}

impl Error {
    /// Create a [`Error::Decode`] error.
    #[must_use]
    pub fn decode(format: impl Into<FormatId>, message: impl Into<String>) -> Self {
        Self::Decode {
            format: format.into(),
            message: message.into(),
        }
    }

    /// Create an [`Error::Encode`] error.
    #[must_use]
    pub fn encode(format: impl Into<FormatId>, message: impl Into<String>) -> Self {
        Self::Encode {
            format: format.into(),
            message: message.into(),
        }
    }

    /// Create an [`Error::Adapt`] error.
    #[must_use]
    pub fn adapt(adapter: &'static str, message: impl Into<String>) -> Self {
        Self::Adapt {
            adapter,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::UnknownFormat(id) => write!(f, "unknown format: {id}"),
            Self::NoPath { from, to } => write!(f, "no conversion path from `{from}` to `{to}`"),
            Self::IncompatibleMedium { expected, actual } => {
                write!(f, "incompatible medium: expected {expected}, got {actual}")
            }
            Self::Decode { format, message } => {
                write!(f, "failed to decode `{format}`: {message}")
            }
            Self::Encode { format, message } => {
                write!(f, "failed to encode `{format}`: {message}")
            }
            Self::Adapt { adapter, message } => {
                write!(f, "adapter `{adapter}` failed: {message}")
            }
            Self::AllPathsFailed {
                from,
                to,
                last_error,
            } => write!(
                f,
                "all conversion paths from `{from}` to `{to}` failed; last error: {last_error}"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::AllPathsFailed { last_error, .. } => Some(last_error),
            Self::UnknownFormat(_)
            | Self::NoPath { .. }
            | Self::IncompatibleMedium { .. }
            | Self::Decode { .. }
            | Self::Encode { .. }
            | Self::Adapt { .. } => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
