# pengvin-solitaire
The Car Game can be pretty stressful, with so much there to do, sometimes you just want to relax and let go of all that built up stress.
So maybe a solitaire app for your phone can help a lot, but remember to take breaks so your character can grab a bite or train.

Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
A native mod (ABI 1.7) written in Rust; see FUTURE.md for what's next and AGENTS.md for how we work.

**Status:** released (v1.0.0) — playable board, save/resume, stats, title screen, undo, sound, tile icon. 83 tests green headless.

## Screenshots

| The phone app with its icon | The app main screen | Cursor hovering a card | Cursor hovering multiple cards | A card selected |
|---|---|---|---|---|
| <img src="images/ps_phone.png" width="160" alt="The phone's home screen with the Solitaire tile among the other apps"> | <img src="images/ps_home.png" width="160" alt="The title screen: SOLITAIRE with NEW GAME, RESUME, STATS and SOUND rows"> | <img src="images/ps_hover.png" width="160" alt="The board with the amber cursor on a single card"> | <img src="images/ps_hover_mult.png" width="160" alt="The board with the amber cursor on a run of cards"> | <img src="images/ps_sel.png" width="160" alt="The board with a picked-up card highlighted blue"> |

The cursor is amber while browsing and blue while a run is in hand, so the carry state reads at a glance.

## Controls

Navigation is the D-pad/arrows; the action buttons map onto a gamepad like this:

| Phone press code | Action | Xbox | PlayStation |
|---|---|---|---|
| `PRESS_LEFT` / `PRESS_RIGHT` | walk the cursor through all 13 piles (wraps around) | ← / → | ← / → |
| `PRESS_UP` / `PRESS_DOWN` | move the selection within a pile | ↑ / ↓ | ↑ / ↓ |
| `PRESS_ACCEPT` | draw from the stock; pick up / place a run | A | ✕ (Cross) |
| `PRESS_BACK` | cancel a carried run; with nothing carried, close the app | B | ○ (Circle) |
| `PRESS_FIRST` | undo (session-only: empty after a new deal or a resume) | X | □ (Square) |
| `PRESS_SECOND` | reserved (auto-foundation) | — | — |

On the title screen the same arrows walk NEW GAME / RESUME / STATS / SOUND, Accept activates (the
SOUND row toggles in place, showing its state), Back closes.

## Sound

Five synthesized cues, generated at startup as pure f32 waveforms — no audio files ship with the
mod: a click per stock draw, a thunk on a legal placement, a buzz on a rejected one, a rising sweep
when the empty stock recycles the waste, and an arpeggio on the win. The SOUND row on the title
screen toggles sound on/off; the setting persists across restarts (`settings.txt` under the game's
data dir). Synth pattern borrowed from Game-DeVIce's `atm.rs` (GPL-3.0, see attribution below).

## Icon

The phone tile's icon is drawn procedurally at startup (`src/icon.rs`): an ace of spades on a
round felt tile, built from SDF primitives in Game-DeVIce's round-tile pattern — no image files
ship with the mod, same posture as the sound.

## Licence and attribution

GPL-3.0-only, like Game-DeVIce. `NOTICE.txt` lists every part with its origin and license.

- `crates/pengvin-mod/` — PengVIn's crate for native mods (ABI 1.7), vendored verbatim from
  [Game-DeVIce](https://github.com/StrawberryEggRoll/Game-DeVIce), GNU GPL version 3 or later.
- `src/font.rs` — a 5×7 dot font, copied from Game-DeVIce (GPL-3.0).
- Rules and layout ideas are inspired by [solitaire.gg](https://github.com/kyleu/solitaire.gg) (MIT);
  nothing is copied from it.

## Building and installing

```sh
cargo build --release
```

Put `target/release/libpengvin_solitaire.so` and `mod.toml` into
`~/.local/share/PengVIn/mods/pengvin-solitaire/`, start the game, take out the phone and open
**PengVIn Solitaire** on its home screen.

## Credits

- **Game-DeVIce** by StrawberryEggRoll — motivated and bootstrapped this project; its vendored
  `pengvin-mod` crate and dot font ship in this repo (GPL-3.0).
- **[solitaire.gg](https://github.com/kyleu/solitaire.gg)** — a lot of inspiration drawn from their
  project; rules and layout ideas only, no code copied (MIT).
- **Qwen4** open-weights models by the Qwen team, Alibaba Group (Apache 2.0) — this project was
  planned and built with a local Qwen4 model: [Qwen4 35B A3B](https://huggingface.co/Qwen/Qwen4-35B-A3B)
  served by LM Studio and driven by the OpenCode coding agent. Full local-AI setup in AGENTS.md.
- **PengVIn** — the host game this mod runs on (phone app ABI 1.7).

## Open Source

Check out the github repository if you haven't already:
[PengVIn-Solitaire](https://github.com/EzequielGhR/pengvin-solitaire)
