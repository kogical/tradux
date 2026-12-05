//! Standard MIDI File (SMF 1.0) decoder and encoder.
//!
//! Implemented clean-room using `midly` (decode) and a pure-Rust SMF 1.0
//! serializer (encode) against the public Standard MIDI Files 1.0
//! specification: <https://midi.org/standard-midi-files>.

#[cfg(feature = "midi-encode")]
use std::io;

#[cfg(feature = "midi-decode")]
use tradux_core::Decoder;
#[cfg(feature = "midi-encode")]
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::MidiEvent;
#[cfg(feature = "midi-decode")]
use tradux_core::MidiTrack;
#[cfg(feature = "midi-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;
#[cfg(feature = "midi-decode")]
use tradux_core::SymbolicAudio;
#[cfg(feature = "midi-decode")]
use tradux_core::TimedMidiEvent;

/// Static format descriptor for Standard MIDI Files (`.mid` / `.midi`).
pub static MIDI_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("midi"),
    name: "MIDI",
    medium: Medium::SymbolicAudio,
    extensions: &["mid", "midi", "smf"],
    mime_types: &["audio/midi", "audio/x-midi"],
    lossless: true,
};

/// Decodes Standard MIDI Files (SMF format 0/1/2) into [`Media::SymbolicAudio`].
#[cfg(feature = "midi-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MidiDecoder;

#[cfg(feature = "midi-decode")]
impl MidiDecoder {
    /// Construct a new [`MidiDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "midi-decode")]
fn convert_midly_event(kind: midly::TrackEventKind<'_>) -> MidiEvent {
    match kind {
        midly::TrackEventKind::Midi { channel, message } => {
            let ch = channel.as_int();
            match message {
                midly::MidiMessage::NoteOn { key, vel } => MidiEvent::NoteOn {
                    channel: ch,
                    key: key.as_int(),
                    velocity: vel.as_int(),
                },
                midly::MidiMessage::NoteOff { key, vel } => MidiEvent::NoteOff {
                    channel: ch,
                    key: key.as_int(),
                    velocity: vel.as_int(),
                },
                midly::MidiMessage::ProgramChange { program } => MidiEvent::ProgramChange {
                    channel: ch,
                    program: program.as_int(),
                },
                midly::MidiMessage::Controller { controller, value } => MidiEvent::ControlChange {
                    channel: ch,
                    controller: controller.as_int(),
                    value: value.as_int(),
                },
                midly::MidiMessage::PitchBend { bend } => MidiEvent::PitchBend {
                    channel: ch,
                    value: bend.0.as_int(),
                },
                midly::MidiMessage::Aftertouch { key, vel } => MidiEvent::PolyAftertouch {
                    channel: ch,
                    key: key.as_int(),
                    pressure: vel.as_int(),
                },
                midly::MidiMessage::ChannelAftertouch { vel } => MidiEvent::ChannelAftertouch {
                    channel: ch,
                    pressure: vel.as_int(),
                },
            }
        }
        midly::TrackEventKind::SysEx(data) | midly::TrackEventKind::Escape(data) => {
            MidiEvent::SysEx(data.to_vec())
        }
        midly::TrackEventKind::Meta(meta) => convert_midly_meta(meta),
    }
}

#[cfg(feature = "midi-decode")]
fn convert_midly_meta(meta: midly::MetaMessage<'_>) -> MidiEvent {
    match meta {
        midly::MetaMessage::TrackName(bytes) => {
            MidiEvent::TrackName(String::from_utf8_lossy(bytes).into_owned())
        }
        midly::MetaMessage::Text(bytes) => {
            MidiEvent::Text(String::from_utf8_lossy(bytes).into_owned())
        }
        midly::MetaMessage::Tempo(tempo) => MidiEvent::Tempo {
            microseconds_per_beat: tempo.as_int(),
        },
        midly::MetaMessage::TimeSignature(num, den, clocks, thirty_seconds) => {
            MidiEvent::TimeSignature {
                numerator: num,
                denominator_power: den,
                clocks_per_click: clocks,
                thirty_seconds_per_quarter: thirty_seconds,
            }
        }
        midly::MetaMessage::EndOfTrack => MidiEvent::EndOfTrack,
        midly::MetaMessage::TrackNumber(Some(n)) => MidiEvent::Meta {
            meta_type: 0x00,
            data: n.to_be_bytes().to_vec(),
        },
        midly::MetaMessage::TrackNumber(None) => MidiEvent::Meta {
            meta_type: 0x00,
            data: Vec::new(),
        },
        midly::MetaMessage::Copyright(b) => MidiEvent::Meta {
            meta_type: 0x02,
            data: b.to_vec(),
        },
        midly::MetaMessage::InstrumentName(b) => MidiEvent::Meta {
            meta_type: 0x04,
            data: b.to_vec(),
        },
        midly::MetaMessage::Lyric(b) => MidiEvent::Meta {
            meta_type: 0x05,
            data: b.to_vec(),
        },
        midly::MetaMessage::Marker(b) => MidiEvent::Meta {
            meta_type: 0x06,
            data: b.to_vec(),
        },
        midly::MetaMessage::CuePoint(b) => MidiEvent::Meta {
            meta_type: 0x07,
            data: b.to_vec(),
        },
        midly::MetaMessage::ProgramName(b) => MidiEvent::Meta {
            meta_type: 0x08,
            data: b.to_vec(),
        },
        midly::MetaMessage::DeviceName(b) => MidiEvent::Meta {
            meta_type: 0x09,
            data: b.to_vec(),
        },
        midly::MetaMessage::MidiChannel(ch) => MidiEvent::Meta {
            meta_type: 0x20,
            data: vec![ch.as_int()],
        },
        midly::MetaMessage::MidiPort(port) => MidiEvent::Meta {
            meta_type: 0x21,
            data: vec![port.as_int()],
        },
        midly::MetaMessage::SmpteOffset(t) => MidiEvent::Meta {
            meta_type: 0x54,
            data: vec![t.hour(), t.minute(), t.second(), t.frame(), t.subframe()],
        },
        midly::MetaMessage::KeySignature(sf, minor) => MidiEvent::Meta {
            meta_type: 0x59,
            #[expect(
                clippy::cast_sign_loss,
                reason = "SMF key signature stores signed sharps/flats as a single two's-complement byte"
            )]
            data: vec![sf as u8, u8::from(minor)],
        },
        midly::MetaMessage::SequencerSpecific(b) => MidiEvent::Meta {
            meta_type: 0x7F,
            data: b.to_vec(),
        },
        midly::MetaMessage::Unknown(ty, b) => MidiEvent::Meta {
            meta_type: ty,
            data: b.to_vec(),
        },
    }
}

