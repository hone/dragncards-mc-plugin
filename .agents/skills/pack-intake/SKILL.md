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

## 1. Dump the Pack & Run Deterministic Audit
If refreshing upstream data first, run `make cerebro && make marvelcdb`. Then run the compiled CLI audit over offline fixtures:

```bash
cargo run -- audit --offline --pack <query> --cards
```

- `<query>` accepts a pack number (`63`), case-insensitive name/substring (`elektra`), or pack UUID.
- Omit `--pack <query>` to sweep all official packs, or add `--strict` to exit non-zero on un-allowlisted findings.

## 2. Review Every Card Against Existing Plugin Primitives
Inspect both the top-level **Findings** (Rules A–D) and every printing under **=== Cards ===** (rules text + compiled `DragnCard` fields).

Keep existing reusable primitives in mind so ergonomic automations stay lightweight and idiomatic:
- **Pipeline (`src/`):** `rules.rs` modifiers (`hand_size`, `identity_hit_points_modifier`, `uses`, `toughness`, `permanent`, `starting`, `victory`, icons), `dragncards/database.rs` dual-art / lettered-ID / `CardBack` allowlists, `marvelcdb.rs` ID parity, `cli/decks.rs` (`playerNDeck2`, `playerNOutOfPlay` linked bundles, `Special` / `Supplementary` sets).
- **DragnLang (`json/functions.json`, `json/cardProperties.json`, `json/automation.json`):**
  - `DISCARD_UNTIL` — discard from a source deck until matching a condition (guards empty decks).
  - `SHUFFLE_TOP_N_CARDS` — move up to `N` top cards from source to destination, shuffle, and log remaining counts.
  - `LOAD_MODE_CARDS` — load required/mode sets cleanly.
  - `TOGGLE_PLAYER_DECK_2` / `TOGGLE_ENCOUNTER_2_DECK` — expose secondary hero/scenario decks.
  - `onDiscardActionList` — generic in-play discard hook via `DISCARD_CARD`.

## 3. Present the 4-Bucket Triage Table
Before locking `docs/specs/NNN-<pack>/rfc.md`, present all reviewed cards grouped into four buckets so the user can approve or trim scope cleanly:

| Bucket | Scope & Criteria | Where It Lands |
| :--- | :--- | :--- |
| **Pipeline / Data Must-Haves** | Unparsed static TSV modifiers, lettered-ID / `UniqueArt` / `CardBack` traps, MarvelCDB mismatches, `Linked (...)` bundles, `Special` / `Supplementary` sets | `src/rules.rs`, `src/dragncards/database.rs`, `src/marvelcdb.rs`, `src/cli/decks.rs` |
| **Setup & Lifecycle Triggers** | Scenario `postLoadActionList` setup, secondary deck/bundle auto-loads, `onDiscardActionList`, Victory Display or `gameRules` state triggers | `fixtures/post_load_action_list/`, `json/automation.json`, `json/prompts.json` |
| **Ergonomic `Shift+A` Candidates (opt-in)** | Repetitive or tedious tabletop loops covered cleanly by existing helpers (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, deck searches/shuffles), pitched with effort notes | `json/automation.json` (`cards.<uuid>.ability.A`) |
| **Reviewed — Leave Manual** | Standard cards or fiddly one-off abilities intentionally left manual on the tabletop so nothing is silently missed | Explicitly accounted for in `rfc.md` *Non-Goals* |

## 4. Record Decisions in `rfc.md`
- Add all confirmed items from the first three buckets to `## 2. Goals` and `## 3. Proposal`.
- Record declined `Shift+A` candidates and intentional manual cards under `## 2. Non-Goals` with a brief rationale so future sessions do not re-litigate them.
