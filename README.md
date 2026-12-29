# ChronoLoch

Utilitarian native Linux desktop roguelike runner for daily mathematics and physics problem solving in Xournal++.

- **Stack:** Pure Rust (`eframe`/`egui`, `rusqlite`, `tiny_http`, `rodio`, `reqwest`) + Python helpers via `uv` (`sympy`, `matplotlib`).
- **UI:** Flat dark utilitarian interface (`0px` corner radius, `1px` borders, monospace tabular timers, live XP bar, ASCII Run Map, animated score tally, compact always-on-top `[HUD]` mode).
- **Sources:** Local `nlm` CLI (`notebooklm-mcp-cli`) with chronological lecture ranking, per-lecture Mastery bars (`0..100%` + `[RUST]`), and automated `ChronoLoch Progress Log` sync-back for adaptive generation.
- **Gameplay Loop:** 4-room runs (`WARMUP -> CROSSROADS -> NEMESIS/MINIBOSS -> BOSS`), `[1-MIN SPARK]` warmup, Push Deeper / Cash Out escalating Run Bag (`1.00x -> 2.00x`), pre-run Heat Pacts (`NO HINTS`, `HALF TIMER`, `1 HP GLASS`, `NO RETREAT`), 6 passive Relics + 4 single-use Consumables (`TIME FREEZE`, `SHIELD PATCH`, `REROLL SCROLL`, `DOUBLE DOWN`), 3 Daily Bounties, UTC Daily Streak (+ Streak Freezes), `STATS` tab with `[SNIPE WEAKEST (3-ROOM DRILL)]`, 6-room / 45-min `EXAM BOSS`, timed chests, Curses, and `RUN DEBRIEF`.
- **Grading:** Tier 1 SymPy symbolic/SI-unit verifier; Tier 2 local Ollama Vision (`qwen3.5:9b`, Blind OCR + SymPy hybrid), paid mid-solve `STEP CHECK -10G` (zero answer leakage), or optional Gemini Vision API.
- **Exports & Sync:** Optional Obsidian vault export (`ChronoLoch/run-log.md`, failed/boss review notes, and handwriting PNGs) configurable in `CFG`.
- **Xournal++ Bridge:** Dual-layer dark graph `.xopp` sheets (`Quest Card` PNG on layer 1, empty `Solution` on layer 2) + companion Lua plugin.
- **Specs:** Managed with OpenSpec (`openspec/`).

## Screenshots

![ChronoLoch Portal](docs/screenshots/portal.png)

![ChronoLoch Active Run](docs/screenshots/run.png)

## Prerequisites

- `rustc` / `cargo` (tested on `1.101.0`)
- `uv` (runs `sympy` and `matplotlib` helpers with automatic caching)
- `xournalpp` (`1.3.8+`)
- `nlm` (`notebooklm-mcp-cli`, authenticated)
- `ollama` (optional, recommended for local handwriting verification)

## Quick Start

```bash
# Optional: pull the default local vision model (~6.5 GB, fits 12 GB VRAM)
ollama pull qwen3.5:9b

# Install the Xournal++ companion plugin and restart Xournal++
./xournalpp-plugin/ChronoLoch/install.sh

# Build and install release binary + SVG icon + .desktop launcher
./scripts/install_desktop.sh

# Or build and run directly
cargo run --release
```

Open the `CFG` tab and configure your NotebookLM notebook IDs and local study folders (or set `CHRONO_LOCH_MATH_NOTEBOOK` / `CHRONO_LOCH_PHYS_NOTEBOOK` before first launch).

## Xournal++ Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Alt+Return` | Save `.xopp` and submit current room (`POST /api/xopp/submit`) |
| `Ctrl+Alt+H` | Request next Hint Scroll (`-20G`, `0G` with Euler's Lens, or `-1 HP`) |
| `Ctrl+Alt+R` | Tactical retreat (promote room to Nemesis bestiary) |

## Verification

```bash
cargo clippy --all-targets -- -D warnings
cargo test
uv run --with sympy --with matplotlib --with pytest pytest scripts/test_verify_math.py
```

## Anti-Hallucination Vision Pipeline

1. **Ink check:** `.xopp` XML is inspected first; pages with zero user `<stroke>`/`<text>` tags are rejected immediately.
2. **Layer strip:** `Quest Card` layers are stripped before calling `xournalpp -i` so only user handwriting is exported.
3. **Blind OCR:** Ollama receives zero problem statement, hints, or reference steps and transcribes only visible handwriting.
4. **Deterministic verdict:** Missing/blank transcriptions always fail; extracted answers are verified strictly by SymPy.

## Data Paths

- SQLite database: `~/.local/share/chrono-loch/chrono_loch.db`
- Generated `.xopp` runs & card PNGs: `~/.local/share/chrono-loch/runs/` (configurable in `CFG`)
- Architecture notes: [docs/architecture.md](docs/architecture.md)

## License

[MIT](LICENSE)
