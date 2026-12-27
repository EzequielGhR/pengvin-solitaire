//! M5 acceptance tests for the sound layer (PLAN.md §5): waveform shape (length, range,
//! envelope) and the event → sound mapping, all headless — plain f32 vectors, no PengVIn
//! process, no audio device (AGENTS.md §5).
//!
//! The synth itself lives in `src/sound.rs` (pure DSP, Game-DeVIce's `atm.rs` pattern);
//! these tests pin its contract so a stray edit shows up, and the mapping every cue the
//! board can produce has a clip.

use pengvin_solitaire::sound::{self, Event, RATE};

/// Every clip is non-empty, in range, and quiet enough to sit under the game's own audio.
#[test]
fn every_clip_is_a_short_bounded_waveform() {
    for &e in sound::EVENTS.iter() {
        let v = sound::clip(e);
        assert!(!v.is_empty(), "{e:?} must make sound");
        // Nothing here approaches a second of audio; the win arpeggio is the longest.
        assert!(v.len() <= RATE as usize, "{e:?} is unreasonably long: {}", v.len());
        assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 0.25), "{e:?} is out of range");
    }
}

/// The envelope has no click at either end: the first and last samples fade in/out to (near)
/// zero, so a clip boundary never pops.
#[test]
fn clips_start_and_end_quiet() {
    for &e in sound::EVENTS.iter() {
        let v = sound::clip(e);
        let first = v[0].abs();
        let last = v[v.len() - 1].abs();
        assert!(first <= 0.01, "{e:?} starts at {first}, should fade in");
        assert!(last <= 0.01, "{e:?} ends at {last}, should fade out");
    }
}

/// The event → sound mapping: each event has its own clip, and the clips are distinct from
/// one another (a draw click is not a place thunk, the buzz is not the sweep, ...).
#[test]
fn events_map_to_distinct_clips() {
    let clips: Vec<(Event, Vec<f32>)> = sound::EVENTS.iter().map(|&e| (e, sound::clip(e))).collect();
    assert_eq!(clips.len(), sound::EVENTS.len(), "every event maps to a clip");
    for (i, (a, va)) in clips.iter().enumerate() {
        for (b, vb) in clips.iter().skip(i + 1) {
            assert_ne!(va, vb, "{a:?} and {b:?} must not share a clip");
        }
    }
    // The win arpeggio is the longest cue; the draw click the shortest burst.
    let by_len = |e: Event| sound::clip(e).len();
    assert!(by_len(Event::Win) > by_len(Event::Recycle), "the arpeggio outlasts the sweep");
    assert!(by_len(Event::Draw) < by_len(Event::Place), "the click is shorter than the thunk");
}

/// Clips are deterministic: the same event always generates the same samples, so live
/// playback is stable across sessions (and tests can pin exact shapes if ever needed).
#[test]
fn clips_are_deterministic() {
    for &e in sound::EVENTS.iter() {
        assert_eq!(sound::clip(e), sound::clip(e), "{e:?} must be stable");
    }
}

/// The mapping the board actually produces: every cue `ui.rs` can emit has a clip, and the
/// five events cover the M5 set (draw, place, invalid, recycle, win).
#[test]
fn the_m5_event_set_is_complete() {
    let mut names: Vec<&str> = sound::EVENTS
        .iter()
        .map(|e| match e {
            Event::Draw => "draw",
            Event::Place => "place",
            Event::Invalid => "invalid",
            Event::Recycle => "recycle",
            Event::Win => "win",
        })
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["draw", "invalid", "place", "recycle", "win"]);
    assert!(sound::EVENTS.iter().all(|&e| !sound::clip(e).is_empty()));
}