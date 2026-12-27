# pengvin-solitaire — Formalized Plan

Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
Written in Rust as a native PengVIn mod (ABI 1.7), depending on the `pengvin-mod` crate
copied from Game-DeVIce. Inspired by solitaire.gg (MIT, Scala) — rules/layout ideas only, no code copied.

**Status:** M0 landed (2026-12-25); M1 landed (2026-12-26); M2 landed + live-accepted (2026-12-26); M3 landed + live-accepted (2026-12-26); M4 landed + live-accepted (2026-12-26); M5 landed + live-accepted (2026-12-27); M6 landed + live-accepted (2026-12-27). Rev 10 (2026-12-27): M6 landed + live-accepted — card glyph sizes bumped to uniform 1.5x (rank/edge/centre scale 2→3) in place of camera zoom; scrolling-viewport fallback rejected by the human; native-hash camera probe deferred to backlog. M7 (tile icon) implementation pending.

**Revision history:**
- Rev 1: initial formalization.
- Rev 2: first-pass review — `crate-type = ["cdylib", "rlib"]` (cdylib-only breaks `tests/*.rs`, verified), `App::chosen()` noted in the wiring contract, pointer-input and license nuances clarified.
- Rev 3: M0 complete and live-verified — skeleton, vendored crate, test-pattern tile. Phone app
  tiles from different mods coexist (no F6/phone conflict; §6.4 resolved); `["cdylib", "rlib"]`
  confirmed (`cargo test` links the rlib, 4 tests green); `App::chosen()` settled as a no-op.
- Rev 4: M1 complete — pure Klondike engine (`game.rs`) + seeded RNG (`rng.rs`) + 15 integration
  tests, all green headless (no game process). Save format settled as whitespace-separated tokens
  (13 pile lengths + 52 card indices); `moves` counter and waste-recycling order fixed. See §5 M1.
- Rev 5: M2 code complete — pure UI layer (`ui.rs`): cursor state machine, press mapping, 512×1024
  software renderer; ♠♥♦♣ glyphs in `font.rs`; `lib.rs` wired to the playable board via `Mutex<Ui>`.
  35 tests green headless (9 lib + 15 engine + 11 UI). Decisions in §5 M2.
- Rev 6: M3 landed — versioned save format v1 (67 tokens: version digit, moves counter, 13 pile
  lengths, 52 cards); `saves.rs` persistence layer (save + stats files under `host.data_dir()`,
  corrupt/missing → fallback, never a panic); title screen (NEW GAME / RESUME / STATS) as the entry
  point on every open; win edge records stats exactly once. 47 tests green headless (13 lib + 15
  engine + 3 saves + 16 UI); live acceptance passed. Decisions in §5 M3.
- Rev 7: M4–M7 planned for the "complete Klondike" version — M4 undo (session-only history, FIRST
  press), M5 sound (synthesized PCM, Game-DeVIce's `atm.rs` pattern), M6 camera zoom (Game-DeVIce
  style native hashes, probe-first, UI-zoom fallback), M7 tile icon + release polish. Scope
  decisions: camera zoom over UI zoom; synthesized sound over shipped audio files; settings as
  in-app title-screen rows. Backlog renumbered M8. See §5 M4–M7, §6 risk 9.
- Rev 8: M4 landed + live-accepted — session-only undo on FIRST press. Snapshot (13 pile contents +
  moves counter) pushed before every successful `draw` (recycle included) and `move_run`; the stack
  is empty after a new deal and after RESUME by construction, so the save format stays v1. README
  gains a controls table (press code ↔ Xbox/PlayStation button). M2's live acceptance also confirmed
  (2026-12-26). See §5 M4.
- Rev 9: M5 landed + live-accepted — synthesized sound cues (`sound.rs`: draw click, place thunk,
  invalid buzz, recycle sweep, win arpeggio; no audio files), settings file (`settings.rs`: sound
  on/off, versioned, missing/corrupt → defaults), wiring (`ui.rs` queues cues from press outcomes;
  `lib.rs` pre-generates the clips at init and plays them via `host.audio().play_pcm`; SOUND row on
  the title screen toggles and persists). 76 tests green headless. See §5 M5.
- Rev 10: M6 landed + live-accepted — card-face glyph sizes bumped to uniform 1.5x
  (`RANK_SCALE`/`EDGE_SCALE`/`CENTER_SCALE` = 3 in `ui.rs`) in place of the planned camera zoom;
  scrolling-viewport fallback rejected by the human; native-hash probe deferred to M8 backlog;
  glyph-scale settings row is an M8 candidate. 77 tests green headless. See §5 M6.

