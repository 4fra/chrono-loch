# Design: ChronoLoch V2 Gameplay Juice

## Architecture

New modular additions keep every file under 290 lines:
- `src/db/v2_models.rs`, `src/db/v2_queries.rs`: tables for `lecture_mastery`, `daily_bounties`, `player_relics`, `run_bags`, and `run_telemetry`.
- `src/game/relics.rs`: 6-relic catalog, equip limit (3), multiplier and perk hooks.
- `src/game/bounties.rs`: daily UTC contract generation, progress increment, and reward claiming.
- `src/game/mastery.rs`: source mastery delta math and >7d rust detection.
- `src/game/bag.rs`: escalating depth multiplier (`1.00 -> 1.25 -> 1.60 -> 2.00`) and safe base payout.
- `src/game/progress_sync.rs`: builds Markdown `ChronoLoch Progress Log`, replaces it in NotebookLM via `nlm`, generates adaptive prompt context, and builds 1-room `Spark` runs.
- `src/ui/ascii_widgets.rs`, `src/ui/shop_view.rs`, `src/ui/debrief_view.rs`, `src/ui/app_v2.rs`: utilitarian ASCII bars, animated tally, relic shop, debrief view, and V2 state handlers.

## Key Decisions

- **Exclude `ChronoLoch Progress Log` from lecture ranking:** prevents feedback logs from displacing actual university lectures in the user's top-N slot selection.
- **Safe shield-break payout:** losing all HP forfeits only the push-deeper multiplier, preserving earned base XP/Gold to avoid punitive study burnout.
- **Backward-compatible DB migrations:** `CREATE TABLE IF NOT EXISTS` ensures existing `~/.local/share/chrono-loch/chrono_loch.db` upgrades seamlessly.
