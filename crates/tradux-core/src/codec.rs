//! Core synchronous codec and adapter traits.
//!
//! Codec crates implement [`Decoder`] and/or [`Encoder`] synchronously and
//! stay free of any async runtime dependency. Cross-medium or representation
//! conversions implement [`Adapter`].

use std::fmt;
use std::io;

use crate::cost::Cost;
use crate::cost::Lossiness;
use crate::error::Result;
use crate::format::FormatInfo;
use crate::format::Medium;
use crate::media::Media;

/// Object-safe supertrait combining [`io::Read`] and [`io::Seek`].
pub trait ReadSeek: io::Read + io::Seek {}

impl<T: io::Read + io::Seek> ReadSeek for T {}

/// Decodes a single file format into a universal [`Media`] representation.
pub trait Decoder: fmt::Debug + Send + Sync {
    /// Static metadata describing the format this decoder reads.
    fn format(&self) -> &FormatInfo;

    /// Base graph cost of decoding with this handler.
    fn cost(&self) -> Cost {
        Cost::LOSSLESS
    }

    /// Decode bytes from `src` into a universal [`Media`] representation.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Io`] on read failures or [`crate::Error::Decode`]
    /// if the input is malformed or unsupported.
    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media>;
}

/// Encodes a universal [`Media`] representation into a single file format.
pub trait Encoder: fmt::Debug + Send + Sync {
    /// Static metadata describing the format this encoder writes.
    fn format(&self) -> &FormatInfo;

    /// Base graph cost of encoding with this handler (used before inspecting a
    /// concrete [`Media`] value).
    fn base_cost(&self) -> Cost {
        if self.format().lossless {
            Cost::LOSSLESS
        } else {
            Cost::LOSSY
        }
    }

    /// Inspect `media` and declare any information loss that encoding it into
    /// this format will cause.
    fn lossiness(&self, _media: &Media) -> Lossiness {
        if self.format().lossless {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, vec!["lossy format encoding"])
        }
    }

    /// Encode `media` into `dst`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::IncompatibleMedium`] if `media` does not match
    /// this encoder's medium, [`crate::Error::Io`] on write failures, or
    /// [`crate::Error::Encode`] if encoding fails.
    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()>;
}

/// Converts between two [`Medium`] representations (for example rasterising a
/// document to an image, or synthesising MIDI into PCM audio).
pub trait Adapter: fmt::Debug + Send + Sync {
    /// Unique static identifier for this adapter.
    fn id(&self) -> &'static str;

    /// Source medium accepted by this adapter.
    fn source_medium(&self) -> Medium;

    /// Target medium produced by this adapter.
    fn target_medium(&self) -> Medium;

    /// Graph cost of traversing this adapter.
    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    /// Declared lossiness for adapting `media`.
    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(self.cost(), vec!["cross-medium adaptation"])
    }

    /// Transform `media` from [`Self::source_medium`] into [`Self::target_medium`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::IncompatibleMedium`] if `media.medium()` does
    /// not equal [`Self::source_medium`], or [`crate::Error::Adapt`] if the
    /// transformation fails.
    fn adapt(&self, media: Media) -> Result<Media>;
}
