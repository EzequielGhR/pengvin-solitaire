# pengvin-solitaire

Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
A native mod (ABI 1.7) written in Rust; see PLAN.md for the plan and AGENTS.md for how we work.

## Licence and attribution

GPL-3.0-only, like Game-DeVIce.

- `crates/pengvin-mod/` — PengVIn's crate for native mods (ABI 1.7), vendored verbatim from
  [Game-DeVIce](https://github.com/StrawberryEggRoll/game-device), GNU GPL version 3 or later.
- `src/font.rs` — a 5×7 dot font, copied from Game-DeVIce (GPL-3.0).
- Rules and layout ideas are inspired by solitaire.gg (MIT); nothing is copied from it.

## Building and installing

```sh
cargo build --release
```

Put `target/release/libpengvin_solitaire.so` and `mod.toml` into
`~/.local/share/PengVIn/mods/pengvin-solitaire/`, start the game, take out the phone and open
**PengVIn Solitaire** on its home screen.

## Credits

- [Game-DeVice](https://github.com/StrawberryEggRoll/Game-DeVIce) by StrawberryEggRoll, it motivated and helped bootstrap this project.
- [Solitaire.gg](https://github.com/kyleu/solitaire.gg) A lot of inspiration its drawn from their project
