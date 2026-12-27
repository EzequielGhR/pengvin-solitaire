//! M5 sound (PLAN.md §5): synthesized audio cues — pure f32 waveform generators, no audio
//! files. Each [`Event`] maps to one clip, generated once at init by `lib.rs` and played via
//! `host.audio().play_pcm`. The synth follows Game-DeVIce's `atm.rs` pattern: square-wave
//! notes with soft edges and a decay envelope, geometric pitch sweeps, mixed voices.
//!
//! This module is pure DSP over plain Rust (no pengvin imports, no IO), so `tests/sound.rs`
//! pins waveform shape headless — no game process needed (AGENTS.md §5).

/// The cue a press outcome calls for. `ui.rs` emits these from press results; `lib.rs`
/// drains them and plays the matching clip (skipped entirely when sound is off).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// A card was drawn from the stock to the waste.
    Draw,
    /// A card or run was placed legally.
    Place,
    /// An illegal move was attempted (rejected placement).
    Invalid,
    /// The empty stock recycled the waste back into play.
    Recycle,
    /// The game was won: an ascending arpeggio.
    Win,
}

/// Every event, in enum order — `lib.rs` pre-generates one clip per event, indexed by
/// `Event as usize`.
pub const EVENTS: [Event; 5] = [Event::Draw, Event::Place, Event::Invalid, Event::Recycle, Event::Win];

/// Sample rate for every clip (mono f32, in [-1, 1]); same as Game-DeVIce's `atm.rs`.
pub const RATE: u32 = 44_100;

/// Number of samples in `ms` milliseconds at [`RATE`].
fn samples(ms: u32) -> usize {
    RATE as usize * ms as usize / 1000
}

/// One square-wave note per entry in `notes`: (pitch in Hz, 0 = a rest; length in ms),
/// each with a linear decay envelope and soft edges, so nothing clicks at a note boundary.
fn voice(notes: &[(f32, u32)], duty: f32, gain: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(pitch, ms) in notes {
        let n = samples(ms);
        let mut phase = 0f32;
        for i in 0..n {
            phase = (phase + pitch / RATE as f32).fract();
            let t = i as f32 / n as f32;
            // No click at either end: ramp in over the first 60 samples, ramp out over
            // the last 200; a linear fade across the note's length on top.
            let soft = (i as f32 / 60.0).min((n - i) as f32 / 200.0).min(1.0);
            let level = if pitch > 0.0 { (1.0 - 0.75 * t) * soft * gain } else { 0.0 };
            out.push(if phase < duty { level } else { -level });
        }
    }
    out
}

/// The same note sequence as square waves, but sine — a rounder, softer cue (the place thunk).
fn sine_voice(notes: &[(f32, u32)], gain: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(pitch, ms) in notes {
        let n = samples(ms);
        let mut phase = 0f32;
        for i in 0..n {
            phase = (phase + pitch / RATE as f32).fract();
            let t = i as f32 / n as f32;
            let soft = (i as f32 / 60.0).min((n - i) as f32 / 200.0).min(1.0);
            let level = if pitch > 0.0 { (1.0 - 0.75 * t) * soft * gain } else { 0.0 };
            out.push((phase * std::f32::consts::TAU).sin() * level);
        }
    }
    out
}

/// A glide from `from` to `to` Hz over `ms` milliseconds: short square notes stepping the
/// pitch geometrically (Game-DeVIce's `atm.rs` sweep, retuned for the recycle cue).
fn sweep(from: f32, to: f32, ms: u32, gain: f32) -> Vec<f32> {
    let steps = (ms / 12).max(1);
    let notes: Vec<(f32, u32)> = (0..steps)
        .map(|i| (from * (to / from).powf(i as f32 / steps as f32), 12))
        .collect();
    voice(&notes, 0.25, gain)
}

/// Sum two clips sample-wise, zero-padding the shorter one.
fn mix(mut a: Vec<f32>, b: &[f32]) -> Vec<f32> {
    a.resize(a.len().max(b.len()), 0.0);
    a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
    a
}

/// The clip for one event: pre-generated once at init (`lib.rs`), played on a clip slot.
/// Every cue is short and quiet by design — gains stay well under full scale, and each
/// clip starts and ends at (near) zero so nothing clicks.
pub fn clip(e: Event) -> Vec<f32> {
    match e {
        // A short high click per stock draw.
        Event::Draw => voice(&[(1175.0, 28)], 0.5, 0.07),
        // A low soft thud when a card or run lands.
        Event::Place => sine_voice(&[(196.0, 80)], 0.12),
        // The rejected-move buzz: two low bursts with a rest between (Game-DeVIce's "No").
        Event::Invalid => voice(&[(185.0, 90), (0.0, 30), (185.0, 140)], 0.25, 0.09),
        // The waste sweeping back into the stock: an rising glide.
        Event::Recycle => sweep(330.0, 1760.0, 500, 0.08),
        // The win arpeggio: C5-E5-G5-C6 melody over a C4-G4-G4-C5 bass.
        Event::Win => mix(
            voice(&[(523.0, 110), (659.0, 110), (784.0, 110), (1047.0, 420)], 0.5, 0.09),
            &sine_voice(&[(262.0, 220), (392.0, 110), (392.0, 110), (523.0, 420)], 0.05),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_is_bounded_and_in_range() {
        for &e in EVENTS.iter() {
            let v = clip(e);
            assert!(!v.is_empty(), "{e:?} must make sound");
            // Nothing here is longer than the win arpeggio (~1 s at 44.1 kHz).
            assert!(v.len() < RATE as usize, "{e:?} is unreasonably long");
            // Gains are baked in well under full scale; 0.25 leaves headroom for the mix.
            assert!(v.iter().all(|x| x.abs() <= 0.25), "{e:?} is too loud");
        }
    }

    #[test]
    fn clips_are_deterministic() {
        for &e in EVENTS.iter() {
            assert_eq!(clip(e), clip(e), "{e:?} must be stable (fixed-seed deals stay in sync)");
        }
    }
}