# ChronoLoch Architecture

## Module Map

- `src/db/`: SQLite schema (`subjects`, `runs`, `rooms`, `nemesis`, `chests`, `player_profile`, `lecture_mastery`, `daily_bounties`, `player_relics`, `run_bags`, `run_telemetry`), typed models (`models.rs`, `v2_models.rs`), and queries (`queries.rs`, `run_queries.rs`, `v2_queries.rs`).
- `src/sources/`:
  - `nlm_client.rs`: wraps local `nlm` CLI (`source list --json`, `notebook query`, `source delete`, `source add --text`).
  - `lecture_ranker.rs`: filters `status == 2`, excludes `ChronoLoch Progress Log`, deduplicates titles, and ranks lecture/exercise titles chronologically (`YYYY-MM-DD`, `YYYYMMDD`, `DD.MM`, `lecture`/`exercise`/`lab`/`tutorial`/`wyklad`/`cwiczenia N`).
  - `local_notes.rs`: lists recent `.pdf`, `.xopp`, and `.md` files from each subject's study directory.
- `src/ai/`:
  - `prompt_builder.rs`: strict JSON English prompts for 4-room runs (with adaptive progress context), 3-min disarm tasks, and 60s spark warmups.
  - `sympy_bridge.rs`: calls `scripts/verify_math.py` and `scripts/render_card.py` through `uv run`.
  - `ollama_judge.rs`: local Ollama Vision (`qwen3.5:9b`, `think: false`, `num_ctx: 3072`, `num_gpu: 99`, `keep_alive: "15m"`) operating in Blind OCR mode paired with deterministic SymPy verification.
  - `vision_judge.rs`: Tier 1 symbolic check (zero API keys) and Tier 2 optional `gemini-2.5-flash` handwriting judge.
- `src/game/`:
  - `dungeon.rs`: 4-room generator (`warmup`, 3-option `crossroads`, due `nemesis` or `miniboss`, `boss`) and single-room `disarm` generator.
  - `bag.rs`: escalating Push Deeper / Cash Out depth multiplier (`1.00 -> 1.25 -> 1.60 -> 2.00`) with safe base payout on shield break.
  - `relics.rs`: 6 passive relics (`chronometer`, `glass_cannon`, `eulers_lens`, `overclock`, `vendetta_sigil`, `curse_eater`), max 3 equipped.
  - `bounties.rs`: 3 UTC-dated daily contracts with claim tracking.
  - `mastery.rs`: per-source `0..100%` mastery and >7d `[RUST]` detection.
  - `progress_sync.rs`: builds Markdown `ChronoLoch Progress Log`, replaces it in NotebookLM via `nlm`, builds adaptive prompt hints, and generates 1-room `spark` runs.
  - `cooldowns.rs`: reverse-psychology campaign floor lock (`16h` default, dev bypass), timed loot chests (`2h/6h/12h`), soft stability rust.
  - `nemesis.rs`: spaced-repetition enemy promotion (`Tier 1->3`, `2d -> 5d -> 10d`, `2x` bounty).
  - `scoring.rs`: XP/level curve, Gold, HP shields, Combo (`D..SSS`), Hint charging, Curse tracking/dispel, and `is_room_finalized` anti-farming guard.
- `src/xopp/`:
  - `builder.rs`: writes gzipped Xournal++ 1.3.8 XML (`#000000ff` `graph`, A4 Landscape default) with two layers per page (`Quest Card` PNG on layer 1, empty `Solution` on layer 2).
  - `inspector.rs`: decompresses `.xopp`, counts user `<stroke>`/`<text>` tags outside `Quest Card`, and writes handwriting-only `.xopp` copies.
  - `launcher.rs`: detached `xournalpp` launcher, `xournalpp -i` PNG exporter, and `export_handwriting_png`.
  - `ipc_server.rs`: localhost HTTP server (`127.0.0.1:47321`) accepting `GET /api/health` and `POST /api/xopp/{submit,hint,retreat}`.
- `src/audio/`: minimalist procedural `rodio` terminal tones (`Portal`, `Clear`, `Crit`, `Hint`, `Fail`, `Lock`, `LevelUp`, `CashOut`).
- `src/ui/`: flat dark utilitarian `eframe`/`egui` views (`PORTAL`, `RUN`, `CHESTS`, `NEMESIS`, `RELICS`, `DEBRIEF`, `CFG`) and compact `360x290` always-on-top `HUD` mode.