#[cfg(feature = "midi-decode")]
impl Decoder for MidiDecoder {
    fn format(&self) -> &FormatInfo {
        &MIDI_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;

        let smf = midly::Smf::parse(&bytes)
            .map_err(|err| Error::decode(MIDI_FORMAT.id.clone(), err.to_string()))?;

        let ticks_per_beat = match smf.header.timing {
            midly::Timing::Metrical(ppqn) => ppqn.as_int(),
            midly::Timing::Timecode(fps, subframe) => {
                let fps_num = u16::from(fps.as_int());
                fps_num.saturating_mul(u16::from(subframe)).max(1)
            }
        };

        let mut tracks = Vec::with_capacity(smf.tracks.len());
        for raw_track in smf.tracks {
            let mut track = MidiTrack::new();
            for raw_event in raw_track {
                let event = convert_midly_event(raw_event.kind);
                if let MidiEvent::TrackName(ref name) = event
                    && track.name.is_none()
                {
                    track.name = Some(name.clone());
                }
                track
                    .events
                    .push(TimedMidiEvent::new(raw_event.delta.as_int(), event));
            }
            tracks.push(track);
        }

        Ok(Media::symbolic_audio(SymbolicAudio::new(
            ticks_per_beat,
            tracks,
        )))
    }
}

/// Pure-Rust Standard MIDI File (SMF 1.0) encoder.
#[cfg(feature = "midi-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct MidiEncoder;

