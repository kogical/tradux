//! Unit and integration tests for `tradux-audio` codecs, MIDI, and synth adapter.

#![cfg(feature = "all")]

use std::f32::consts::TAU;
use std::io::Cursor;

use tradux_audio::AacDecoder;
use tradux_audio::AiffBitDepth;
use tradux_audio::AiffDecoder;
use tradux_audio::AiffEncoder;
use tradux_audio::AlacDecoder;
use tradux_audio::AuDecoder;
use tradux_audio::AuEncoder;
use tradux_audio::AuEncoding;
use tradux_audio::CafDecoder;
use tradux_audio::FlacBitDepth;
use tradux_audio::FlacDecoder;
use tradux_audio::FlacEncoder;
use tradux_audio::MidiDecoder;
use tradux_audio::MidiEncoder;
use tradux_audio::MidiToAudioAdapter;
use tradux_audio::Mp3Decoder;
use tradux_audio::OggVorbisDecoder;
use tradux_audio::PcmConfig;
use tradux_audio::PcmDecoder;
use tradux_audio::PcmEncoder;
use tradux_audio::PcmSampleFormat;
use tradux_audio::WavDecoder;
use tradux_audio::WavEncoder;
use tradux_audio::WavEncoding;
use tradux_audio::register_all;
use tradux_core::Adapter;
use tradux_core::Audio;
use tradux_core::ConversionGraph;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::MidiEvent;
use tradux_core::MidiTrack;
use tradux_core::Registry;
use tradux_core::SymbolicAudio;
use tradux_core::TimedMidiEvent;

/// Generate a stereo 440 Hz / 554.37 Hz sine wave quantized to exact 16-bit PCM grid.
fn sample_stereo_audio(sample_rate: u32, frames: usize) -> Audio {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    #[expect(clippy::cast_precision_loss, reason = "test fixture index fits in f32")]
    let sr = sample_rate as f32;
    for i in 0..frames {
        #[expect(clippy::cast_precision_loss, reason = "test fixture index fits in f32")]
        let t = (i as f32) / sr;
        let l = (TAU * 440.0 * t).sin() * 0.5;
        let r = (TAU * 554.37 * t).sin() * 0.5;
        // Snap to exact i16 grid so integer PCM codecs round-trip bit-for-bit.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "test fixture sample is in -16384..=16384"
        )]
        let l_q = f32::from((l * 32_768.0).round() as i16) / 32_768.0;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "test fixture sample is in -16384..=16384"
        )]
        let r_q = f32::from((r * 32_768.0).round() as i16) / 32_768.0;
        left.push(l_q);
        right.push(r_q);
    }
    Audio::new(sample_rate, vec![left, right])
}

