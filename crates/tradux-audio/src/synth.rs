//! Cross-medium [`MidiToAudioAdapter`] converting [`Media::SymbolicAudio`]
//! (MIDI) into sampled [`Media::Audio`].
//!
//! Supports two synthesis backends:
//!
//! 1. **`SoundFont` (SF2)** via `rustysynth` when a `SoundFont` is provided with
//!    [`MidiToAudioAdapter::with_soundfont`] or
//!    [`MidiToAudioAdapter::with_soundfont_and_sample_rate`].
//! 2. **Built-in pure-Rust polyphonic wavetable / ADSR synthesizer** (default)
//!    so `MIDI -> WAV/FLAC/AU/AIFF` works out of the box with zero external
//!    `SoundFont` files.

use std::f32::consts::TAU;
use std::io::Cursor;
use std::sync::Arc;

use tradux_core::Adapter;
use tradux_core::Audio;
use tradux_core::Cost;
use tradux_core::Error;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::MidiEvent;
use tradux_core::Result;
use tradux_core::SymbolicAudio;

const ADAPTER_ID: &str = "midi-to-audio";
const DEFAULT_SAMPLE_RATE: u32 = 44_100;
const DEFAULT_TEMPO_US_PER_BEAT: u32 = 500_000; // 120 BPM
const TAIL_SECS: f64 = 0.25;
const MAX_DURATION_SECS: f64 = 600.0;

/// Cross-medium adapter that synthesises [`Media::SymbolicAudio`] into stereo
/// [`Media::Audio`].
#[derive(Clone)]
pub struct MidiToAudioAdapter {
    sample_rate: u32,
    soundfont: Option<Arc<rustysynth::SoundFont>>,
}

impl std::fmt::Debug for MidiToAudioAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiToAudioAdapter")
            .field("sample_rate", &self.sample_rate)
            .field("has_soundfont", &self.soundfont.is_some())
            .finish()
    }
}

impl Default for MidiToAudioAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiToAudioAdapter {
    /// Construct a [`MidiToAudioAdapter`] using the built-in pure-Rust
    /// polyphonic ADSR synthesizer at 44.1 kHz.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            soundfont: None,
        }
    }

    /// Construct a [`MidiToAudioAdapter`] with the built-in synthesizer at a
    /// custom sample rate in Hz.
    #[must_use]
    pub const fn with_sample_rate(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            soundfont: None,
        }
    }

    /// Construct a [`MidiToAudioAdapter`] backed by `rustysynth` using the
    /// supplied `SoundFont` 2 (`.sf2`) bytes at 44.1 kHz.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Adapt`] if the `SoundFont` bytes cannot be parsed.
    pub fn with_soundfont(sf2_bytes: &[u8]) -> Result<Self> {
        Self::with_soundfont_and_sample_rate(sf2_bytes, DEFAULT_SAMPLE_RATE)
    }

    /// Construct a [`MidiToAudioAdapter`] backed by `rustysynth` using the
    /// supplied `SoundFont` 2 (`.sf2`) bytes and a custom sample rate in Hz.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Adapt`] if the `SoundFont` bytes cannot be parsed.
    pub fn with_soundfont_and_sample_rate(sf2_bytes: &[u8], sample_rate: u32) -> Result<Self> {
        let mut cursor = Cursor::new(sf2_bytes);
        let sf = rustysynth::SoundFont::new(&mut cursor)
            .map_err(|err| Error::adapt(ADAPTER_ID, format!("failed to parse SF2: {err}")))?;
        Ok(Self {
            sample_rate,
            soundfont: Some(Arc::new(sf)),
        })
    }

    /// Configured output sample rate in Hz.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns `true` if a `SoundFont` (SF2) is loaded for `rustysynth`.
    #[must_use]
    pub const fn has_soundfont(&self) -> bool {
        self.soundfont.is_some()
    }
}

