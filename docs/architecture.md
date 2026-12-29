# ChronoLoch Architecture

## Module Map

- `src/db/`: SQLite schema (`subjects`, `runs`, `rooms`, `nemesis`, `chests`, `player_profile`), typed models, and transactional queries.
- `src/sources/`:
  - `nlm_client.rs`: wraps local `nlm` CLI (`source list --json`, `notebook query --source-ids ... --new-conversation --json`).
  - `lecture_ranker.rs`: filters `status == 2`, deduplicates titles, and ranks Polish lecture/exercise titles chronologically (`YYYY-MM-DD`, `YYYYMMDD`, `DD.MM`, `wykład N`, `ćwiczenia N`).
  - `local_notes.rs`: lists recent `.pdf`, `.xopp`, and `.md` files from each subject's study directory.
- `src/ai/`:
  - `prompt_builder.rs`: strict JSON Polish prompts for 4-room runs and 3-min disarm tasks, plus resilient fenced JSON extractor.
  - `sympy_bridge.rs`: calls `scripts/verify_math.py` and `scripts/render_card.py` through `uv run`.
  - `vision_judge.rs`: Tier 1 symbolic check (zero API keys) and Tier 2 optional `gemini-2.5-flash` handwriting judge over exported `.xopp` PNGs.
- `src/game/`:
  - `dungeon.rs`: 4-room generator (`warmup`, 3-option `crossroads`, due `nemesis` or `miniboss`, `boss`) and single-room `disarm` generator.
  - `cooldowns.rs`: reverse-psychology campaign floor lock (`16h` default, dev bypass), timed loot chests (`2h/6h/12h`), early disarm unlock, soft stability rust.
  - `nemesis.rs`: spaced-repetition enemy promotion (`Tier 1->3`, `2d -> 5d -> 10d`, `2x` bounty).
  - `scoring.rs`: XP/level curve, Gold, HP shields, Combo (`D..SSS`), Hint charging, and Curse tracking/dispel.
- `src/xopp/`:
  - `builder.rs`: writes gzipped Xournal++ 1.3.8 XML (`#000000ff` `graph`, A4 Landscape default) with two layers per page (`Quest Card` PNG on layer 1, empty `Rozwiazanie` on layer 2).
  - `launcher.rs`: detached `xournalpp` launcher and `xournalpp -i` PNG page exporter.
  - `ipc_server.rs`: localhost HTTP server (`127.0.0.1:47321`) accepting `GET /api/health` and `POST /api/xopp/{submit,hint,retreat}`.
- `src/audio/`: minimalist procedural `rodio` terminal tones (no-op if muted or headless).
- `src/ui/`: strict OG utilitarian `eframe`/`egui` views (`PORTAL`, `RUN`, `CHESTS`, `NEMESIS`, `CFG`) and compact `360x290` always-on-top `HUD` mode.

## Threading Model

- UI thread stays responsive at all times (`ctx.request_repaint_after(1s)` for live timers).
- Long operations (`nlm` calls, SymPy verification, card rendering, Gemini Vision, plugin installer) run on background threads sending `WorkerResult` over `mpsc`.
- Localhost HTTP IPC runs on a dedicated thread sending `IpcEvent` over `mpsc` and waking `egui` via `ctx.request_repaint()`.
