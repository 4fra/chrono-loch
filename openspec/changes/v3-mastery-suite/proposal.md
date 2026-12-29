# Proposal: V3 Mastery Suite

## Why
After V1 (dungeon loop, Xournal++, NotebookLM, local Ollama Blind OCR + SymPy) and V2 (Push Deeper Run Bag, Relics, Daily Bounties, Mastery, 1-Min Spark), Gold loses utility once all 6 Relics are bought, telemetry is recorded without an analytics view, multi-line derivations lack mid-solve verification, and there is no exam simulator or native desktop release launcher.

## What Changes
1. **Consumables Shop (Gold Sink):** `TIME FREEZE`, `SHIELD PATCH`, `REROLL SCROLL`, and `DOUBLE DOWN` usable during active rooms.
2. **Pre-Run Heat Pacts:** Toggleable risk/reward mutators (`NO HINTS`, `HALF TIMER`, `1 HP GLASS`, `NO RETREAT`) multiplying run rewards.
3. **STATS Tab & Drill Sniper:** Utilitarian ASCII accuracy/grade/mistake analytics plus `[SNIPE WEAKEST (3-ROOM DRILL)]`.
4. **Live AI Step-Check (10G):** Local Ollama (`qwen3.5:9b`) checks handwritten derivation steps mid-solve without receiving or revealing the answer.
5. **Exam Boss & Obsidian Export:** 6-room / 45-minute shared-clock exam simulator unlocked by lecture mastery, plus optional Markdown + PNG export to an Obsidian vault directory.
6. **Daily Streak, Streak Freeze & Desktop Release Installer:** UTC daily streak counter with purchasable Streak Freezes and `scripts/install_desktop.sh` (`~/.local/bin/chrono-loch` + `.desktop` + SVG icon).

## Constraints
- 100% English code, UI, docs, and commits.
- 100% OG utilitarian dark UI (`0px` radius, `1px` borders, monospace).
- Every Rust source file ≤ 300 lines (hard hook limit).
- Zero personal data, paths, or notebook UUIDs committed to the repository.