impl Adapter for MidiToAudioAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::SymbolicAudio
    }

    fn target_medium(&self) -> Medium {
        Medium::Audio
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec!["MIDI synthesis rasterises symbolic events into sampled audio"],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let (symbolic, metadata) = match media {
            Media::SymbolicAudio { symbolic, metadata } => (symbolic, metadata),
            other => {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::SymbolicAudio,
                    actual: other.medium(),
                });
            }
        };

        if self.sample_rate == 0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "output sample rate must be non-zero",
            ));
        }

        let timeline = build_timeline(&symbolic);
        let audio = if let Some(ref sf) = self.soundfont {
            render_rustysynth(sf, &timeline, self.sample_rate)?
        } else {
            render_builtin(&timeline, self.sample_rate)
        };

        Ok(Media::Audio { audio, metadata })
    }
}

/// An event scheduled at an absolute time in seconds.
#[derive(Debug, Clone)]
struct ScheduledEvent {
    time_secs: f64,
    event: MidiEvent,
}

/// Merge all tracks into a single time-sorted event list in seconds,
/// honouring tempo meta events across tracks.
fn build_timeline(symbolic: &SymbolicAudio) -> Vec<ScheduledEvent> {
    let ppqn = f64::from(symbolic.ticks_per_beat.max(1));

    // Step 1: Collect all events with absolute tick timestamps.
    let mut tick_events: Vec<(u64, usize, MidiEvent)> = Vec::new();
    for (track_idx, track) in symbolic.tracks.iter().enumerate() {
        let mut tick = 0_u64;
        for timed in &track.events {
            tick = tick.saturating_add(u64::from(timed.delta_ticks));
            tick_events.push((tick, track_idx, timed.event.clone()));
        }
    }
    tick_events.sort_by_key(|(tick, track_idx, _)| (*tick, *track_idx));

    // Step 2: Integrate tempo map to convert ticks to seconds.
    let mut result = Vec::with_capacity(tick_events.len());
    let mut last_tick = 0_u64;
    let mut current_time = 0.0_f64;
    let mut us_per_beat = f64::from(DEFAULT_TEMPO_US_PER_BEAT);

    for (tick, _track_idx, event) in tick_events {
        let delta_ticks = tick.saturating_sub(last_tick);
        #[expect(
            clippy::cast_precision_loss,
            reason = "MIDI tick deltas fit comfortably in f64 mantissa"
        )]
        let delta_secs = (delta_ticks as f64 / ppqn) * (us_per_beat / 1_000_000.0);
        current_time = (current_time + delta_secs).min(MAX_DURATION_SECS);
        last_tick = tick;

        if let MidiEvent::Tempo {
            microseconds_per_beat,
        } = event
            && microseconds_per_beat > 0
        {
            us_per_beat = f64::from(microseconds_per_beat);
        }

        result.push(ScheduledEvent {
            time_secs: current_time,
            event,
        });
    }

    result
}

fn total_frames(timeline: &[ScheduledEvent], sample_rate: u32) -> usize {
    let end_secs = timeline
        .last()
        .map_or(0.0, |ev| ev.time_secs)
        .min(MAX_DURATION_SECS)
        + TAIL_SECS;
    let frames_f = (end_secs * f64::from(sample_rate)).ceil().max(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "frames_f is clamped to positive values <= MAX_DURATION_SECS * sample_rate"
    )]
    {
        frames_f as usize
    }
}

/// Render scheduled MIDI events using `rustysynth` and a `SoundFont` 2 bank.
fn render_rustysynth(
    soundfont: &Arc<rustysynth::SoundFont>,
    timeline: &[ScheduledEvent],
    sample_rate: u32,
) -> Result<Audio> {
    let sr_i32 = i32::try_from(sample_rate)
        .map_err(|_| Error::adapt(ADAPTER_ID, "sample rate exceeds i32::MAX"))?;
    let settings = rustysynth::SynthesizerSettings::new(sr_i32);
    let mut synth = rustysynth::Synthesizer::new(soundfont, &settings)
        .map_err(|err| Error::adapt(ADAPTER_ID, format!("rustysynth init failed: {err}")))?;

    let frames = total_frames(timeline, sample_rate);
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];

    let mut pos = 0_usize;
    let mut ev_idx = 0_usize;
    let sr_f = f64::from(sample_rate);

    while pos < frames {
        // Dispatch all events at or before `pos`.
        while ev_idx < timeline.len() {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "event frame index is non-negative and bounded"
            )]
            let ev_frame = (timeline[ev_idx].time_secs * sr_f).round() as usize;
            if ev_frame > pos {
                break;
            }
            dispatch_rustysynth_event(&mut synth, &timeline[ev_idx].event);
            ev_idx += 1;
        }

        let next_ev_frame = if ev_idx < timeline.len() {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "event frame index is non-negative and bounded"
            )]
            let f = (timeline[ev_idx].time_secs * sr_f).round() as usize;
            f.min(frames)
        } else {
            frames
        };

        let block_end = next_ev_frame.max(pos + 1).min(frames);
        let chunk = (block_end - pos).min(512);
        synth.render(&mut left[pos..pos + chunk], &mut right[pos..pos + chunk]);
        pos += chunk;
    }

    Ok(Audio::new(sample_rate, vec![left, right]))
}

