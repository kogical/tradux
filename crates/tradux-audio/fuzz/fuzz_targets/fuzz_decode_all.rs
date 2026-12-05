#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tradux_audio::AacDecoder;
use tradux_audio::AiffDecoder;
use tradux_audio::AlacDecoder;
use tradux_audio::AuDecoder;
use tradux_audio::CafDecoder;
use tradux_audio::FlacDecoder;
use tradux_audio::MidiDecoder;
use tradux_audio::Mp3Decoder;
use tradux_audio::OggVorbisDecoder;
use tradux_audio::PcmDecoder;
use tradux_audio::WavDecoder;
use tradux_core::Decoder;

fuzz_target!(|data: &[u8]| {
    let decoders: [&dyn Decoder; 11] = [
        &WavDecoder::new(),
        &FlacDecoder::new(),
        &OggVorbisDecoder::new(),
        &Mp3Decoder::new(),
        &AacDecoder::new(),
        &AlacDecoder::new(),
        &CafDecoder::new(),
        &AiffDecoder::new(),
        &AuDecoder::new(),
        &PcmDecoder::new(),
        &MidiDecoder::new(),
    ];
    for decoder in decoders {
        let mut cursor = Cursor::new(data);
        let _ = decoder.decode(&mut cursor);
    }
});
