# dungeon-loop Specification

## Purpose

TBD - created by archiving change v1-mvp. Update Purpose after archive.

## Requirements

### Requirement: Chronological Lecture Selection
The system SHALL fetch sources via `nlm source list <notebook_id> --json`, filter to `status == 2`, deduplicate normalized titles, parse lecture/exercise numbers (`lecture`, `exercise`, `lab`, `tutorial`, `wyklad`, `cwiczenia`) and dates (`YYYY-MM-DD`, `YYYYMMDD`, `DD.MM`), and select the newest N sources (default 6).

#### Scenario: Alphabetical CLI output is ranked chronologically
- **WHEN** `nlm` returns sources sorted alphabetically (e.g., `Lecture 11 - 18.12`, `Lecture 2 math.m4a`, `Exercise 8 - 21.12`)
- **THEN** the ranker places `Exercise 8 - 21.12` and `Lecture 11 - 18.12` ahead of `Lecture 2`.

### Requirement: Four-Room Dungeon Generation
Each campaign or arena run SHALL contain 4 rooms:
1. Room 1 (`warmup`): short confidence-building problem.
2. Room 2 (`crossroads`): 3 selectable cards (`sprint`, `altar`, `mystery`).
3. Room 3 (`nemesis` or `miniboss`): injects the highest-priority overdue Nemesis enemy (`due_at <= now`) when available; otherwise generates a Mini-Boss.
4. Room 4 (`boss`): multi-step synthesis problem.

#### Scenario: Overdue Nemesis overrides Mini-Boss slot
- **WHEN** the active subject has an undefeated Nemesis with `due_at <= now`
- **THEN** Room 3 is populated with that Nemesis enemy and awards 2x XP/Gold upon defeat.

### Requirement: Reverse-Psychology Cooldowns and Chests
Beating a Campaign Floor Boss SHALL lock the next campaign floor for `cooldown_hours` (default 16h, bypassable when `dev_bypass_cooldown` is enabled) and drop a timed loot chest (`bronze` 2h, `silver` 6h, `gold` 12h) into an available slot (max 3). Arena practice runs SHALL remain available while the campaign gate is locked.

#### Scenario: Locked chest can be disarmed early
- **WHEN** the user triggers `[DISARM (3M)]` on a locked chest
- **THEN** a single-room 3-minute disarm run is generated and clearing it unlocks the chest immediately.

### Requirement: Dark Dual-Layer Xournal++ Export and IPC
Generated `.xopp` files SHALL use Xournal++ `fileversion="4"` with `#000000ff` `graph` background and two layers per room page (`Quest Card` PNG image on layer 1, empty `Solution` on layer 2). The localhost IPC server on `127.0.0.1:47321` SHALL accept `POST /api/xopp/submit`, `/hint`, and `/retreat` from the Lua plugin.

#### Scenario: Generated sheet isolates Quest Card from user ink
- **WHEN** a dungeon run is generated
- **THEN** each page in the `.xopp` archive contains a `Quest Card` image layer underneath an empty `Solution` drawing layer.

### Requirement: Two-Tier Grading and Anti-Hallucination Blind OCR
Tier 1 SHALL validate typed answers via SymPy (`simplify(user - expected) == 0`, numeric tolerance `1e-3`, normalized SI units). Tier 2 (local Ollama Vision `qwen3.5:9b` or optional Gemini API) SHALL verify user ink exists, strip `Quest Card`, run Blind OCR without solution leakage, and delegate correctness strictly to SymPy while locking finalized rooms.

#### Scenario: Blank page is rejected before Vision call
- **WHEN** the user triggers Vision grading on a page with zero user `<stroke>` or `<text>` elements
- **THEN** grading fails immediately without calling the Vision model or granting rewards.

#### Scenario: Finalized room blocks repeat payouts
- **WHEN** a room is marked `cleared` or `retreated`
- **THEN** further check, vision, hint, and retreat actions are blocked and rewards cannot be earned again.
