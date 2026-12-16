---
name: pack-intake
description: >-
  Review all cards in a new Marvel Champions hero, scenario, or campaign pack
  using `dragncards-mc audit --offline --pack <query> --cards` and produce a
  4-bucket automation triage table during Stage 1 (`rfc.md`) of a pack spec.
  Use when adding a new pack, auditing pack cards for automations, or drafting
  a pack RFC.
---

# Pack Intake & Automation Triage

Use this workflow when onboarding a new official *Marvel Champions* pack or drafting Stage 1 (`rfc.md`) for a pack spec under `docs/specs/`.

## 1. Refresh Derived Data & Run the Audit
If refreshing upstream data first, run `make cerebro && make marvelcdb` and regenerate `json/preBuiltDecks.json`, then run the compiled audit over offline fixtures:

```bash
cargo run -- decks --offline
cargo run -- audit --offline --pack <query> --cards
```

- `<query>` accepts a pack number (`63`), case-insensitive name/substring (`elektra`), or pack UUID.
- Omit `--pack <query>` to sweep all official packs, or add `--strict` to exit non-zero on un-overridden findings.
- The four descriptive checks are:
  - `modifier-coverage`: identity hand-size or hit-point modifier phrasing that parsed to `None`.
  - `lettered-id-card-back`: duplicate `database_id` printings or unpaired single-sided `CardBack::MultiSided`.
  - `marvelcdb-parity`: missing `marvelcdb_id` entries for packs already indexed in MarvelCDB.
  - `linked-or-special-set`: `Supplementary`/`Special` sets without a populated deck or `Linked (...)` cards absent from `json/preBuiltDecks.json`.

## 2. Triage Audit Findings & `fixtures/audit_overrides.toml`
Reason about every finding surfaced by `audit`:
- **Real pipeline or setup gaps:** Route to `rfc.md` **Goals** (fix `src/rules.rs`, `src/dragncards/database.rs`, `src/marvelcdb.rs`, `src/cli/decks.rs`, or `json/`).
- **Confirmed false positives / intentional exclusions:** Propose a `[[override]]` entry (`check`, `subject`, `reason`) in `fixtures/audit_overrides.toml` alongside the pack RFC rather than editing `src/audit.rs`.

## 3. Review Every Card Against Existing Plugin Primitives
Inspect every printing under **=== Cards ===** (rules text + compiled `DragnCard` fields) and keep existing reusable primitives in mind:
- **Pipeline (`src/`):** `rules.rs` modifiers (`hand_size`, `identity_hit_points_modifier`, `uses`, `toughness`, `permanent`, `starting`, `victory`, icons), `dragncards/database.rs` dual-art / lettered-ID / `CardBack`, `marvelcdb.rs` ID parity, `cli/decks.rs` (`playerNDeck2`, `playerNOutOfPlay` linked bundles, `Special` / `Supplementary` sets).
- **DragnLang (`json/functions.json`, `json/cardProperties.json`, `json/automation.json`):**
  - `DISCARD_UNTIL` — discard from a source deck until matching a condition (guards empty decks).
  - `SHUFFLE_TOP_N_CARDS` — move up to `N` top cards from source to destination, shuffle, and log remaining counts.
  - `LOAD_MODE_CARDS` — load required/mode sets cleanly.
  - `TOGGLE_PLAYER_DECK_2` / `TOGGLE_ENCOUNTER_2_DECK` — expose secondary hero/scenario decks.
  - `onDiscardActionList` — generic in-play discard hook via `DISCARD_CARD`.

## 4. Present the 4-Bucket Triage Table
Before locking `docs/specs/NNN-<pack>/rfc.md`, present all reviewed cards grouped into four buckets so the user can approve or trim scope cleanly:

| Bucket | Scope & Criteria | Where It Lands |
| :--- | :--- | :--- |
| **Pipeline / Data Must-Haves** | Unparsed static TSV modifiers, lettered-ID / `UniqueArt` / `CardBack` traps, MarvelCDB mismatches, `Linked (...)` bundles, `Special` / `Supplementary` sets | `src/rules.rs`, `src/dragncards/database.rs`, `src/marvelcdb.rs`, `src/cli/decks.rs` |
| **Setup & Lifecycle Triggers** | Scenario `postLoadActionList` setup, secondary deck/bundle auto-loads, `onDiscardActionList`, Victory Display or `gameRules` state triggers | `fixtures/post_load_action_list/`, `json/automation.json`, `json/prompts.json` |
| **Ergonomic `Shift+A` Candidates (opt-in)** | Repetitive or tedious tabletop loops covered cleanly by existing helpers (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, deck searches/shuffles), pitched with effort notes | `json/automation.json` (`cards.<uuid>.ability.A`) |
| **Reviewed — Leave Manual** | Standard cards or fiddly one-off abilities intentionally left manual on the tabletop so nothing is silently skipped | Explicitly accounted for in `rfc.md` *Non-Goals* |

## 5. Record Decisions in `rfc.md`
- Add all confirmed items from the first three buckets to `## 2. Goals` and `## 3. Proposal`.
- Record declined `Shift+A` candidates and intentional manual cards under `## 2. Non-Goals` (plus any approved `fixtures/audit_overrides.toml` suppressions) so future sessions do not re-litigate them.
