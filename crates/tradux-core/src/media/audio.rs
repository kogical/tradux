//! Universal sampled audio (planar PCM) and symbolic music (MIDI) representations.

/// Speaker / channel layout for sampled audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChannelConfig {
    /// Single mono channel.
    Mono,
    /// Two-channel stereo (left, right).
    Stereo,
    /// 5.1 surround (FL, FR, FC, LFE, BL, BR).
    Surround51,
    /// 7.1 surround.
    Surround71,
    /// Arbitrary channel count without a standard speaker layout.
    Custom(u16),
}

impl ChannelConfig {
    /// Infer a standard [`ChannelConfig`] from a channel count.
    #[must_use]
    pub fn from_count(count: usize) -> Self {
        match count {
            1 => Self::Mono,
            2 => Self::Stereo,
            6 => Self::Surround51,
            8 => Self::Surround71,
            other => Self::Custom(u16::try_from(other).unwrap_or(u16::MAX)),
        }
    }

    /// Number of channels represented by this configuration.
    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom(n) => n as usize,
        }
    }
}

/// Universal sampled PCM audio in planar 32-bit float layout.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Audio {
    /// Sample rate in Hz (for example `44100` or `48000`).
    pub sample_rate: u32,
    /// Channel layout configuration.
    pub channel_config: ChannelConfig,
    /// Planar PCM samples (`channels[ch][frame]`), nominally in `-1.0..=1.0`.
    pub channels: Vec<Vec<f32>>,
}

impl Audio {
    /// Construct a planar [`Audio`] buffer, inferring [`ChannelConfig`] from
    /// `channels.len()`.
    #[must_use]
    pub fn new(sample_rate: u32, channels: Vec<Vec<f32>>) -> Self {
        let channel_config = ChannelConfig::from_count(channels.len());
        Self {
            sample_rate,
            channel_config,
            channels,
        }
    }

    /// Number of audio channels.
    #[must_use]
    pub const fn channel_count(&self) -> usize {
        self.channels.len()
    }

    /// Number of sample frames per channel (0 if there are no channels).
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// Duration of the audio in seconds (`0.0` if `sample_rate == 0`).
    #[must_use]
    pub fn duration_secs(&self) -> f64 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "audio frame counts fit comfortably in f64 mantissa for duration"
        )]
        let frames = self.frame_count() as f64;
        frames / f64::from(self.sample_rate)
    }

    /// Construct planar [`Audio`] from interleaved `f32` samples.
    #[must_use]
    pub fn from_interleaved_f32(sample_rate: u32, channel_count: usize, samples: &[f32]) -> Self {
        if channel_count == 0 {
            return Self::new(sample_rate, Vec::new());
        }
        let frames = samples.len() / channel_count;
        let mut channels = vec![Vec::with_capacity(frames); channel_count];
        for frame in samples.chunks_exact(channel_count) {
            for (ch, &sample) in frame.iter().enumerate() {
                channels[ch].push(sample);
            }
        }
        Self::new(sample_rate, channels)
    }

    /// Interleave all channels into a single `Vec<f32>`.
    #[must_use]
    pub fn to_interleaved_f32(&self) -> Vec<f32> {
        let ch_count = self.channels.len();
        let frames = self.frame_count();
        let mut out = Vec::with_capacity(ch_count * frames);
        for frame in 0..frames {
            for ch in &self.channels {
                out.push(ch.get(frame).copied().unwrap_or(0.0));
            }
        }
        out
    }

    /// Construct planar [`Audio`] from interleaved signed 16-bit PCM samples.
    #[must_use]
    pub fn from_interleaved_i16(sample_rate: u32, channel_count: usize, samples: &[i16]) -> Self {
        if channel_count == 0 {
            return Self::new(sample_rate, Vec::new());
        }
        let frames = samples.len() / channel_count;
        let mut channels = vec![Vec::with_capacity(frames); channel_count];
        for frame in samples.chunks_exact(channel_count) {
            for (ch, &sample) in frame.iter().enumerate() {
                channels[ch].push(f32::from(sample) / 32768.0);
            }
        }
        Self::new(sample_rate, channels)
    }

    /// Interleave and quantise all channels into signed 16-bit PCM samples.
    #[must_use]
    pub fn to_interleaved_i16(&self) -> Vec<i16> {
        let ch_count = self.channels.len();
        let frames = self.frame_count();
        let mut out = Vec::with_capacity(ch_count * frames);
        for frame in 0..frames {
            for ch in &self.channels {
                let sample = ch.get(frame).copied().unwrap_or(0.0);
                out.push(f32_to_i16(sample));
            }
        }
        out
    }
}

