# Design: ChronoLoch V1 MVP

## Architecture

Single-binary pure Rust application (`eframe`/`egui` + `rusqlite` + `tiny_http` + `rodio`) with two lightweight Python helper scripts invoked via `uv run`:

1. `src/db/`: SQLite schema, migrations, models, and CRUD queries (`subjects`, `runs`, `rooms`, `nemesis`, `chests`, `player_profile`).
2. `src/sources/`: `nlm` CLI client, chronological lecture ranker (handling alphabetical `nlm source list --json` output), and local notes scanner.
3. `src/ai/`: strict JSON prompt builder for NotebookLM, `uv run` bridge to SymPy & card renderer, local Ollama Blind OCR judge (`ollama_judge.rs`), and Tier 1 SymPy / optional Tier 2 Gemini Vision judge.
4. `src/game/`: 4-room dungeon generator, reverse-psychology cooldown gates, timed chests + disarm, Nemesis spaced repetition (`2d -> 5d -> 10d`), XP/Gold/Combo/HP/Curses scoring.
5. `src/xopp/`: gzipped XML `.xopp` builder matching `dark-xournal-template.xopt`, detached launcher + `xournalpp -i` PNG exporter, and localhost HTTP IPC server (`127.0.0.1:47321`).
6. `src/audio/`: minimalist procedural `rodio` sine-wave cues (graceful no-op if muted or headless).
7. `src/ui/`: strict OG utilitarian `egui` Hub (`PORTAL`, `RUN`, `CHESTS`, `NEMESIS`, `CFG`) and compact `360x290` always-on-top `HUD` mode.
8. `xournalpp-plugin/ChronoLoch/`: Lua plugin registering `Ctrl+Alt+Return`, `Ctrl+Alt+H`, `Ctrl+Alt+R`.

## Key Decisions

- **Pure Rust over Tauri:** avoids dual-language IPC/Node toolchain overhead and WebKitGTK Wayland quirks while matching the OG utilitarian UI philosophy natively.
- **Python `matplotlib.mathtext` over `pdflatex`:** local TeX install lacks `amsmath`/`xcolor`/`standalone`; `uv run --with sympy --with matplotlib` handles both symbolic math checking and dark Quest Card PNG rendering.
- **Dual `.xopp` layers:** `Quest Card` holds the problem PNG on layer 1 so erasing ink on layer 2 (`Solution`) never erases the problem statement.
- **Non-blocking background worker:** `nlm` queries, SymPy calls, and Gemini Vision requests run on worker threads and wake `egui` via `ctx.request_repaint()`.