fn dispatch_rustysynth_event(synth: &mut rustysynth::Synthesizer, event: &MidiEvent) {
    match *event {
        MidiEvent::NoteOn {
            channel,
            key,
            velocity,
        } => synth.process_midi_message(
            i32::from(channel),
            0x90,
            i32::from(key),
            i32::from(velocity),
        ),
        MidiEvent::NoteOff {
            channel,
            key,
            velocity,
        } => synth.process_midi_message(
            i32::from(channel),
            0x80,
            i32::from(key),
            i32::from(velocity),
        ),
        MidiEvent::ControlChange {
            channel,
            controller,
            value,
        } => synth.process_midi_message(
            i32::from(channel),
            0xB0,
            i32::from(controller),
            i32::from(value),
        ),
        MidiEvent::ProgramChange { channel, program } => {
            synth.process_midi_message(i32::from(channel), 0xC0, i32::from(program), 0);
        }
        MidiEvent::PitchBend { channel, value } => {
            let lsb = i32::from(value & 0x7F);
            let msb = i32::from((value >> 7) & 0x7F);
            synth.process_midi_message(i32::from(channel), 0xE0, lsb, msb);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Built-in pure-Rust polyphonic wavetable / ADSR fallback synthesizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum EnvStage {
    Attack,
    Decay,
    Sustain,
    Release,
    Finished,
}

#[derive(Debug, Clone)]
struct Voice {
    channel: u8,
    key: u8,
    velocity: f32,
    phase: f32,
    stage: EnvStage,
    env: f32,
    sustained: bool,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    volume: f32,
    expression: f32,
    pan: f32, // 0.0 = left, 0.5 = center, 1.0 = right
    pitch_bend_semitones: f32,
    sustain_pedal: bool,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            volume: 100.0 / 127.0,
            expression: 1.0,
            pan: 0.5,
            pitch_bend_semitones: 0.0,
            sustain_pedal: false,
        }
    }
}

fn midi_note_to_freq(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

/// Render scheduled MIDI events using a pure-Rust polyphonic additive sine +
/// harmonic wavetable synthesizer with ADSR envelopes.
fn render_builtin(timeline: &[ScheduledEvent], sample_rate: u32) -> Audio {
    let frames = total_frames(timeline, sample_rate);
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];

    #[expect(
        clippy::cast_precision_loss,
        reason = "audio sample rates fit accurately in f32"
    )]
    let sr = sample_rate as f32;
    let sr_f64 = f64::from(sample_rate);
    let attack_step = 1.0 / (0.010 * sr).max(1.0);
    let decay_step = 1.0 / (0.080 * sr).max(1.0);
    let sustain_level = 0.65_f32;
    let release_step = 1.0 / (0.150 * sr).max(1.0);

    let mut channels = [ChannelState::default(); 16];
    let mut voices: Vec<Voice> = Vec::new();
    let mut ev_idx = 0_usize;

    for frame in 0..frames {
        // Dispatch all MIDI events due at this frame.
        while ev_idx < timeline.len() {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "event frame index is non-negative and bounded"
            )]
            let ev_frame = (timeline[ev_idx].time_secs * sr_f64).round() as usize;
            if ev_frame > frame {
                break;
            }
            apply_builtin_event(&timeline[ev_idx].event, &mut channels, &mut voices);
            ev_idx += 1;
        }

        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;

        for voice in &mut voices {
            let ch_state = channels[usize::from(voice.channel & 0x0F)];
            // Advance ADSR envelope.
            match voice.stage {
                EnvStage::Attack => {
                    voice.env += attack_step;
                    if voice.env >= 1.0 {
                        voice.env = 1.0;
                        voice.stage = EnvStage::Decay;
                    }
                }
                EnvStage::Decay => {
                    voice.env -= decay_step * (1.0 - sustain_level);
                    if voice.env <= sustain_level {
                        voice.env = sustain_level;
                        voice.stage = EnvStage::Sustain;
                    }
                }
                EnvStage::Sustain => {}
                EnvStage::Release => {
                    voice.env -= release_step * sustain_level;
                    if voice.env <= 0.0 {
                        voice.env = 0.0;
                        voice.stage = EnvStage::Finished;
                        continue;
                    }
                }
                EnvStage::Finished => continue,
            }

            let note = f32::from(voice.key) + ch_state.pitch_bend_semitones;
            let freq = midi_note_to_freq(note);
            voice.phase = (voice.phase + freq / sr).fract();

            // Warm fundamental + gentle 2nd/3rd harmonics.
            let p = voice.phase * TAU;
            let osc = 0.72 * p.sin() + 0.20 * (2.0 * p).sin() + 0.08 * (3.0 * p).sin();
            let gain = voice.env * voice.velocity * ch_state.volume * ch_state.expression * 0.25;
            let sample = osc * gain;

            let pan_angle = ch_state.pan * std::f32::consts::FRAC_PI_2;
            mix_l += sample * pan_angle.cos();
            mix_r += sample * pan_angle.sin();
        }

        voices.retain(|v| !matches!(v.stage, EnvStage::Finished));

        // Soft limiter via tanh so polyphonic chords never hard-clip.
        left[frame] = mix_l.tanh();
        right[frame] = mix_r.tanh();
    }

    Audio::new(sample_rate, vec![left, right])
}

