# gameplay-v2 Specification

## Purpose

TBD - created by archiving change v2-gameplay-juice. Update Purpose after archive.

## Requirements

### Requirement: Push Deeper Escalating Run Bag
Each active run SHALL maintain a bag of pending XP and Gold with an escalating depth multiplier (`1.00x`, `1.25x`, `1.60x`, `2.00x`). After clearing a non-final room, the player SHALL be able to push deeper or cash out safely.

#### Scenario: Cashing out banks multiplied bag into debrief
- **WHEN** the player clears Room 2 and selects `CASH OUT`
- **THEN** the run ends, the multiplied bag XP and Gold are granted, and the `RUN DEBRIEF` screen is displayed.

### Requirement: Passive Relics Shop and Equipped Cap
The system SHALL expose 6 passive relics purchasable with Gold and allow at most 3 simultaneously equipped relics.

#### Scenario: Equipping a fourth relic is rejected
- **WHEN** 3 relics are already equipped and the player attempts to equip a 4th
- **THEN** the system rejects the equip action and leaves the 3 equipped relics unchanged.

### Requirement: Daily Bounties
The system SHALL generate 3 UTC-dated daily contracts with ASCII progress bars and allow each completed contract to be claimed exactly once.

#### Scenario: Completing clean solve advances bounty
- **WHEN** the player clears a room with zero hints used
- **THEN** the clean-solve bounty increments toward its target and unlocks claiming upon reaching `3/3`.

### Requirement: Lecture Mastery and Rust
The system SHALL track `0..100%` mastery per source and display a `[RUST]` tag when a source has not been practiced for more than 7 days.

#### Scenario: S-rank clear raises mastery and clears rust
- **WHEN** the player achieves an `S` grade on a run using a source
- **THEN** that source's mastery increases by 25 percentage points (capped at 100) and its last practiced timestamp resets to now.

### Requirement: One-Minute Spark Micro-Run
The system SHALL provide a `[1-MIN SPARK]` action in `PORTAL` that generates a single 60-second room run to lower startup friction.

#### Scenario: Spark run creates a single 60-second room
- **WHEN** the user triggers `[1-MIN SPARK]`
- **THEN** a 1-room `spark` run with a 60-second timer is generated and launched in Xournal++.

### Requirement: NotebookLM Progress Log Sync Back
The system SHALL replace the `"ChronoLoch Progress Log"` text source in NotebookLM with updated mastery, recent outcomes, active Nemesis topics, and curses, and SHALL exclude that title from top-N lecture selection.

#### Scenario: Progress log does not occupy a lecture slot
- **WHEN** `lecture_ranker` receives `"ChronoLoch Progress Log"` alongside lecture sources
- **THEN** the progress log is filtered out before selecting the newest N lectures.