## 0. Reference files (full paths — check them directly, do not assume location)

| Path | What it is | Used for |
|---|---|---|
| `/home/zeke/Documentos/Repos/Game-DeVIce/crates/pengvin-mod/` | The PengVIn mod library (ABI 1.7), Rust, GPL-3.0 | Copied verbatim into `pengvin-solitaire/crates/pengvin-mod/`. Key file: `/home/zeke/Documentos/Repos/Game-DeVIce/crates/pengvin-mod/src/phone.rs` (App trait, PRESS_* codes, paint API) |
| `/home/zeke/Documentos/Repos/Game-DeVIce/src/font.rs` | 5×7 dot font, A–Z | Copied to `src/font.rs`; extended with ♠♥♦♣ bitmaps in M2 |
| `/home/zeke/Documentos/Repos/Game-DeVIce/SWAP-THE-PHONE.md` | "How I swapped the phone" guide | Part 1 is the exact minimal-mod template (Cargo.toml, mod.toml, lib.rs shape) used in M0 |
| `/home/zeke/Documentos/Repos/Game-DeVIce/src/hand.rs` | Game-DeVIce's `App` impl example | Pattern for `opened`/`press`/`closed` wiring |
| `/home/zeke/Documentos/Repos/Game-DeVIce/rust-toolchain.toml` | Toolchain pin (channel 1.100.1) | Copied as-is |
| `/home/zeke/Documentos/Repos/Game-DeVIce/Cargo.toml` | cdylib + path-dep + GPL-3.0-only layout | Shape of our `Cargo.toml` |
| `/home/zeke/Documentos/Repos/solitaire.gg/shared/src/main/scala/models/game/` | solitaire.gg rules core (Scala, MIT) | Rules reference only when translating Klondike logic (M1). Nothing copied — Scala → Rust rewrite |
| `/home/zeke/Documentos/Repos/solitaire.gg/shared/src/main/scala/models/pile/` | solitaire.gg pile options/sets (MIT) | Architecture reference if variants (spider/freecell) are ever added (M4 backlog) |
| `/home/zeke/Documentos/Repos/ats-gaze-tracker/PLAN.md` | Format exemplar for this document | Structure: decisions table, layout, contracts, milestones w/ acceptance, risks, testing |
| `/home/zeke/Documentos/Repos/ats-gaze-tracker/AGENTS.md` | Format exemplar for the working agreement | `pengvin-solitaire/AGENTS.md` adapts it (Go→Rust, `go test`→`cargo test`, camera→game process) |
| `/home/zeke/Documentos/Repos/pengvin-solitaire/` | The empty target repo | Where PLAN.md/AGENTS.md land as first implementation step |

---

## 1. Confirmed decisions

