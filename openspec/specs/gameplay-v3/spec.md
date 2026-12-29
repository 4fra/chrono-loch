# gameplay-v3 Specification

## Purpose

TBD - created by archiving change v3-mastery-suite. Update Purpose after archive.

## Requirements

### Requirement: Run Consumables Shop and Mid-Run Usage
The system SHALL sell single-use consumables (`time_freeze`, `shield_patch`, `reroll`, `double_down`) for Gold and allow consuming them during an active unfinalized room.

#### Scenario: Using double down doubles room payout once
- **WHEN** the player activates `DOUBLE DOWN` in an active pending room and clears it
- **THEN** the room XP and Gold rewards are doubled and the active double-down marker resets.

### Requirement: Pre-Run Heat Pacts
The system SHALL allow players to toggle optional Heat Pacts (`no_hints`, `half_timer`, `glass_shield`, `no_retreat`) before starting a run, applying both difficulty constraints and XP/Gold bonus multipliers.

#### Scenario: Glass shield and half timer constrain run parameters
- **WHEN** a run starts with `glass_shield` and `half_timer` enabled
- **THEN** starting HP is capped at `1`, room time limits are halved (minimum 60s), and stored pact multipliers apply on room clears.

### Requirement: Stats Analytics and Drill Sniper
The system SHALL compute subject accuracy, grade distribution, top mistake tags, and weakest focus from telemetry and mastery, and SHALL allow launching a 3-room `drill` run targeting that weakness.

#### Scenario: Weakest focus selects most frequent recent mistake
- **WHEN** recent telemetry contains multiple `sign_error` failures
- **THEN** `STATS` reports `sign_error` as the top mistake and weakest focus for `[SNIPE WEAKEST (3-ROOM DRILL)]`.

### Requirement: Live Ollama Step-Check Without Answer Leakage
The system SHALL support a paid (`10G`) mid-solve derivation check via local Ollama Vision that receives the handwriting PNG and problem prompt without `sympy_expr` or `solution_steps`.

#### Scenario: Step-check parses structured diagnostic JSON
- **WHEN** Ollama returns a valid JSON verdict with `ok_so_far`, `line_ref`, and `diagnosis`
- **THEN** the UI displays the concise diagnostic line and deducts `10G` only when the request succeeds.

### Requirement: Exam Boss Simulator and Optional Obsidian Export
The system SHALL provide a 6-room / 45-minute shared-clock `exam` mode with `no_hints` enforced once mastery thresholds are met (or dev bypass is active), and SHALL optionally export run summaries, failed/boss notes, and handwriting PNGs into a user-configured Obsidian directory.

#### Scenario: Obsidian export creates log and review notes when configured
- **WHEN** `obsidian_vault_dir` points to an existing directory and a run finishes with a failed or boss room
- **THEN** `ChronoLoch/run-log.md` is appended and a Markdown review note is created under `ChronoLoch/notes/`.

### Requirement: Daily Streak, Streak Freeze, and Desktop Release Installer
The system SHALL track UTC consecutive active days with up to 3 purchasable Streak Freezes (`80G` each) and SHALL provide `scripts/install_desktop.sh` to build and install a release binary, SVG icon, and `.desktop` entry under `$HOME/.local`.

#### Scenario: Streak freeze saves a single missed UTC day
- **WHEN** 2 UTC days have elapsed since `last_active_date` and `freezes_owned > 0`
- **THEN** refreshing the streak consumes 1 freeze and preserves `current_days` instead of resetting to 0.