#[cfg(feature = "midi-encode")]
impl MidiEncoder {
    /// Construct a new [`MidiEncoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "midi-encode")]
fn write_vlq(mut value: u32, out: &mut Vec<u8>) {
    let mut buf = [0_u8; 5];
    let mut len = 0_usize;
    buf[len] = (value & 0x7F) as u8;
    len += 1;
    value >>= 7;
    while value > 0 {
        buf[len] = ((value & 0x7F) as u8) | 0x80;
        len += 1;
        value >>= 7;
    }
    for byte in buf[..len].iter().rev() {
        out.push(*byte);
    }
}

#[cfg(feature = "midi-encode")]
fn write_meta(meta_type: u8, payload: &[u8], out: &mut Vec<u8>) {
    out.push(0xFF);
    out.push(meta_type & 0x7F);
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    write_vlq(len, out);
    out.extend_from_slice(payload);
}

#[cfg(feature = "midi-encode")]
fn encode_event(event: &MidiEvent, out: &mut Vec<u8>) {
    match event {
        MidiEvent::NoteOff {
            channel,
            key,
            velocity,
        } => {
            out.push(0x80 | (channel & 0x0F));
            out.push(key & 0x7F);
            out.push(velocity & 0x7F);
        }
        MidiEvent::NoteOn {
            channel,
            key,
            velocity,
        } => {
            out.push(0x90 | (channel & 0x0F));
            out.push(key & 0x7F);
            out.push(velocity & 0x7F);
        }
        MidiEvent::PolyAftertouch {
            channel,
            key,
            pressure,
        } => {
            out.push(0xA0 | (channel & 0x0F));
            out.push(key & 0x7F);
            out.push(pressure & 0x7F);
        }
        MidiEvent::ControlChange {
            channel,
            controller,
            value,
        } => {
            out.push(0xB0 | (channel & 0x0F));
            out.push(controller & 0x7F);
            out.push(value & 0x7F);
        }
        MidiEvent::ProgramChange { channel, program } => {
            out.push(0xC0 | (channel & 0x0F));
            out.push(program & 0x7F);
        }
        MidiEvent::ChannelAftertouch { channel, pressure } => {
            out.push(0xD0 | (channel & 0x0F));
            out.push(pressure & 0x7F);
        }
        MidiEvent::PitchBend { channel, value } => {
            let clamped = (*value).min(0x3FFF);
            let lsb = (clamped & 0x7F) as u8;
            let msb = ((clamped >> 7) & 0x7F) as u8;
            out.push(0xE0 | (channel & 0x0F));
            out.push(lsb);
            out.push(msb);
        }
        MidiEvent::Tempo {
            microseconds_per_beat,
        } => {
            let b = microseconds_per_beat.to_be_bytes();
            write_meta(0x51, &b[1..4], out);
        }
        MidiEvent::TimeSignature {
            numerator,
            denominator_power,
            clocks_per_click,
            thirty_seconds_per_quarter,
        } => {
            write_meta(
                0x58,
                &[
                    *numerator,
                    *denominator_power,
                    *clocks_per_click,
                    *thirty_seconds_per_quarter,
                ],
                out,
            );
        }
        MidiEvent::TrackName(name) => write_meta(0x03, name.as_bytes(), out),
        MidiEvent::Text(text) => write_meta(0x01, text.as_bytes(), out),
        MidiEvent::EndOfTrack => write_meta(0x2F, &[], out),
        MidiEvent::Meta { meta_type, data } => write_meta(*meta_type, data, out),
        MidiEvent::SysEx(data) => {
            out.push(0xF0);
            let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
            write_vlq(len, out);
            out.extend_from_slice(data);
        }
        _ => {}
    }
}

#[cfg(feature = "midi-encode")]
impl Encoder for MidiEncoder {
    fn format(&self) -> &FormatInfo {
        &MIDI_FORMAT
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let symbolic = match media {
            Media::SymbolicAudio { symbolic, .. } => symbolic,
            other => {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::SymbolicAudio,
                    actual: other.medium(),
                });
            }
        };

        if symbolic.ticks_per_beat == 0 || symbolic.ticks_per_beat > 0x7FFF {
            return Err(Error::encode(
                MIDI_FORMAT.id.clone(),
                "ticks_per_beat must be in 1..=32767 for metrical SMF timing",
            ));
        }
        let track_count = u16::try_from(symbolic.tracks.len())
            .map_err(|_| Error::encode(MIDI_FORMAT.id.clone(), "too many tracks for SMF"))?;

        // SMF format 0 for single track, format 1 for multi-track.
        let smf_format: u16 = u16::from(track_count > 1);

        // MThd header chunk
        dst.write_all(b"MThd")?;
        dst.write_all(&6_u32.to_be_bytes())?;
        dst.write_all(&smf_format.to_be_bytes())?;
        dst.write_all(&track_count.to_be_bytes())?;
        dst.write_all(&symbolic.ticks_per_beat.to_be_bytes())?;

        for track in &symbolic.tracks {
            let mut body = Vec::new();
            let mut has_eot = false;
            for timed in &track.events {
                write_vlq(timed.delta_ticks, &mut body);
                if matches!(timed.event, MidiEvent::EndOfTrack) {
                    has_eot = true;
                }
                encode_event(&timed.event, &mut body);
            }
            if !has_eot {
                write_vlq(0, &mut body);
                write_meta(0x2F, &[], &mut body);
            }

            let len = u32::try_from(body.len()).map_err(|_| {
                Error::encode(MIDI_FORMAT.id.clone(), "MIDI track exceeds 4 GiB limit")
            })?;
            dst.write_all(b"MTrk")?;
            dst.write_all(&len.to_be_bytes())?;
            dst.write_all(&body)?;
        }

        Ok(())
    }
}