| Decision | Choice | Rationale |
|---|---|---|
| Language | Rust, toolchain pinned via `rust-toolchain.toml` (channel `1.100.1`, edition 2024 — same as Game-DeVIce) | The PengVIn mod ABI 1.7 is a C ABI and the provided `pengvin-mod` crate is Rust; SWAP-THE-PHONE.md says "you need a little Rust" for exactly this. Any other language would hand-roll bindings to the same C ABI. |
| License | **GPL-3.0-only** | We copy `crates/pengvin-mod` and `src/font.rs` from Game-DeVIce (GPL-3.0). solitaire.gg is MIT but is inspiration only — nothing copied from it. |
| Variant | Klondike only, **draw 1** | Smallest ruleset; variants are a backlog item (Section 6). |
| Input model | Cursor-based: arrows/D-pad move a selection, **accept** picks up / places, **back** cancels a carry or closes, **wheel** cycles the stock | The phone API delivers only abstract presses (`PRESS_UP/DOWN/LEFT/RIGHT/ACCEPT/BACK/FIRST/SECOND`, `wheel`) — **no pointer coordinates**. Drag & drop like solitaire.gg's mouse UI is impossible through the app API; a cursor UI is simpler and plays fine. |
| Rendering | Software raster into a 512×1024 RGBA buffer, painted via `host.phone().paint` only when state changes | Screen is fixed size; no GPU work needed. Same pattern as Game-DeVIce's `glass.rs` (`compose` returns `Option` — paint only on change). |
| Game logic | Pure module `src/game.rs`, zero pengvin imports, seeded RNG, fully unit-testable headless | Rules are the risky part; isolate them so tests run without the game process (mirrors Game-DeVIce's `tests/`). |
| Persistence | Plain text files in `host.data_dir()`: one save file (game state) + one stats file | No serde dependency needed for MVP; format is 52 card indices + a few counters. |
| Placement | Standalone mod folder `pengvin-solitaire`, own tile on the phone home screen | User's choice. **Do not bind F6** (Game-DeVIce uses it; only matters if we ever add a hotkey, M4). M0 verified that app tiles from different mods coexist — Game-DeVIce stayed enabled alongside ours. Open the app via its tile only in MVP. |
| Plan location | This file becomes `PLAN.md` at repo root as first implementation step | |

## 2. Repo layout

```
pengvin-solitaire/
├── PLAN.md                   # this document
├── AGENTS.md                 # working agreement (human owns git)
├── Cargo.toml                # crate-type ["cdylib", "rlib"] "pengvin-solitaire", dep: pengvin-mod (path)
├── rust-toolchain.toml       # channel 1.100.1, profile minimal (copy of Game-DeVIce's)
├── mod.toml                  # name, version, author, description, library, abi = "1.7", enabled
├── crates/
│   └── pengvin-mod/          # copied VERBATIM from Game-DeVIce (GPL-3.0), ABI 1.7
├── src/
│   ├── lib.rs                # NativeMod::init → host.phone().add(tile, app); App impl wiring
│   ├── game.rs               # PURE Klondike engine: deck, piles, moves, win check (no pengvin imports)
│   ├── rng.rs                # seeded xorshift/PCG — deterministic deals for tests and fixtures
│   ├── ui.rs                 # cursor state machine + 512×1024 RGBA software renderer
│   ├── font.rs               # 5×7 dot font (copied from Game-DeVIce) + suit glyph bitmaps
│   ├── saves.rs              # save/resume + stats files under host.data_dir()
│   ├── sound.rs              # M5: pure f32 waveform generators — synth cues, no audio files
│   ├── settings.rs           # M5: settings file (sound on/off) under host.data_dir(); glyph-scale row an M8 candidate
│   └── icon.rs               # M7: procedural tile icon (Game-DeVIce's round-tile SDF pattern)
└── tests/
    ├── game.rs               # integration tests over the pure engine (seeded deals, save round-trip)
    ├── saves.rs              # persistence integration tests (resume, stats, corruption fallback)
    ├── sound.rs              # M5: waveform shape + event → sound mapping
    └── ui.rs                 # UI tests (cursor, layout math, title/stats screens)
```

Not needed (deliberately excluded, unlike Game-DeVIce): emulator cores, `phoneswap.rs`,
hand poses, link cable, VISE, `camzoom.rs` (M6 resolved via card glyph sizes in `ui.rs`, §5 — the
native-hash camera probe is M8 backlog if glyph size ever proves insufficient). If any of the
others come back later, they are separate milestones.

**`crate-type` note (Rev 2):** Game-DeVIce ships `crate-type = ["cdylib"]` only, which leaves
`tests/*.rs` integration tests unable to import the crate ("unresolved or unlinked crate"; verified
empirically — and Game-DeVIce's own `tests/` dir holds ROM assets, not Rust tests). Ours is
`crate-type = ["cdylib", "rlib"]`: `cargo test` links the rlib, the shipped artifact is still the cdylib.

## 3. Data contracts (the seams)

```rust
// game.rs — pure, no pengvin imports, no IO
#[derive(Clone, Copy, PartialEq, Eq)] pub struct Card(pub u8);   // 0..51; suit = c / 13, rank = c % 13
pub struct Game {
    pub stock: Vec<Card>,          // draw pile (draw 1)
    pub waste: Vec<Card>,          // face-up, top = last
    pub tableau: [Vec<Card>; 7],  // pile i starts with i+1 cards, top face up
    pub foundations: [Vec<Card>; 4], // built A→K, one suit each
    pub moves: u32,               // counter for stats
    seed: u64,
}
impl Game {
    pub fn new(seed: u64) -> Self;                    // shuffle via rng.rs
    pub fn draw(&mut self) -> bool;                    // stock→waste; empty stock recycles waste (unlimited redeals)
    pub fn can_lift(&self, pile: usize, from: usize) -> bool;   // face-up run, descending alternating colors
    pub fn can_place(&self, card: Card, pile: Pile) -> bool;    // tableau: descending, opposite color; empty: King only; foundation: same suit A→K
    pub fn move_run(&mut self, from: Pile, from_idx: usize, to: Pile) -> bool; // validates + applies; destination-driven: Foundation takes the source's top card (from_idx ignored), Tableau takes the run p[from_idx..]
    pub fn is_won(&self) -> bool;                      // all 52 on foundations
    pub fn encode(&self) -> String; pub fn decode(&str) -> Option<Self>; // save format v1 (M3): 67 whitespace-separated tokens — version digit, moves counter, 13 pile lengths (stock, waste, 7 tableau, 4 foundations), then the 52 card indices; decode is strict, rejects unknown versions, and sets seed 0
}
pub enum Pile { Stock, Waste, Tableau(usize), Foundation(usize) }
```

### UI contract (ui.rs)

```rust
pub struct Cursor { pub pile: Pile, pub idx: usize }   // which pile, which position in it
pub struct Ui { /* game, cursor, carrying, won, mode, title_sel, choice, just_won, stats, sounds, sound_on, sound_changed — fields pub for the tests */ }
impl Ui {
    pub fn new(seed: u64) -> Self;                     // fresh deal, cursor on the stock
    pub fn press(&mut self, press: u32) -> bool;        // false on the closing Back
    pub fn wheel(&mut self, notches: i32);              // one notch = one stock draw
    pub fn render(&self, buf: &mut [u8; W * H * 4]);    // W=512, H=1024; pure
}
pub fn pile_order() -> [Pile; 13];                      // the LEFT/RIGHT walk order
pub fn slot_rect(slot: usize) -> Rect;                   // layout math, public for tests (§7)
```

- Layout (512×1024): top row = stock, waste, 4 foundations; below = 7 tableau columns
  (Windows-Klondike arrangement). Card ~64×96 px; cursor = highlight border + lift.
- Suit glyphs: all four (♠♥♦♣) are small 5×7 bitmaps added to `font.rs` (done in M2).

### Wiring contract (lib.rs)

- `NativeMod::init`: build `Game`, register one `Listing { key: "solitaire", name: "Solitaire", .. }`
  via `host.phone().add`; store app id in an `AtomicU32` (same shape as SWAP-THE-PHONE.md Part 1).
- `App::chosen()`: fires when the player chooses the tile — before `opened`, and also while the app is
  locked. Decided in M0: leave it as the default no-op; the tile opens and works without it.
- `App::press(press, again) -> bool`: map presses to game actions, mutate state, set `dirty` flag.
  **Must return at once** (phone.rs: callbacks are on the title's script thread) — no rendering, no IO here.
- `NativeMod::tick(frame, dt, player_ready)`: if `dirty` (or animation timer), render into the buffer and
  `host.phone().paint(id, rgba)`. This hook exists on `NativeMod` (Game-DeVIce uses it the same way).
- `App::closed(why)`: on any `CLOSED_*`, encode current game to the save file (small, sync write is fine);
  on next `opened()`, load save or deal new game.
- `App::wheel(notches)`: cycle stock draws (draw 1: one notch = one draw, or jump to top/bottom of waste).

### Press mapping (MVP)

| Press | Action |
|---|---|
| LEFT/RIGHT | move cursor between piles — one wrap-around sequence over all 13 piles: stock → waste → foundations 0..3 → tableau 0..6 → wrap |
| UP/DOWN | within a pile: move selection to a card / to empty-pile slot |
| ACCEPT | pick up a run (cursor validates `can_lift`), then place on cursor's pile (`move_run`); on stock: draw; on waste/foundation top: pick up |
| BACK | cancel a carried run; if nothing carried, close (default close behavior) |
| FIRST | undo (M4): pop the last draw/move; session-only history, empty after a new deal/resume |
| SECOND | unused (reserved: auto-foundation) |

## 4. Execution model

- All `App` callbacks arrive on the title's script thread and must return at once → press handlers only
  mutate `Game` + set a `dirty` atomic; **rendering happens in `NativeMod::tick`**, frame-driven,
  only when dirty. No channels, no threads; one state object behind a `Mutex<Ui>` — the one piece of
  interior mutability the `&self` callbacks require (same shape as Game-DeVIce's `hand.rs`; never
  contended, since every callback and `tick` run on the title's script thread).
- Paint cost: 512×1024×4 = 2 MiB buffer, software fill only on state change — negligible.
- Save on close: ~200 bytes sync write on the script thread; Game-DeVIce does comparable IO on this
  thread (rom scan, saves). Acceptable; revisit only if it ever stalls (Section 6).
- Lifecycle: app tile exists from mod load; game state lives for the session; save file is the bridge
  across sessions and across putting the phone away (`CLOSED_AWAY`).

## 5. Milestones (with acceptance criteria)

### M0 — Skeleton & tile ✅ (done 2026-12-25)
Cargo project per Section 2; copy `crates/pengvin-mod` verbatim from Game-DeVIce; `mod.toml`
(abi 1.7); `lib.rs` with `declare_mod!`; app tile that paints a test pattern (e.g. color bars +
"HELLO" in the dot font) and closes on Back.
**Accept:** `cargo build --release` produces `libpengvin_solitaire.so`; installed in
`~/.local/share/PengVIn/mods/pengvin-solitaire/`, the tile appears on the phone home screen,
opens, paints, and Back closes it. `cargo test` green (empty suite OK). Game-DeVIce did not need
disabling: M0 verified that phone app tiles from different mods coexist (§6.4).

### M1 — Pure Klondike engine ✅ (done 2026-12-26)
`game.rs` + `rng.rs` + `tests/game.rs`: seeded deals, draw-1 stock with waste recycling, run
validation (descending, alternating colors), tableau/foundation placement rules (King-only empty
piles, A→K same suit), auto-flip of exposed cards, win detection, encode/decode.
**Accept:** `cargo test` covers: deal invariants (52 cards, 7 piles 1..7, 4 foundations empty);
every legal move type; illegal moves rejected; a forced-win sequence reaches `is_won()`; encode→decode
round-trips a mid-game state; seeded RNG reproduces deals exactly. Zero pengvin imports in `game.rs`
(enforced by review; module compiles standalone).

**Landed:** `0a2a4a3` (RNG) + `e0525d9` (engine + tests) on `m1-engine/klondike`. 24 tests green
(5 RNG + 4 M0 pattern + 15 engine integration), headless — no game process needed. Decisions made
during M1, recorded here so §3/§5 stay true:
- Standard Klondike has **no face-down tableau cards** (verified against solitaire.gg's
  `Klondike.scala`), so "auto-flip of exposed cards" above is vacuous; documented in `game.rs`.
- Save format: **65 tokens** (13 pile lengths + 52 card indices), not 64 — `decode` validates token
  count, lengths summing to 52, card range 0..51, and duplicates; seed is set to 0 on decode (a
  resumed game doesn't need RNG state). Version digit still deferred to M3.
- `move_run` is destination-driven (see §3): foundation destinations take exactly one card — the
  top of the source, since Klondike only exposes the top card.
- `moves` increments on a successful draw and a successful `move_run`; recycling alone doesn't.
  Waste recycling preserves draw order: `stock.extend(waste.drain(..).rev())`.
- Purity is enforced by a test (`game_rs_has_zero_pengvin_imports`), not just review.

### M2 — Playable on the phone ✅ (landed + live-accepted 2026-12-26)
`ui.rs` board rendering (stock, waste, foundations, 7 columns, cursor highlight), press mapping per
Section 3, tick-driven paint, win screen ("YOU WIN" + moves), new-game flow.
**Accept:** a full Klondike game is winnable using only phone input (arrows + accept + back);
cursor can reach every pile and card; back cancels a carry before closing; render never runs when
nothing changed (dirty flag); no visible lag per press.

**Landed:** four units on `m2-playability/*` — ♠♥♦♣ glyphs in `font.rs` (`86e12d6`), pure
`ui.rs` + `tests/ui.rs` (`5f1d394`), `lib.rs` wiring (`e95cb9c`), this PLAN update (`312b351`).
35 tests green headless (9 lib + 15 engine + 11 UI). Decisions made during M2, recorded here so
§3/§5 stay true:
- Cursor model: LEFT/RIGHT walks one wrap-around sequence of all **13** piles; UP/DOWN moves within
  a pile; arriving on a pile selects its top card. Row transitions via UP/DOWN (top row ↔ tableau)
  are **deferred** to a future iteration — TODO comment in `ui.rs`.
- Win screen: "YOU WIN" + move count; input frozen (only Back gets through, and it closes).
  Reopening the tile deals a fresh game — resume is M3.
- Press mapping per the §3 table; wheel = one notch per stock draw (clamped; cards conserved).
- `ui.rs` purity: the only pengvin_mod use is the `PRESS_*` constants (plain u32s), so tests run
  headless like `game.rs`.
- Layout: cards 64×96, 8px gutter; top row centred (starts x=44), tableau row starts x=8; tableau
  overlap 3/4 card height, clamped so long piles stay on screen. `slot_rect` is public for §7 tests.
- Live acceptance passed (2026-12-26): a full Klondike game is winnable using only phone input,
  with no visible lag per press.

### M3 — Persistence & stats ✅ (landed + live-accepted 2026-12-26)
`saves.rs`: save on every `CLOSED_*`, resume on open, "new game" action (BACK twice? — decide in
M2 testing; simplest: a small title screen with New / Resume / Stats rows navigated by the same cursor
model), stats file (games played, wins, best moves).
**Accept:** putting the phone away mid-game and reopening resumes the exact state; stats persist
across game restarts; save format versioned (one leading digit) so future changes can migrate.

**Landed:** three units on `m3-persistence/base` — versioned save format (`f7b1fad`), persistence
layer (`32b6917`), title screen + wiring (`f7bce4e`). 47 tests green headless (13 lib + 15 engine +
3 saves + 16 UI); live acceptance passed (resume after put-away/reopen, stats persist across
restarts). Decisions made during M3, recorded here so §3/§5 stay true:
- Save format v1 = `1 <moves> <13 pile lengths> <52 cards>` (67 tokens). `decode` rejects any other
  leading version → caller falls back to a fresh game + log (§6 risk 5 realised as designed). The
  moves counter is part of the save, so resume is exact and best-moves stats stay truthful.
- Title screen on every open: NEW GAME / RESUME / STATS rows; UP/DOWN wrap the rows, ACCEPT
  activates, BACK closes the app. RESUME is pre-selected when a save file exists, NEW GAME otherwise.
- `saves.rs` is pure file IO over a caller-supplied directory (headless-testable with temp dirs):
  `save.txt` / `stats.txt` under `host.data_dir()`; missing or corrupt files → `None` → fresh game
  or zeroed stats + log, never a panic. No data dir from the host → saves disabled, stats
  session-only (logged).
- Save is written on every `CLOSED_*` only when a board was in play — a title-only session leaves
  no phantom save. Stats are written on every change: `played` on every fresh deal (including a
  RESUME that found no save), `wins` + `best_moves` (minimum among wins) on the win edge.
- Win edge (`Ui::just_won`): raised once per win transition and consumed by `lib.rs` to record the
  win, so a win is never double-counted; resuming an already-won game shows the win screen without
  re-recording.

### M4 — Undo ✅ (landed + live-accepted 2026-12-26)
Session-only undo history in `game.rs`: a snapshot (13 pile lengths + 52 cards + moves counter)
pushed before every successful `draw` and `move_run`; `undo()` pops and restores it exactly. Not
persisted — the save format stays v1; the stack is empty after a new deal and after RESUME. Input:
FIRST press (§3). No undo while carrying; the win screen stays frozen as in M2 (undo after winning
is not a thing).
**Accept:** `cargo test` green — undo restores exact piles and moves counter for stock draw, waste
recycling, tableau and foundation moves; empty stack is a no-op; undoing a move un-counts it. Live:
undo works on the phone.

**Landed:** two units on `m4-undo/base` — the engine undo stack (`28b3773`) and the FIRST-press
wiring (`ad50a6b`), docs on `m4-undo/docs`. 59 tests green headless (13 lib + 22 engine + 3 saves
+ 21 UI); live acceptance passed (undo on the phone). Decisions made during M4, recorded here so
§3/§5 stay true:
- Snapshot = the 13 pile contents + the moves counter, pushed only on a *successful* `draw` (waste
  recycling included) and `move_run`; rejected moves push nothing, so the stack never holds state
  an illegal action didn't change.
- Session-only by construction: `Game::new` and `decode` both start with an empty stack, so undo
  never crosses a save/resume and the save format stays v1 (67 tokens).
- FIRST is a consumed no-op while carrying (Back cancels the carry first) and on the frozen win
  screen; after an undo the cursor idx is clamped back into range when the pile under it shrank.
- README gains a controls table: press code ↔ controller button (Accept A/✕, Back B/○, undo X/□;
  navigation is D-pad/arrows only).

### M5 — Sound ✅ (landed + live-accepted 2026-12-27)
Synthesized audio, Game-DeVIce's `atm.rs` pattern: a pure `sound.rs` generates f32 waveforms
(draw click, place thunk, invalid buzz, recycle sweep, win arpeggio), pre-generated once at init and
played via `host.audio().play_pcm` on a clip slot; skipped when sound is off. `ui.rs` emits sound
events from press outcomes; `lib.rs` drains them and plays (script thread, as today). New
`settings.rs`: a tiny settings file under `host.data_dir()` (`sound: bool`; future rows are M8
candidates, e.g. glyph scale),
missing/corrupt → defaults, never a panic (same posture as `saves.rs`). SOUND row on the title
screen; ACCEPT cycles it in place.
**Accept:** headless tests for waveform shape (length, range, envelope) and event → sound mapping;
live: draws/moves/invalid/win are audible, muting works, the setting persists across restarts.

**Landed:** three units on `m5-sound/base` — synthesized cues (`ed619be`), settings file (`7d58091`),
app wiring (`9d98636`), docs on `m5-sound/docs`. 76 tests green headless (19 lib + 22 engine +
3 saves + 2 settings + 5 sound + 25 UI); live acceptance passed (draws/places/invalid/recycle/win
audible, muting works, the setting persists across restarts). Decisions made during M5, recorded
here so §3/§5 stay true:
- Five cues, one per event: draw click (1175 Hz square, 28 ms), place thunk (196 Hz sine, 80 ms),
  invalid buzz (two 185 Hz bursts with a rest — Game-DeVIce's "No"), recycle sweep (330→1760 Hz
  geometric glide, 500 ms), win arpeggio (C5-E5-G5-C6 over a C4-G4-G4-C5 sine bass, ~1 s). No
  title-navigation click (M8 backlog).
- Recycle vs. draw: `ui.rs` detects stock-empty + waste-non-empty *before* drawing and queues
  `Recycle` for that notch instead of `Draw` (the engine still does the actual recycle inside
  `Game::draw`); the wheel queues one cue per notch.
- Clip slots: short cues share slot 0 (one press produces at most one of them); the win arpeggio
  gets slot 1 so the winning placement's thunk doesn't cut it off (Game-DeVIce's `atm.rs` grouping).
- Events queue on `Ui` (`sounds: Vec<sound::Event>`); `lib.rs` drains the queue after every
  press/wheel — even while muted, so it never grows. `sound_on` gates playback only; the state
  still tracks press outcomes.
- Settings format v1 = `1 <0|1>` (version digit, sound flag); strict decode, missing/corrupt →
  defaults (sound **on**), never a panic — same posture as `saves.rs`. No data dir from the host →
  session-only toggle (logged), like the stats fallback.
- `TITLE_ROWS` const became `title_rows(sound_on) -> [&str; 4]`: the fourth row shows SOUND ON/OFF
  and toggles in place on ACCEPT (edge `sound_changed`, consumed by `lib.rs` like `just_won`).
- Clips are pre-generated once at init, indexed by `Event as usize` (order pinned by a test);
  playback is `host.audio().play_pcm(slot, 44_100, 1, &samples, 1.0)` — mono f32, gains baked in
  well under full scale, every clip starts/ends at (near) zero so nothing clicks.

### M6 — Card glyph size ✅ (landed + live-accepted 2026-12-27)
Resolved by the human's call, not by the planned camera-zoom experiment: bigger glyphs on the card
face solved readability at the phone's native size, with no camera work and no scrolling.
**Landed:** `a7d71d9` on `m6-zoom/base` (feat) + docs commit on `m6-zoom/docs`. 77 tests green
headless; live-accepted 2026-12-27. Decisions made during M6, recorded here so §3/§5 stay true:
- Uniform 1.5x: `RANK_SCALE`/`EDGE_SCALE`/`CENTER_SCALE` = 3 (was 2) in `ui.rs`, pub consts;
  `draw_card`'s offsets derive from them (the old scale-2 literals `- 14`/`- 5`/`- 7` are gone), so
  a future settings row retunes one const. `text_width` is pub; `tests/ui.rs` pins the scales and the
  fit invariants (glyph stacks fit the 64×96 face and never overlap).
- Scrolling viewport rejected by the human ("super ugly to play solitaire"): all 13 piles stay on
  screen; card *width* can't grow anyway (7×64 + 6×8 gutters = 496 of the 512 px), so glyph scale is
  the only lever that improves readability without touching layout.
- Covered tableau cards stay readable: the overlap step is 64–72 px in real play (a pile holds ≤13
  ranks) and the rank sits in the top ~25 px of each card — visible at any of these scales.
- The edge suit was *not* sacrificed: at scale 3 all three glyph stacks fit with ~9–16 px gaps. The
  human's sketch variant (rank 3 / no edge suit / centre 4) remains an M8 backlog candidate pending
  their live preference.
- Camera zoom via native hashes (Game-DeVIce `zoom.rs` pattern) deferred to M8 backlog: probe-first,
  logs what resolves on the installed build (§6 risk 9). Not needed while glyph size reads well.

### M7 — Icon & release polish (planned)
Procedural tile icon (`src/icon.rs`, Game-DeVIce's round-tile SDF pattern — ace/suit motif,
128×128, `ICON_MOST` is 512), wired via `Listing.icon`. README/NOTICE attribution check,
`mod.toml` version bump, full live acceptance tour of M4–M7.
**Accept:** the tile shows the icon on the phone home screen; icon tests pin size, alpha mask and
motif pixels; `cargo test` green.

### M8 — Backlog (not committed; pick later)
Draw-3 setting · card deal/move animations · hint/solver (solitaire.gg has a backtracking+propagation
solver to study) · more variants (freecell/spider — solitaire.gg's pile-options architecture is the
reference) · VISE pause-menu row · hotkey to open (must not collide with F6) · native-hash camera-zoom
probe (Game-DeVIce `zoom.rs` pattern, §6 risk 9) in case card glyph size ever proves insufficient ·
glyph-scale settings row (uniform 1.5x ↔ the human's sketch: rank 3 / no edge suit / centre 4).

## 6. Risks & open items

1. **License propagation** — copying `pengvin-mod` + `font.rs` (GPL-3.0) makes this mod GPL-3.0-only.
   Settled in Section 1; keep `NOTICE`-style attribution in README like Game-DeVIce does. (The vendored
   `pengvin-mod` crate is GPL-3.0-**or-later**; releasing ours as GPL-3.0-only is compatible — we simply
   don't exercise the "or later" grant.)
2. **Game version dependence** — SWAP-THE-PHONE.md's *model swap* is version-pinned (1.0.2.1), but the
   phone **app API** (ABI 1.7, runtime `add`) should be version-independent. Verify on M0 against the
   installed PengVIn/game version; if the phone refuses mod apps, that's the first thing to debug.
3. **No pointer coordinates** — cursor UI is a constraint, not a choice: the phone app API delivers only
   abstract presses, so drag & drop is impossible through the app API. `host.input()` (pengvin-mod
   `input.rs`) does expose `pointer_pos`/`pointer_view`, but in *window* space — mapping those onto the
   phone's 512×1024 screen would be speculative; out of MVP scope either way.
4. **F6 / phone conflicts** — resolved by M0: phone app tiles from different mods coexist; Game-DeVIce
   stayed enabled alongside ours, no disabling needed. The F6 warning only applies to hotkeys — an M8
   hotkey, if ever added, must not collide with F6.
5. ~~**Save format drift**~~ — resolved in M3: format v1 carries a leading version digit; decode
   returns `None` on mismatch → fresh game, logged.
6. ~~**Suit glyphs**~~ — resolved in M2: ♠♥♦♣ 5×7 bitmaps added to `font.rs` (+ two unit tests).
7. **Script-thread IO** — save-on-close writes on the title's thread; fine at ~200 B. If the game ever
   hiccups on close, move to a write-behind thread (Game-DeVIce's `cable`/`keeper` patterns show how).
8. **Win detection vs. "stuck"** — no auto-lose in MVP; player deals on. Solver/hint is M8.
9. ~~**Native hashes (M6 camera zoom)**~~ — deferred, not resolved away: M6 landed without any camera
   work (card glyph sizes, §5), so the native-hash probe was never needed. Game-DeVIce's `zoom.rs`
   calls natives by hash (`SET_CAM_FOV` and friends) pinned to its game build, and its geometry
   constants describe its own Game Boy phone model; the stock PengVIn phone's geometry is unknown and
   hashes may differ per build. Kept as M8 backlog (probe-first, graceful exit) in case glyph size
   ever proves insufficient on a future build.

## 7. Testing strategy

- `game.rs` is pure: every rule is a unit test with seeded RNG fixtures; no test needs the game process,
  the `.so`, or PengVIn installed. `cargo test --release` is the gate for M1–M7.
- `tests/game.rs`: integration tests over the public engine API (deal → scripted moves → win).
- `ui.rs`: test layout math (pile rects fit 512×1024, no overlap) and the M6 glyph-scale fit
  (scales pinned; glyph stacks fit the card face and never overlap), not golden pixels; a render smoke
  test that `render` fills the buffer and changes it when state changes.
- `saves.rs`: round-trip encode/decode, version mismatch → `None`.
- `sound.rs` (M5): pure waveform generators — length, range, envelope; event → sound mapping.
- Manual acceptance per milestone happens in the live game (M0 tile appears; M2 winnable; M3 resume;
  M4 undo; M5 audible + mute persists; M6 glyph readability on the phone; M7 icon shows).

## 8. First implementation steps

1. Switch agents. `git init pengvin-solitaire` (human owns git per AGENTS.md — agent does not commit).
2. Copy this file to `pengvin-solitaire/PLAN.md` and `AGENTS.md` to the repo root.
3. M0 per acceptance criteria above.