/// Generate a small valid MIDI sequence (C major triad with tempo, CC, pitch bend).
fn sample_symbolic_midi() -> SymbolicAudio {
    let mut track = MidiTrack::new();
    track.name = Some("TestTrack".to_owned());
    track.events = vec![
        TimedMidiEvent::new(0, MidiEvent::TrackName("TestTrack".to_owned())),
        TimedMidiEvent::new(
            0,
            MidiEvent::Tempo {
                microseconds_per_beat: 500_000,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::TimeSignature {
                numerator: 4,
                denominator_power: 2,
                clocks_per_click: 24,
                thirty_seconds_per_quarter: 8,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::ProgramChange {
                channel: 0,
                program: 0,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::ControlChange {
                channel: 0,
                controller: 7,
                value: 100,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::NoteOn {
                channel: 0,
                key: 64,
                velocity: 90,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::NoteOn {
                channel: 0,
                key: 67,
                velocity: 85,
            },
        ),
        TimedMidiEvent::new(
            120,
            MidiEvent::PitchBend {
                channel: 0,
                value: 8192,
            },
        ),
        TimedMidiEvent::new(
            120,
            MidiEvent::NoteOff {
                channel: 0,
                key: 60,
                velocity: 0,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::NoteOff {
                channel: 0,
                key: 64,
                velocity: 0,
            },
        ),
        TimedMidiEvent::new(
            0,
            MidiEvent::NoteOff {
                channel: 0,
                key: 67,
                velocity: 0,
            },
        ),
        TimedMidiEvent::new(0, MidiEvent::EndOfTrack),
    ];
    SymbolicAudio::new(480, vec![track])
}

fn encode_bytes(encoder: &dyn Encoder, media: &Media) -> Vec<u8> {
    let mut out = Vec::new();
    encoder.encode(media, &mut out).expect("encode succeeded");
    out
}

fn decode_bytes(decoder: &dyn Decoder, bytes: &[u8]) -> Media {
    let mut cursor = Cursor::new(bytes);
    decoder.decode(&mut cursor).expect("decode succeeded")
}

/// Build a minimal valid Apple Core Audio Format (`.caf`) file containing
/// big-endian signed 16-bit linear PCM.
fn build_minimal_caf(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::new();
    // caff file header: 'caff', version=1, flags=0
    out.extend_from_slice(b"caff");
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes());

    // 'desc' chunk (32 bytes)
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&32_i64.to_be_bytes());
    out.extend_from_slice(&f64::from(sample_rate).to_be_bytes()); // mSampleRate
    out.extend_from_slice(b"lpcm"); // mFormatID
    out.extend_from_slice(&0_u32.to_be_bytes()); // mFormatFlags (big-endian signed int)
    out.extend_from_slice(&2_u32.to_be_bytes()); // mBytesPerPacket
    out.extend_from_slice(&1_u32.to_be_bytes()); // mFramesPerPacket
    out.extend_from_slice(&1_u32.to_be_bytes()); // mChannelsPerFrame (mono)
    out.extend_from_slice(&16_u32.to_be_bytes()); // mBitsPerChannel

    // 'data' chunk: 4-byte editCount + PCM samples
    let data_len = i64::try_from(4 + samples.len() * 2).expect("len fits i64");
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_be_bytes());
    out.extend_from_slice(&0_u32.to_be_bytes()); // mEditCount
    for &s in samples {
        out.extend_from_slice(&s.to_be_bytes());
    }
    out
}

fn sf2_chunk(id: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len() + 1);
    out.extend_from_slice(&id);
    let len = u32::try_from(body.len()).expect("chunk fits u32");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn sf2_list_chunk(list_type: [u8; 4], subchunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&list_type);
    for sub in subchunks {
        body.extend_from_slice(sub);
    }
    sf2_chunk(*b"LIST", &body)
}

fn sf2_padded_name(name: &str) -> [u8; 20] {
    let mut buf = [0_u8; 20];
    let bytes = name.as_bytes();
    let n = bytes.len().min(19);
    buf[..n].copy_from_slice(&bytes[..n]);
    buf
}

/// Programmatically generate a tiny valid `SoundFont` 2 (`.sf2`) RIFF `sfbk`
/// containing a single looping 440 Hz sine wave sample for preset 0:0.
fn build_minimal_sf2() -> Vec<u8> {
    let ifil = sf2_chunk(*b"ifil", &[2, 0, 1, 0]);
    let isng = sf2_chunk(*b"isng", b"EMU8000\0");
    let inam = sf2_chunk(*b"INAM", b"TraduxTestSF2\0");
    let info_list = sf2_list_chunk(*b"INFO", &[ifil, isng, inam]);

    let wave_len: u32 = 100;
    let total_samples: u32 = wave_len + 46;
    let mut smpl_body = Vec::with_capacity((total_samples as usize) * 2);
    for i in 0..wave_len {
        #[expect(clippy::cast_precision_loss, reason = "small loop counter")]
        let phase = (i as f32) / (wave_len as f32);
        let val = (phase * TAU).sin() * 24_000.0;
        #[expect(clippy::cast_possible_truncation, reason = "val is in -24000..=24000")]
        let s = val.round() as i16;
        smpl_body.extend_from_slice(&s.to_le_bytes());
    }
    for _ in 0..46 {
        smpl_body.extend_from_slice(&0_i16.to_le_bytes());
    }
    let smpl = sf2_chunk(*b"smpl", &smpl_body);
    let sdta_list = sf2_list_chunk(*b"sdta", &[smpl]);
    let pdta_list = build_minimal_sf2_pdta(wave_len);

    let mut sfbk_body = Vec::new();
    sfbk_body.extend_from_slice(b"sfbk");
    sfbk_body.extend_from_slice(&info_list);
    sfbk_body.extend_from_slice(&sdta_list);
    sfbk_body.extend_from_slice(&pdta_list);
    sf2_chunk(*b"RIFF", &sfbk_body)
}

fn build_minimal_sf2_pdta(wave_len: u32) -> Vec<u8> {
    let mut phdr_body = Vec::new();
    phdr_body.extend_from_slice(&sf2_padded_name("Sine"));
    phdr_body.extend_from_slice(&0_u16.to_le_bytes());
    phdr_body.extend_from_slice(&0_u16.to_le_bytes());
    phdr_body.extend_from_slice(&0_u16.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    phdr_body.extend_from_slice(&sf2_padded_name("EOP"));
    phdr_body.extend_from_slice(&255_u16.to_le_bytes());
    phdr_body.extend_from_slice(&255_u16.to_le_bytes());
    phdr_body.extend_from_slice(&1_u16.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    phdr_body.extend_from_slice(&0_u32.to_le_bytes());
    let phdr = sf2_chunk(*b"phdr", &phdr_body);

    let pbag = sf2_chunk(*b"pbag", &[0, 0, 0, 0, 1, 0, 0, 0]);
    let pmod = sf2_chunk(*b"pmod", &[0_u8; 10]);
    let pgen = sf2_chunk(*b"pgen", &[41, 0, 0, 0, 0, 0, 0, 0]);

    let mut inst_body = Vec::new();
    inst_body.extend_from_slice(&sf2_padded_name("SineInst"));
    inst_body.extend_from_slice(&0_u16.to_le_bytes());
    inst_body.extend_from_slice(&sf2_padded_name("EOI"));
    inst_body.extend_from_slice(&1_u16.to_le_bytes());
    let inst = sf2_chunk(*b"inst", &inst_body);

    let ibag = sf2_chunk(*b"ibag", &[0, 0, 0, 0, 2, 0, 0, 0]);
    let imod = sf2_chunk(*b"imod", &[0_u8; 10]);
    let igen = sf2_chunk(*b"igen", &[54, 0, 1, 0, 53, 0, 0, 0, 0, 0, 0, 0]);

    let mut shdr_body = Vec::new();
    shdr_body.extend_from_slice(&sf2_padded_name("Sine441"));
    shdr_body.extend_from_slice(&0_u32.to_le_bytes());
    shdr_body.extend_from_slice(&wave_len.to_le_bytes());
    shdr_body.extend_from_slice(&0_u32.to_le_bytes());
    shdr_body.extend_from_slice(&wave_len.to_le_bytes());
    shdr_body.extend_from_slice(&44_100_u32.to_le_bytes());
    shdr_body.push(69);
    shdr_body.push(0);
    shdr_body.extend_from_slice(&0_u16.to_le_bytes());
    shdr_body.extend_from_slice(&1_u16.to_le_bytes());
    shdr_body.extend_from_slice(&sf2_padded_name("EOS"));
    shdr_body.extend_from_slice(&[0_u8; 26]);
    let shdr = sf2_chunk(*b"shdr", &shdr_body);

    sf2_list_chunk(
        *b"pdta",
        &[phdr, pbag, pmod, pgen, inst, ibag, imod, igen, shdr],
    )
}

#[test]
fn wav_round_trip_all_encodings() {
    let audio = sample_stereo_audio(44_100, 512);
    let media = Media::audio(audio.clone());
    let dec = WavDecoder::new();

    for encoding in [
        WavEncoding::Pcm16,
        WavEncoding::Pcm24,
        WavEncoding::Pcm32,
        WavEncoding::Float32,
    ] {
        let enc = WavEncoder::with_encoding(encoding);
        let bytes = encode_bytes(&enc, &media);
        let decoded = decode_bytes(&dec, &bytes);
        assert_eq!(decoded, media, "WAV round-trip failed for {encoding:?}");
    }
}

#[test]
fn flac_round_trip_16_and_24_bit() {
    let audio = sample_stereo_audio(44_100, 1024);
    let media = Media::audio(audio);
    let dec = FlacDecoder::new();

    for depth in [FlacBitDepth::Bits16, FlacBitDepth::Bits24] {
        let enc = FlacEncoder::with_bit_depth(depth);
        let bytes = encode_bytes(&enc, &media);
        let decoded = decode_bytes(&dec, &bytes);
        assert_eq!(decoded, media, "FLAC round-trip failed for {depth:?}");
    }
}

#[test]
fn aiff_round_trip_all_depths_and_odd_padding() {
    let audio = sample_stereo_audio(48_000, 257); // odd frame count tests pad byte for 24-bit
    let media = Media::audio(audio);
    let dec = AiffDecoder::new();

    for depth in [
        AiffBitDepth::Bits16,
        AiffBitDepth::Bits24,
        AiffBitDepth::Bits32,
    ] {
        let enc = AiffEncoder::with_bit_depth(depth);
        let bytes = encode_bytes(&enc, &media);
        let decoded = decode_bytes(&dec, &bytes);
        assert_eq!(decoded, media, "AIFF round-trip failed for {depth:?}");
    }
}

#[test]
fn au_round_trip_all_encodings_and_g711() {
    let audio = sample_stereo_audio(44_100, 256);
    let media = Media::audio(audio);
    let dec = AuDecoder::new();

    for encoding in [
        AuEncoding::Pcm16,
        AuEncoding::Pcm24,
        AuEncoding::Pcm32,
        AuEncoding::Float32,
    ] {
        let enc = AuEncoder::with_encoding(encoding);
        let bytes = encode_bytes(&enc, &media);
        let decoded = decode_bytes(&dec, &bytes);
        assert_eq!(decoded, media, "AU round-trip failed for {encoding:?}");
    }

    // Verify mu-law (code 1) and A-law (code 27) decoding with unknown data size (0xFFFF_FFFF)
    for code in [1_u32, 27_u32] {
        let mut raw = Vec::new();
        raw.extend_from_slice(b".snd");
        raw.extend_from_slice(&24_u32.to_be_bytes());
        raw.extend_from_slice(&0xFFFF_FFFF_u32.to_be_bytes());
        raw.extend_from_slice(&code.to_be_bytes());
        raw.extend_from_slice(&8_000_u32.to_be_bytes());
        raw.extend_from_slice(&1_u32.to_be_bytes());
        raw.extend_from_slice(&[0xFF, 0x80, 0x00, 0x7F]);
        let decoded = decode_bytes(&dec, &raw);
        let Media::Audio { audio, .. } = decoded else {
            panic!("expected Media::Audio");
        };
        assert_eq!(audio.sample_rate, 8_000);
        assert_eq!(audio.channel_count(), 1);
        assert_eq!(audio.frame_count(), 4);
    }
}

#[test]
fn pcm_round_trip_and_declared_lossiness() {
    let audio = sample_stereo_audio(44_100, 256);
    let media = Media::audio(audio);

    for fmt in [
        PcmSampleFormat::I16Le,
        PcmSampleFormat::I16Be,
        PcmSampleFormat::I24Le,
        PcmSampleFormat::I32Le,
        PcmSampleFormat::F32Le,
    ] {
        let cfg = PcmConfig {
            sample_rate: 44_100,
            channels: 2,
            sample_format: fmt,
        };
        let enc = PcmEncoder::with_config(cfg);
        let dec = PcmDecoder::with_config(cfg);
        assert!(enc.lossiness(&media).is_lossless());
        let bytes = encode_bytes(&enc, &media);
        let decoded = decode_bytes(&dec, &bytes);
        assert_eq!(decoded, media, "PCM round-trip failed for {fmt:?}");
    }

    // Mismatched sample rate should declare lossiness on headerless PCM.
    let mono_48k = Media::audio(Audio::new(48_000, vec![vec![0.0; 16]]));
    let default_enc = PcmEncoder::new();
    assert!(!default_enc.lossiness(&mono_48k).is_lossless());
}

#[test]
fn caf_symphonia_decode_self_generated() {
    let pcm: Vec<i16> = (0..128)
        .map(|i| {
            #[expect(clippy::cast_precision_loss, reason = "small test counter")]
            let s = ((i as f32) * 0.1).sin() * 16_000.0;
            #[expect(clippy::cast_possible_truncation, reason = "s in -16000..=16000")]
            {
                s.round() as i16
            }
        })
        .collect();
    let caf_bytes = build_minimal_caf(44_100, &pcm);
    let decoded = decode_bytes(&CafDecoder::new(), &caf_bytes);
    let Media::Audio { audio, .. } = decoded else {
        panic!("expected Media::Audio from CafDecoder");
    };
    assert_eq!(audio.sample_rate, 44_100);
    assert_eq!(audio.channel_count(), 1);
    assert_eq!(audio.frame_count(), 128);
}

#[test]
fn midi_round_trip_and_canonical_bytes() {
    let symbolic = sample_symbolic_midi();
    let media = Media::symbolic_audio(symbolic.clone());
    let enc = MidiEncoder::new();
    let dec = MidiDecoder::new();

    let bytes1 = encode_bytes(&enc, &media);
    let decoded = decode_bytes(&dec, &bytes1);
    assert_eq!(decoded, media);

    let bytes2 = encode_bytes(&enc, &decoded);
    assert_eq!(bytes1, bytes2);
}

#[test]
fn midi_to_audio_builtin_synth_produces_sound() {
    let adapter = MidiToAudioAdapter::new();
    assert!(!adapter.has_soundfont());
    let media = Media::symbolic_audio(sample_symbolic_midi());
    let out = adapter.adapt(media).expect("builtin synth succeeded");
    let Media::Audio { audio, .. } = out else {
        panic!("expected Media::Audio");
    };
    assert_eq!(audio.sample_rate, 44_100);
    assert_eq!(audio.channel_count(), 2);
    assert!(audio.frame_count() > 10_000);
    let peak = audio
        .channels
        .iter()
        .flatten()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    assert!(peak > 0.05, "expected audible signal, got peak {peak}");
    assert!(peak <= 1.0, "expected bounded signal, got peak {peak}");
}

#[test]
fn midi_to_audio_rustysynth_with_generated_sf2() {
    let sf2 = build_minimal_sf2();
    let adapter = MidiToAudioAdapter::with_soundfont(&sf2).expect("SF2 parsed cleanly");
    assert!(adapter.has_soundfont());

    let media = Media::symbolic_audio(sample_symbolic_midi());
    let out = adapter.adapt(media).expect("rustysynth render succeeded");
    let Media::Audio { audio, .. } = out else {
        panic!("expected Media::Audio");
    };
    assert_eq!(audio.sample_rate, 44_100);
    assert_eq!(audio.channel_count(), 2);
    assert!(audio.frame_count() > 10_000);
    let peak = audio
        .channels
        .iter()
        .flatten()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    assert!(
        peak > 0.01,
        "expected audible rustysynth output, got peak {peak}"
    );
}

#[test]
fn end_to_end_graph_midi_to_wav_flac_au_aiff() {
    let mut registry = Registry::new();
    register_all(&mut registry);
    let graph = ConversionGraph::new(registry);

    let midi_bytes = encode_bytes(
        &MidiEncoder::new(),
        &Media::symbolic_audio(sample_symbolic_midi()),
    );

    for target in ["wav", "flac", "au", "aiff"] {
        let mut src = Cursor::new(midi_bytes.as_slice());
        let mut dst = Vec::new();
        let report = graph
            .convert(
                &FormatId::new("midi"),
                &FormatId::new(target),
                &mut src,
                &mut dst,
            )
            .unwrap_or_else(|err| panic!("midi -> {target} failed: {err}"));
        assert!(!dst.is_empty(), "midi -> {target} produced empty output");
        assert!(
            report.lossiness.iter().any(|l| !l.is_lossless()),
            "midi -> {target} should record cross-medium synthesis lossiness"
        );
    }
}

#[test]
fn decoders_reject_corrupt_inputs_gracefully() {
    let garbage = b"not a valid audio file at all";
    let decoders: Vec<Box<dyn Decoder>> = vec![
        Box::new(WavDecoder::new()),
        Box::new(FlacDecoder::new()),
        Box::new(OggVorbisDecoder::new()),
        Box::new(Mp3Decoder::new()),
        Box::new(AacDecoder::new()),
        Box::new(AlacDecoder::new()),
        Box::new(CafDecoder::new()),
        Box::new(AiffDecoder::new()),
        Box::new(AuDecoder::new()),
        Box::new(MidiDecoder::new()),
    ];

    for dec in decoders {
        let mut cursor = Cursor::new(garbage.as_slice());
        let res = dec.decode(&mut cursor);
        assert!(
            res.is_err(),
            "decoder `{}` should reject garbage bytes",
            dec.format().id
        );
    }

    // Regression: crafted 24-byte AU header claiming absurd channel counts must
    // return an error instead of attempting a multi-GB allocation.
    for bogus_channels in [0x3FFF_FFFF_u32, u32::MAX] {
        let mut crafted = Vec::with_capacity(24);
        crafted.extend_from_slice(b".snd");
        crafted.extend_from_slice(&24_u32.to_be_bytes());
        crafted.extend_from_slice(&0_u32.to_be_bytes());
        crafted.extend_from_slice(&3_u32.to_be_bytes());
        crafted.extend_from_slice(&44_100_u32.to_be_bytes());
        crafted.extend_from_slice(&bogus_channels.to_be_bytes());
        let mut cursor = Cursor::new(crafted.as_slice());
        assert!(
            AuDecoder::new().decode(&mut cursor).is_err(),
            "AU decoder must reject channel count {bogus_channels:#x}"
        );
    }
}