fn f32_to_i16(sample: f32) -> i16 {
    let scaled = (sample.clamp(-1.0, 1.0) * 32767.0).round();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "scaled is clamped to -32767.0..=32767.0 which fits in i16"
    )]
    {
        scaled as i16
    }
}

/// Universal symbolic music representation (Standard MIDI File model).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SymbolicAudio {
    /// Timing resolution in ticks per quarter note (PPQN).
    pub ticks_per_beat: u16,
    /// Ordered MIDI tracks.
    pub tracks: Vec<MidiTrack>,
}

impl SymbolicAudio {
    /// Construct a [`SymbolicAudio`] sequence with the given timing resolution
    /// and tracks.
    #[must_use]
    pub const fn new(ticks_per_beat: u16, tracks: Vec<MidiTrack>) -> Self {
        Self {
            ticks_per_beat,
            tracks,
        }
    }
}

/// A single MIDI track containing chronologically ordered delta-timed events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MidiTrack {
    /// Optional human-readable track name.
    pub name: Option<String>,
    /// Chronological sequence of delta-timed MIDI events.
    pub events: Vec<TimedMidiEvent>,
}

impl MidiTrack {
    /// Construct an empty [`MidiTrack`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            name: None,
            events: Vec::new(),
        }
    }
}

/// A [`MidiEvent`] paired with its delta time in ticks since the previous event.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimedMidiEvent {
    /// Delta time in ticks since the previous event in the track.
    pub delta_ticks: u32,
    /// Event payload.
    pub event: MidiEvent,
}

impl TimedMidiEvent {
    /// Construct a new [`TimedMidiEvent`].
    #[must_use]
    pub const fn new(delta_ticks: u32, event: MidiEvent) -> Self {
        Self { delta_ticks, event }
    }
}

/// Typed MIDI channel, meta, and system-exclusive events.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MidiEvent {
    /// Note-on message (`channel`: `0..16`, `key`: `0..128`, `velocity`: `0..128`).
    NoteOn {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// MIDI note number (`0..128`, middle C = 60).
        key: u8,
        /// Attack velocity (`0..128`).
        velocity: u8,
    },
    /// Note-off message (`channel`: `0..16`, `key`: `0..128`, `velocity`: `0..128`).
    NoteOff {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// MIDI note number (`0..128`).
        key: u8,
        /// Release velocity (`0..128`).
        velocity: u8,
    },
    /// Program (instrument patch) change.
    ProgramChange {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// General MIDI program number (`0..128`).
        program: u8,
    },
    /// Continuous controller change.
    ControlChange {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// Controller number (`0..128`).
        controller: u8,
        /// Controller value (`0..128`).
        value: u8,
    },
    /// Pitch wheel bend (`0..16384`, centre = `8192`).
    PitchBend {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// 14-bit pitch bend value (`0..16384`).
        value: u16,
    },
    /// Polyphonic key pressure (aftertouch).
    PolyAftertouch {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// MIDI note number (`0..128`).
        key: u8,
        /// Pressure value (`0..128`).
        pressure: u8,
    },
    /// Channel-wide pressure (aftertouch).
    ChannelAftertouch {
        /// MIDI channel (`0..16`).
        channel: u8,
        /// Pressure value (`0..128`).
        pressure: u8,
    },
    /// Tempo meta event in microseconds per quarter note.
    Tempo {
        /// Microseconds per quarter note (e.g. `500_000` for 120 BPM).
        microseconds_per_beat: u32,
    },
    /// Time signature meta event.
    TimeSignature {
        /// Numerator (beats per bar).
        numerator: u8,
        /// Negative power of two for the denominator (2 = quarter note, 3 = eighth).
        denominator_power: u8,
        /// MIDI clocks per metronome click.
        clocks_per_click: u8,
        /// Number of 32nd notes per MIDI quarter note.
        thirty_seconds_per_quarter: u8,
    },
    /// Track name meta event.
    TrackName(String),
    /// Generic text or lyric meta event.
    Text(String),
    /// End-of-track meta event.
    EndOfTrack,
    /// Uninterpreted MIDI meta event.
    Meta {
        /// Meta event type byte.
        meta_type: u8,
        /// Raw meta payload bytes.
        data: Vec<u8>,
    },
    /// System exclusive (`SysEx`) message payload.
    SysEx(Vec<u8>),
}
