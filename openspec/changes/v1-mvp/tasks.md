# Tasks: ChronoLoch V1 MVP

- [x] Initialize git repo, `.gitignore`, `README.md`, and OpenSpec (`antigravity`)
- [ ] Configure pure-Rust Cargo crate (`eframe`/`egui`, `rusqlite`, `tiny_http`, `rodio`, `reqwest`)
- [ ] Implement Python SymPy verifier (`scripts/verify_math.py`) and Quest Card PNG renderer (`scripts/render_card.py`) with pytest tests
- [ ] Implement SQLite schema, models, seeds, and persistence queries (`src/db/`)
- [ ] Implement `nlm` CLI adapter, chronological lecture ranker, and local notes scanner (`src/sources/`)
- [ ] Implement NotebookLM prompt builder, SymPy bridge, and 2-tier judge (`src/ai/`)
- [ ] Implement dungeon generator, cooldown gates, chests, Nemesis engine, and scoring (`src/game/`)
- [ ] Implement dark graph `.xopp` builder, launcher, and localhost IPC server (`src/xopp/`)
- [ ] Add Xournal++ Lua plugin and installer (`xournalpp-plugin/ChronoLoch/`)
- [ ] Implement minimal audio (`src/audio/`) and 100% OG utilitarian `egui` Hub + compact HUD (`src/ui/`)
- [ ] Finalize docs, run full verification suite (`cargo test`, `cargo clippy`, `cargo build`, `pytest`, line-count audit), and update Obsidian-dev
