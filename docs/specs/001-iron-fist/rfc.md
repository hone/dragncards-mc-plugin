---
status: idea
updated: 2026-12-15
---

# RFC: Iron Fist Hero Pack (`001-iron-fist`)

## 1. Problem Statement
The *Iron Fist* hero pack (Pack `64`, `3443cfc5-3796-4d53-9606-2b20233b90e0`) is now live in Cerebro (`fixtures/cerebro/packs.json`, `sets.json`, `cards.json`) and MarvelCDB (`fixtures/marvelcdb.json`, `64001a`–`64033`). Two hero-pack-specific gaps remain for a clean rollout:

1. *Helpful Bystander* (`64013`, Protection Ally) has rules text `"Your hero gets +1 hand size."` (without `"while in hero form"`). `rules.rs` currently returns `None` for both `hero_hand_size_modifier` and `alter_ego_hand_size_modifier`, so the TSV omits its +1 hero hand-size automation.
2. *Deep Breathing* (`64002`, Iron Fist Event) discards from the top of the player's deck until an *Iron Fist* set card is discarded, then adds it to hand—an ergonomic `Shift+A` ability using `DISCARD_UNTIL`.

## 2. Goals & Non-Goals
### Goals
- Parse `"Your hero gets +N hand size."` into `hero_hand_size_modifier` (and exclude it from `alter_ego_hand_size_modifier`) in `src/rules.rs` for *Helpful Bystander* (`64013`) without regressing existing hand-size tests.
- Add `Shift+A` ability automation for *Deep Breathing* (`64002`) in `json/automation.json` using the existing `DISCARD_UNTIL` DragnLang function.
- Add the Iron Fist release announcement in `json/announcements.json` and regenerate/verify `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json`.

### Non-Goals
- `SetType::Special` (`"Special Set"`) deserialization and ingestion for *Dark Protégé*; that belongs to *Shadowland* (`003-shadowland`), which ships first.
- Card abilities for other Iron Fist cards (e.g., *Book of the Iron Fist* `64007`, *Chi* counters, or *Davos* / *Crane Daughter* `64027`–`64028`); keep Iron Fist clean per user direction.
- *Elektra* (`002-elektra`) or automated new-pack ingestion audits (`004-new-pack-audit`).

## 3. Proposal
1. **Fix *Helpful Bystander* (`64013`) hand-size parsing:**
   - Extend `HERO_HAND_SIZE_RE` in `src/rules.rs` (`hero_hand_size_modifier` and `alter_ego_hand_size_modifier`) so `"Your hero gets +N hand size."` (with or without `"while ... in hero form"`) yields `hero_hand_size_modifier = Some(1)` and `alter_ego_hand_size_modifier = None`.
   - Verify all existing hand-size unit tests and official card expectations remain unchanged.
2. **Automate *Deep Breathing* (`64002`) via `Shift+A`:**
   - Register `64002`'s deterministic UUID (`uuid("64002")`) in `json/automation.json` under `cardAbilities` (Side `A`).
   - Call `DISCARD_UNTIL` with source `{{$PLAYER_N}}Deck`, destination `{{$PLAYER_N}}Hand`, and condition `$CARD.sides.A.set == "Iron Fist"`, plus clear chat logging.
3. **Regenerate derived artifacts & announcement:**
   - Update `json/announcements.json`.
   - Run `cargo run -- database --offline` (`marvelcdb.tsv`) and `cargo run -- decks --offline` (`json/preBuiltDecks.json`, `json/deckMenu.json`).

### Verification Strategy
- **Rust tests (`cargo test`):** Verify `Helpful Bystander` (`64013`) produces `(hero: Some(1), alter_ego: None, global: None)` alongside existing `rules.rs` tests.
- **CLI offline generation & TSV/JSON checks:** Run `cargo run -- database --offline` and `cargo run -- decks --offline`, confirm `Iron Fist (Hero)`, `Iron Fist (Hero) [marvelcdb bundle]`, and `Iron Fist Nemesis (Nemesis)` exist in `json/preBuiltDecks.json` and `json/deckMenu.json`, confirm `64013` has `heroHandSizeModifier = 1` in `marvelcdb.tsv`, and validate all `json/*.json` syntax (`make lint` / `python3 -m json.tool`).

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Handle *Helpful Bystander* (`64013`) in `json/automation.json` vs `src/rules.rs` | `rules.rs` handles static hand-size modifiers at the TSV level (`2344cf7`), keeping runtime triggers minimal and uniform | **Selected:** Extend `src/rules.rs` |
| Implement *Deep Breathing* (`64002`) custom loop vs `DISCARD_UNTIL` | `DISCARD_UNTIL` already handles empty-deck termination and moving the matched card | **Selected:** Reuse `DISCARD_UNTIL` |

## 5. Open Questions & Risks
- **Open Question:** None blocking; ready for Stage 2 (`spec.md`) after `c` on this RFC.
- **Risk:** `cargo test` inside the standard sandbox hits read-only `~/.cargo/registry/src/` when dependencies aren't cached in-sandbox; mitigate by running `cargo test` with `BypassSandbox: true` (as documented in session handoff notes).
