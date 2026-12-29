# ChronoLoch

Utilitarian native Linux desktop roguelike runner for daily mathematics and physics problem solving in Xournal++.

- **Stack:** Pure Rust (`eframe`/`egui`, `rusqlite`, `tiny_http`, `rodio`, `reqwest`) + Python helpers via `uv` (`sympy`, `matplotlib`).
- **UI:** 100% OG utilitarian dark mode (`0px` corner radius, flat panels, `1px` borders, monospace tabular timers, compact always-on-top `[HUD]` mode).
- **Specs:** Managed with OpenSpec (`openspec/`).

## Prerequisites

- `rustc` / `cargo` (tested on `1.101.0`)
- `uv` (for `sympy` verification and `matplotlib` Quest Card PNG rendering)
- `xournalpp` (`1.3.8+`)
- `nlm` (`notebooklm-mcp-cli`, authenticated)

## Run

```bash
cargo run --release
```

## Xournal++ Plugin

Install the companion Lua plugin (non-conflicting shortcuts):

```bash
./xournalpp-plugin/ChronoLoch/install.sh
```

Or click `INSTALL XOPP PLUGIN` inside the `CFG` tab. Restart Xournal++ after installing.

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Alt+Return` | Save `.xopp` and notify ChronoLoch HUD (`POST /api/xopp/submit`) |
| `Ctrl+Alt+H` | Request next Hint Scroll (`-20G` or `-1 HP`) |
| `Ctrl+Alt+R` | Tactical retreat (promote room into Nemesis bestiary) |

## Verification

```bash
cargo test
cargo clippy --all-targets -- -D warnings
uv run --with sympy --with matplotlib --with pytest pytest scripts/test_verify_math.py
```

## Data Paths

- SQLite database: `~/.local/share/chrono-loch/chrono_loch.db`
- Generated `.xopp` runs & card PNGs: `~/.local/share/chrono-loch/runs/` (configurable in `CFG`)
- Architecture notes: [docs/architecture.md](docs/architecture.md)
