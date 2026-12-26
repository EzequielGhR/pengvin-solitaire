# pengvin-solitaire

Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
A native mod (ABI 1.7) written in Rust; see PLAN.md for the plan and AGENTS.md for how we work.

**Status:** M0–M3 landed — playable board, save/resume, stats, title screen. 47 tests green headless.

## Licence and attribution

GPL-3.0-only, like Game-DeVIce.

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