# Proposal: ChronoLoch V1 MVP

## Why

Daily mathematics and physics problem solving in Xournal++ suffers from startup friction, flat difficulty progression, and weak feedback loops. ChronoLoch turns recent university lectures into short, high-signal roguelike dungeon runs with an OG utilitarian interface.

## What Changes

- Initialize a pure-Rust (`eframe`/`egui`) native Linux desktop application with zero-radius, flat dark utilitarian styling and a compact always-on-top HUD toggle.
- Integrate the local authenticated `nlm` CLI (`notebooklm-mcp-cli`) with chronological ranking of Polish lecture/exercise titles and dates (default: latest 6 ready sources).
- Add a Python SymPy bridge (`scripts/verify_math.py`) for symbolic/unit verification and a `matplotlib.mathtext` renderer (`scripts/render_card.py`) for dark Quest Card PNGs.
- Generate native Xournal++ 1.3.8 `.xopp` files (dark `#000000ff` graph paper, A4 Landscape default, dual layers: locked `Quest Card` PNG layer + active `Rozwiazanie` layer).
- Provide a Xournal++ Lua plugin (`ChronoLoch`) using non-conflicting shortcuts (`Ctrl+Alt+Return`, `Ctrl+Alt+H`, `Ctrl+Alt+R`) communicating over localhost HTTP (`127.0.0.1:47321`).
- Implement SQLite persistence for dungeon runs, Crossroads room choices, 2-tier grading (SymPy + optional Gemini Vision), Nemesis spaced repetition, timed loot chests with 3-min disarm tasks, campaign floor cooldown gates, active curses, and minimal procedural audio.

## Impact

- New repository at `/home/fra/Projects/chrono-loch`.
- Local database and generated `.xopp` runs stored under `~/.local/share/chrono-loch/` (configurable).
- Optional Lua plugin installed to `~/.config/xournalpp/plugins/ChronoLoch/`.