fn apply_builtin_event(
    event: &MidiEvent,
    channels: &mut [ChannelState; 16],
    voices: &mut Vec<Voice>,
) {
    match *event {
        MidiEvent::NoteOn {
            channel,
            key,
            velocity,
        } => {
            if velocity == 0 {
                release_note(channel, key, channels, voices);
            } else {
                // Retrigger if the same note is already sounding.
                for v in voices.iter_mut() {
                    if v.channel == channel && v.key == key {
                        v.stage = EnvStage::Release;
                    }
                }
                voices.push(Voice {
                    channel,
                    key,
                    velocity: f32::from(velocity) / 127.0,
                    phase: 0.0,
                    stage: EnvStage::Attack,
                    env: 0.0,
                    sustained: false,
                });
            }
        }
        MidiEvent::NoteOff { channel, key, .. } => {
            release_note(channel, key, channels, voices);
        }
        MidiEvent::ControlChange {
            channel,
            controller,
            value,
        } => {
            let ch = &mut channels[usize::from(channel & 0x0F)];
            match controller {
                7 => ch.volume = f32::from(value) / 127.0,
                10 => ch.pan = f32::from(value) / 127.0,
                11 => ch.expression = f32::from(value) / 127.0,
                64 => {
                    let down = value >= 64;
                    ch.sustain_pedal = down;
                    if !down {
                        for v in voices.iter_mut() {
                            if v.channel == channel && v.sustained {
                                v.sustained = false;
                                v.stage = EnvStage::Release;
                            }
                        }
                    }
                }
                120 | 123 => {
                    for v in voices.iter_mut() {
                        if v.channel == channel {
                            v.stage = EnvStage::Release;
                        }
                    }
                }
                _ => {}
            }
        }
        MidiEvent::PitchBend { channel, value } => {
            let ch = &mut channels[usize::from(channel & 0x0F)];
            // Standard +/- 2 semitones around center 8192.
            let centered = (f32::from(value) - 8192.0) / 8192.0;
            ch.pitch_bend_semitones = centered * 2.0;
        }
        _ => {}
    }
}

fn release_note(channel: u8, key: u8, channels: &[ChannelState; 16], voices: &mut [Voice]) {
    let sustain = channels[usize::from(channel & 0x0F)].sustain_pedal;
    for v in voices.iter_mut() {
        if v.channel == channel
            && v.key == key
            && !matches!(v.stage, EnvStage::Release | EnvStage::Finished)
        {
            if sustain {
                v.sustained = true;
            } else {
                v.stage = EnvStage::Release;
            }
        }
    }
}
