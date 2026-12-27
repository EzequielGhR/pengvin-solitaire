# pengvin-solitaire — future work

The main milestones are complete and landed: skeleton + phone tile, pure Klondike engine,
playable board, save/resume + stats, undo, synthesized sound, card glyph sizing, tile icon.
This file replaces the old PLAN.md and tracks only what comes next. Working agreement:
AGENTS.md; attribution and licenses: README.md + NOTICE.txt.

## Backlog (no commitment; pick later)

- Draw-3 setting
- Card deal/move animations
- Hint/solver (a backtracking + propagation solver is worth studying for this)
- More variants (freecell/spider)
- VISE pause-menu row
- Hotkey to open the app (must not collide with F6)
- Native-hash camera-zoom probe — only if card glyph size ever proves insufficient on a
  future build (glyph scale reads well at the phone's native size today)
- Glyph-scale settings row (current uniform 1.5x vs. a variant trading the edge suit away
  for a bigger centre pip)
- Title-navigation click cue
- UP/DOWN row transitions between the top row and the tableau (TODO in `src/ui.rs`)

## Open notes / risks

- Save-on-close writes on the title's script thread (~200 B, fine at this size; move to a
  write-behind thread only if the game ever hiccups on close).
- No auto-lose / "stuck" detection; a solver/hint (backlog above) would cover it.
- Save and settings formats are versioned (leading digit); a format change must bump the
  digit and keep the strict-decode → fallback-to-defaults posture.
