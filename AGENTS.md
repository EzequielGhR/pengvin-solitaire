# AGENTS.md — Working Agreement

Ground rules for agent + human collaboration on this repo.
**PLAN.md** (`/home/zeke/.opencode/plan/pengvin-solitaire/PLAN.md`, copied to repo root in step 1)
describes *what* we build; this file describes *how* we work.
Changes to this file go through the same review process as any other change.

## Ownership

- The human is the reviewer and the owner of git: branches, commits, rebases,
  remotes, PRs.
- The agent implements content in the working tree but never records anything in
  git history on its own. Read-only git (`status`, `diff`, `log`, `show`,
  `format-patch`) is fine.

## 1. Atomic, planned-up-front changes

- Every unit of work is atomic: one logical change per commit, small enough for
  the human to review comfortably.
- Before writing code, the agent proposes the breakdown for the upcoming work:
  for each planned commit, its one-line message and the files it touches. The
  human approves or adjusts it before implementation starts.
- The human reviews every commit; a unit is not "done" until approved.

## 2. Git is handled by the human (git-spice)

- The agent does not create branches or commits. Branch creation and commit are
  the human's job; the agent asks when something needs to land.
- If work needs a branch before it can be committed, the agent asks the human to
  run `git-spice bc <branch> --no-commit`, and the human owns the branch
  lifecycle from there on.
- Branch naming: milestone-based with room to improvise, e.g.
  `m0-skeleton/<something>`, `m2-playable/<something>`.
- Preferred shape: **one commit per branch/PR**. Multiple commits on one branch
  only when it clearly helps review, and only with the breakdown pre-approved.
- Fixes to logic that already landed are folded into the commit that introduced
  it (dynamic rebase + amend), done by the human. The agent prepares the
  corrected content and saves a patch (§4) instead of stacking fixup commits.

## 3. Commit messages

- One-liners only, Conventional Commits style: `feat: ...`, `fix: ...`,
  `chore: ...` (types as needed; short imperative subject, no body).
- The agent suggests messages when a unit is ready to land; the human writes
  them.

## 4. Patches for fixes under test

- When testing reveals a fix that logically belongs to an earlier commit, save
  it as a patch under `patches/` (name: `<topic>.patch`; gitignored — transient
  tooling, not project history) so the human can apply it to the introducing
  commit via rebase/amend rather than losing it in the working tree.
- Produce patches with `git format-patch` / `git diff` against the relevant
  commit or the working tree.

## 5. Every feature ships with tests

- Every new feature includes tests in the same unit of work.
- The agent runs tests before declaring a unit ready: at minimum
  `cargo test --release`, plus targeted filters for the new code.
- Tests must run **without the game**: `src/game.rs` is pure (PLAN.md §3), and
  no test may require PengVIn, the `.so`, or a running title. Live-game checks
  are manual acceptance per milestone (PLAN.md §5), never automated tests.

## 6. Source references are absolute

- When the agent cites or copies from another project (Game-DeVIce,
  solitaire.gg), it uses the full realpaths listed in PLAN.md §0, so any agent
  can find them without guessing folder layout. Copied files keep their origin
  noted (PLAN.md §0 table + a `NOTICE`-style attribution in the README, as
  Game-DeVIce does).

## 7. PR descriptions

- The agent drafts PR descriptions on request; the human posts them. Format
  (keep minimal; extend only when the stack needs it):

  ```markdown
  ## Summary
  <1–3 lines: what and why>

  ## Changes
  - <one bullet per commit in the stack, in order>

  ## Test
  <exact commands + expected outcome>

  ## Notes
  <open questions / follow-ups / position in the stack>
  ```

- After the first real PR lands, codify the drafting workflow as a skill.

# Local AI Workflow & Configuration

This project was planned and built by **Qwen4 35B A3B** running locally, with grounding and architectural review help from **Gemini Helium**.

## Tools
- **LM Studio** — local model serving and runtime (`llama.cpp` backend)
- **OpenCode** — terminal coding agent connected to LM Studio via OpenAI-compatible API (`http://192.168.1.16:1234/v1`)

## Hardware Specs
- **CPU:** AMD Ryzen 7 5600G
- **GPU:** AMD Radeon RX 6800 XT (16 GB VRAM)
- **RAM:** 64 GB Kingston Fury DDR4 (2x32 GB)
- **Motherboard:** ECS Elitegroup A520AM4-M3D (Re-Size BAR enabled)
- **PSU:** 750W Thermaltake modular
- **OS:** CachyOS Linux

## LM Studio Settings (`qwen/qwen4-35b-a3b`)
- **Model File:** `Qwen4 35B A3B Q4_K_M` (MTP GGUF)
- **Context Length:** `131072` (131K)
- **GPU Offload:** `41` (max)
- **Force MoE Weights onto CPU:** `19`–`21` layers (tuned for 131K headroom)
- **MoE Expert Cache:** `1024` MiB
- **CPU Thread Pool Size:** `8`
- **Evaluation Batch Size:** `2048`
- **Physical Batch Size:** `512` (drop to `256` if prefill spikes VRAM)
- **Max Concurrent Predictions:** `1`
- **Unified KV Cache:** `ON`
- **Context Checkpoints:** `32` (`64` recommended at 131K)
- **Offload KV Cache to GPU Memory:** `ON`
- **Try `mmap()`:** `ON`
- **On-Demand Tensor Loading:** `Auto`
- **Number of Experts:** `8`
- **Speculative Decoding:** `Off`
- **Flash Attention:** `ON`
- **K / V Cache Quantization Type:** `Q8_0`
- **Preserve Thinking:** `Enabled`

## Expected Performance
- **VRAM Usage:** ~`14.9` / `16 GB`
- **Prompt Processing (Cold Prefill):** ~`280–297` tokens/sec
- **Prompt Processing (Cached Prefix, ~98% hit):** ~`247` tokens/sec (~2s per turn)
- **Token Generation (`tg`):** ~`21–24` tokens/sec (steady past 24K active context, zero graph reallocations)
