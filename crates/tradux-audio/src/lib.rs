//! Audio format codecs, symbolic MIDI support, and MIDI-to-audio synthesis
//! for [Tradux](https://crates.io/crates/tradux).
//!
//! Every format is gated behind additive Cargo features (`<fmt>-decode`,
//! `<fmt>-encode`, `<fmt>`), and the cross-medium MIDI synthesizer sits behind
//! `midi-synth`. Call [`register_all`] to register all enabled handlers with a
//! [`tradux_core::Registry`].

#[cfg(any(feature = "aiff-decode", feature = "aiff-encode"))]
pub mod aiff;
#[cfg(any(feature = "au-decode", feature = "au-encode"))]
pub mod au;
#[cfg(any(feature = "flac-decode", feature = "flac-encode"))]
pub mod flac;
#[cfg(any(feature = "midi-decode", feature = "midi-encode"))]
pub mod midi;
#[cfg(feature = "ogg-decode")]
pub mod ogg;
#[cfg(any(feature = "pcm-decode", feature = "pcm-encode"))]
pub mod pcm;
#[cfg(any(
    feature = "mp3-decode",
    feature = "aac-decode",
    feature = "alac-decode",
    feature = "caf-decode",
))]
pub mod symphonia_codecs;
#[cfg(feature = "midi-synth")]
pub mod synth;
#[cfg(any(
    feature = "wav-decode",
    feature = "wav-encode",
    feature = "flac-decode",
    feature = "flac-encode",
    feature = "ogg-decode",
    feature = "aiff-decode",
    feature = "aiff-encode",
    feature = "au-decode",
    feature = "au-encode",
    feature = "pcm-decode",
    feature = "pcm-encode",
))]
mod util;
#[cfg(any(feature = "wav-decode", feature = "wav-encode"))]
pub mod wav;

#[cfg(any(feature = "aiff-decode", feature = "aiff-encode"))]
pub use aiff::AIFF_FORMAT;
#[cfg(feature = "aiff-encode")]
pub use aiff::AiffBitDepth;
#[cfg(feature = "aiff-decode")]
pub use aiff::AiffDecoder;
#[cfg(feature = "aiff-encode")]
pub use aiff::AiffEncoder;
#[cfg(any(feature = "au-decode", feature = "au-encode"))]
pub use au::AU_FORMAT;
#[cfg(feature = "au-decode")]
pub use au::AuDecoder;
#[cfg(feature = "au-encode")]
pub use au::AuEncoder;
#[cfg(feature = "au-encode")]
pub use au::AuEncoding;
#[cfg(any(feature = "flac-decode", feature = "flac-encode"))]
pub use flac::FLAC_FORMAT;
#[cfg(feature = "flac-encode")]
pub use flac::FlacBitDepth;
#[cfg(feature = "flac-decode")]
pub use flac::FlacDecoder;
#[cfg(feature = "flac-encode")]
pub use flac::FlacEncoder;
#[cfg(any(feature = "midi-decode", feature = "midi-encode"))]
pub use midi::MIDI_FORMAT;
#[cfg(feature = "midi-decode")]
pub use midi::MidiDecoder;
#[cfg(feature = "midi-encode")]
pub use midi::MidiEncoder;
#[cfg(feature = "ogg-decode")]
pub use ogg::OGG_FORMAT;
#[cfg(feature = "ogg-decode")]
pub use ogg::OggVorbisDecoder;
#[cfg(any(feature = "pcm-decode", feature = "pcm-encode"))]
pub use pcm::PCM_FORMAT;
#[cfg(any(feature = "pcm-decode", feature = "pcm-encode"))]
pub use pcm::PcmConfig;
#[cfg(feature = "pcm-decode")]
pub use pcm::PcmDecoder;
#[cfg(feature = "pcm-encode")]
pub use pcm::PcmEncoder;
#[cfg(any(feature = "pcm-decode", feature = "pcm-encode"))]
pub use pcm::PcmSampleFormat;
#[cfg(feature = "aac-decode")]
pub use symphonia_codecs::AAC_FORMAT;
#[cfg(feature = "alac-decode")]
pub use symphonia_codecs::ALAC_FORMAT;
#[cfg(feature = "aac-decode")]
pub use symphonia_codecs::AacDecoder;
#[cfg(feature = "alac-decode")]
pub use symphonia_codecs::AlacDecoder;
#[cfg(feature = "caf-decode")]
pub use symphonia_codecs::CAF_FORMAT;
#[cfg(feature = "caf-decode")]
pub use symphonia_codecs::CafDecoder;
#[cfg(feature = "mp3-decode")]
pub use symphonia_codecs::MP3_FORMAT;
#[cfg(feature = "mp3-decode")]
pub use symphonia_codecs::Mp3Decoder;
#[cfg(feature = "midi-synth")]
pub use synth::MidiToAudioAdapter;
#[cfg(any(feature = "wav-decode", feature = "wav-encode"))]
pub use wav::WAV_FORMAT;
#[cfg(feature = "wav-decode")]
pub use wav::WavDecoder;
#[cfg(feature = "wav-encode")]
pub use wav::WavEncoder;
#[cfg(feature = "wav-encode")]
pub use wav::WavEncoding;

use tradux_core::Registry;

/// Register all enabled audio decoders, encoders, and adapters with `registry`.
pub fn register_all(registry: &mut Registry) {
    #[cfg(feature = "wav-decode")]
    registry.register_decoder(WavDecoder::new());
    #[cfg(feature = "wav-encode")]
    registry.register_encoder(WavEncoder::new());

    #[cfg(feature = "flac-decode")]
    registry.register_decoder(FlacDecoder::new());
    #[cfg(feature = "flac-encode")]
    registry.register_encoder(FlacEncoder::new());

    #[cfg(feature = "ogg-decode")]
    registry.register_decoder(OggVorbisDecoder::new());

    #[cfg(feature = "mp3-decode")]
    registry.register_decoder(Mp3Decoder::new());

    #[cfg(feature = "aac-decode")]
    registry.register_decoder(AacDecoder::new());

    #[cfg(feature = "alac-decode")]
    registry.register_decoder(AlacDecoder::new());

    #[cfg(feature = "caf-decode")]
    registry.register_decoder(CafDecoder::new());

    #[cfg(feature = "aiff-decode")]
    registry.register_decoder(AiffDecoder::new());
    #[cfg(feature = "aiff-encode")]
    registry.register_encoder(AiffEncoder::new());

    #[cfg(feature = "au-decode")]
    registry.register_decoder(AuDecoder::new());
    #[cfg(feature = "au-encode")]
    registry.register_encoder(AuEncoder::new());

    #[cfg(feature = "pcm-decode")]
    registry.register_decoder(PcmDecoder::new());
    #[cfg(feature = "pcm-encode")]
    registry.register_encoder(PcmEncoder::new());

    #[cfg(feature = "midi-decode")]
    registry.register_decoder(MidiDecoder::new());
    #[cfg(feature = "midi-encode")]
    registry.register_encoder(MidiEncoder::new());

    #[cfg(feature = "midi-synth")]
    registry.register_adapter(MidiToAudioAdapter::new());

    // Suppress unused parameter warning when no features are enabled.
    let _ = registry;
}
