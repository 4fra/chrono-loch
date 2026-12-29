# Proposal: ChronoLoch V2 Gameplay Juice & NotebookLM Sync

## Why

V1 established the utilitarian Rust + Xournal++ + Blind OCR loop, but rooms feel flat without escalating stakes, meaningful Gold sinks, visible short-term goals, or a closed feedback loop back into NotebookLM.

## What Changes

- Add utilitarian progress bars (top-bar live XP bar, ASCII Run Map, animated Balatro-style score tally, and `RUN DEBRIEF` summary screen).
- Add Push Deeper / Cash Out escalating run bag (`1.00x -> 1.25x -> 1.60x -> 2.00x`) with safe base payout on shield break.
- Add 6 passive Relics (max 3 equipped slots) purchasable with Gold in a new `RELICS` tab.
- Add 3 Daily Bounties per UTC day with progress bars and claimable rewards.
- Add Lecture Mastery tracking (`0..100%` + `[RUST]` after 7 days idle) displayed next to each source in `PORTAL`.
- Add Boss Alert styling (pulsing red timer under 30s) and `[1-MIN SPARK]` micro-run to break startup friction.
- Add NotebookLM Progress Sync (`ChronoLoch Progress Log` source replaced via `nlm`, excluded from lecture ranking slots, injected as adaptive prompt guidance).

## Impact

- Backward-compatible SQLite additions (existing V1 databases remain intact).
- All UI and documentation remain 100% English and flat dark utilitarian.
