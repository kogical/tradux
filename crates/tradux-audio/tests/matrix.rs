//! `A -> B -> A` round-trip matrix verification for `tradux-audio` using
//! `tradux-test-harness`.

#![cfg(feature = "all")]

use std::f32::consts::TAU;

use tradux_audio::AiffEncoder;
use tradux_audio::AuEncoder;
use tradux_audio::FlacEncoder;
use tradux_audio::MidiEncoder;
use tradux_audio::PcmEncoder;
use tradux_audio::WavEncoder;
use tradux_audio::register_all;
use tradux_core::Audio;
use tradux_core::ConversionGraph;
use tradux_core::Encoder;
use tradux_core::FormatId;
use tradux_core::Media;
use tradux_core::MidiEvent;
use tradux_core::MidiTrack;
use tradux_core::Registry;
use tradux_core::SymbolicAudio;
use tradux_core::TimedMidiEvent;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;

const PROVENANCE: &str = "self-generated, MIT OR Apache-2.0";

fn sine_audio_16bit_grid() -> Media {
    let sample_rate = 44_100_u32;
    let frames = 512_usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    #[expect(clippy::cast_precision_loss, reason = "sample rate fits in f32")]
    let sr = sample_rate as f32;
    for i in 0..frames {
        #[expect(clippy::cast_precision_loss, reason = "frame index fits in f32")]
        let t = (i as f32) / sr;
        let l = (TAU * 440.0 * t).sin() * 0.5;
        let r = (TAU * 660.0 * t).sin() * 0.5;
        #[expect(clippy::cast_possible_truncation, reason = "bounded sample")]
        let l_q = f32::from((l * 32_768.0).round() as i16) / 32_768.0;
        #[expect(clippy::cast_possible_truncation, reason = "bounded sample")]
        let r_q = f32::from((r * 32_768.0).round() as i16) / 32_768.0;
        left.push(l_q);
        right.push(r_q);
    }
    Media::audio(Audio::new(sample_rate, vec![left, right]))
}

fn tiny_midi() -> Media {
    let mut track = MidiTrack::new();
    track.events = vec![
        TimedMidiEvent::new(
            0,
            MidiEvent::Tempo {
                microseconds_per_beat: 500_000,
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
            240,
            MidiEvent::NoteOff {
                channel: 0,
                key: 60,
                velocity: 0,
            },
        ),
        TimedMidiEvent::new(0, MidiEvent::EndOfTrack),
    ];
    Media::symbolic_audio(SymbolicAudio::new(480, vec![track]))
}

fn encode(enc: &dyn Encoder, media: &Media) -> Vec<u8> {
    let mut buf = Vec::new();
    enc.encode(media, &mut buf).expect("fixture encode");
    buf
}

#[test]
fn audio_round_trip_matrix_is_byte_identical() {
    let mut registry = Registry::new();
    register_all(&mut registry);
    let graph = ConversionGraph::new(registry);
    let runner = MatrixRunner::new(&graph);

    let audio = sine_audio_16bit_grid();
    let midi = tiny_midi();

    let samples = vec![
        Sample::new(
            "sine-440",
            "wav",
            encode(&WavEncoder::new(), &audio),
            PROVENANCE,
        ),
        Sample::new(
            "sine-440",
            "flac",
            encode(&FlacEncoder::new(), &audio),
            PROVENANCE,
        ),
        Sample::new(
            "sine-440",
            "aiff",
            encode(&AiffEncoder::new(), &audio),
            PROVENANCE,
        ),
        Sample::new(
            "sine-440",
            "au",
            encode(&AuEncoder::new(), &audio),
            PROVENANCE,
        ),
        Sample::new(
            "sine-440",
            "pcm",
            encode(&PcmEncoder::new(), &audio),
            PROVENANCE,
        ),
        Sample::new(
            "scale-c4",
            "midi",
            encode(&MidiEncoder::new(), &midi),
            PROVENANCE,
        ),
    ];

    let targets: Vec<FormatId> = ["wav", "flac", "aiff", "au", "pcm", "midi"]
        .into_iter()
        .map(FormatId::new)
        .collect();

    let report = runner.run_matrix(&samples, &targets);
    assert!(
        report.all_passed(),
        "matrix had failures:\n{}",
        report.to_markdown()
    );

    // 5x5 lossless audio pairs + 1x1 midi pair = 26 entries.
    assert_eq!(report.entries.len(), 26);

    for entry in &report.entries {
        assert_eq!(
            entry.class,
            RoundTripClass::ByteIdentical,
            "expected ByteIdentical for {} -> {} -> {} ({}), got {:?} ({:?})",
            entry.from,
            entry.via,
            entry.from,
            entry.sample,
            entry.class,
            entry.detail
        );
    }
}
