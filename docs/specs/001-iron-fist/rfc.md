---
status: done
updated: 2026-12-15
---

# RFC: Iron Fist Hero Pack (`001-iron-fist`)

## 1. Problem Statement
The *Iron Fist* hero pack (Pack `64`, `3443cfc5-3796-4d53-9606-2b20233b90e0`) is now live in Cerebro (`fixtures/cerebro/packs.json`, `sets.json`, `cards.json`) and MarvelCDB (`fixtures/marvelcdb.json`, `64001a`–`64033`). Two hero-pack-specific gaps remain for a clean rollout:

1. *Helpful Bystander* (`64013`, Protection Ally) has rules text `"Your hero gets +1 hand size."` (without `"while in hero form"`). `rules.rs` currently returns `None` for both `hero_hand_size_modifier` and `alter_ego_hand_size_modifier`, so the TSV omits its +1 hero hand-size automation.
2. *Deep Breathing* (`64002`, Iron Fist Event) discards from the top of the player's deck until an *Iron Fist* set card is discarded, then adds it to hand—an ergonomic `Shift+A` ability using `DISCARD_UNTIL`. Additionally, `DISCARD_UNTIL` currently calls `DISCARD_CARD(null, $CONTROLLER)` when `$SOURCE_GROUP_ID` is empty instead of short-circuiting safely.

## 2. Goals & Non-Goals
### Goals
- Parse sentence/line-start `"Your hero gets +N hand size."` into `hero_hand_size_modifier` (and exclude it from `alter_ego_hand_size_modifier`) in `src/rules.rs` for *Helpful Bystander* (`64013`), while rejecting conditional mid-sentence `"While ..., your hero gets ..."` clauses and preserving existing hand-size tests.
- Guard empty source decks at the top of `DISCARD_UNTIL` in `json/functions.json` (protecting all callers) and add `Shift+A` ability automation for *Deep Breathing* (`64002`, UUID `cdb31659-197e-5cad-8d5d-5e6ba5368ad1`) in `json/automation.json` under `automation.cards.<uuid>.ability.A` using `$CARD_ITEM.sides.A.set == "Iron Fist"`.
- Regenerate and verify `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json` via offline CLI commands.

### Non-Goals
- Release announcement in `json/announcements.json` (deferred to a combined Shadowland + Iron Fist + Elektra announcement after all three packs are complete).
- `SetType::Special` (`"Special Set"`) deserialization and ingestion (already shipped in `003-shadowland`).
- Card abilities for other Iron Fist cards (e.g., *Book of the Iron Fist* `64007`, *Chi* counters, or *Davos* / *Crane Daughter* `64027`–`64028`); keep Iron Fist clean per user direction.
- *Elektra* (`002-elektra`), automated new-pack ingestion audits (`004-new-pack-audit`), or DragnLang linting (`005-dragnlang-lint`).

## 3. Proposal
1. **Fix *Helpful Bystander* (`64013`) hand-size parsing (`src/rules.rs`):**
   - Extend `HERO_HAND_SIZE_RE` (shared between `hero_hand_size_modifier` and `alter_ego_hand_size_modifier`) with a sentence/line-start branch `(?:^|[\n.]\s*)your\s+hero\s+gets\s+([+-]\d+)\s+hand\s+size` (matching capture group 3 alongside groups 1 and 2).
   - Verify `"Your hero gets +N hand size."` (at start of text, after `\n`, or after `.`) yields `hero_hand_size_modifier = Some(N)` and `alter_ego_hand_size_modifier = None`, while mid-sentence conditional clauses like `"While ..., your hero gets -1 hand size"` yield `(None, None)` and all existing hand-size tests remain unchanged.
2. **Guard `DISCARD_UNTIL` and automate *Deep Breathing* (`64002`) via `Shift+A`:**
   - In `json/functions.json`, guard `DISCARD_UNTIL` with `LENGTH($GAME.groupById.$SOURCE_GROUP_ID.stackIds) > 0`, logging `"{{$SOURCE_GROUP.label}} is empty."` via a flat `$SOURCE_GROUP` variable when empty.
   - In `json/automation.json`, register `automation.cards.cdb31659-197e-5cad-8d5d-5e6ba5368ad1.ability.A` for *Deep Breathing* (`64002`, `uuid("64002")`), logging the ability use and calling `DISCARD_UNTIL` with `{{$PLAYER_N}}Deck`, `{{$PLAYER_N}}Hand`, `["POINTER", ["EQUAL", "$CARD_ITEM.sides.A.set", "Iron Fist"]]`, and `"$ALIAS_N"`.
3. **Regenerate derived artifacts:**
   - Run `cargo run -- database --offline` (`marvelcdb.tsv`) and `cargo run -- decks --offline` (`json/preBuiltDecks.json`, `json/deckMenu.json`).

### Verification Strategy
- **Rust unit tests (`src/rules.rs`):** Cover *Helpful Bystander* (`64013`), sentence-start after `.`, start-of-string, conditional `"While ..., your hero gets -1 hand size"` rejection, and all existing hand-size cases.
- **Integration contract tests (`tests/iron_fist_contract.rs`):** Verify `INV-1` through `INV-5` (regex contract, `DISCARD_UNTIL` empty-deck guard, *Deep Breathing* `automation.json` entry, offline generated TSV & deck artifacts, and JSON/DragnLang safety).

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Handle *Helpful Bystander* (`64013`) in `json/automation.json` vs `src/rules.rs` | `rules.rs` handles static hand-size modifiers at the TSV level (`2344cf7`), keeping runtime triggers minimal and uniform | **Selected:** Extend `src/rules.rs` |
| Unanchored `your hero gets +N hand size` vs sentence/line-start anchored `(?:^\|[\n.]\s*)` | Unanchored could false-match mid-sentence conditional clauses (`"While ..., your hero gets -1 hand size"`) while sentence-start catches both top-of-card and multi-sentence cards | **Selected:** Sentence/line-start anchor |
| Empty-deck guard inside `DISCARD_UNTIL` (`json/functions.json`) vs per-caller guard in *Deep Breathing* | Guarding inside `DISCARD_UNTIL` keeps callers simple and protects all existing callers (*The King's Gambit*, *The Island of Dr. Zola*, *Deep Breathing*); new rooms receive the updated function | **Selected:** Guard inside `DISCARD_UNTIL` |
| Implement *Deep Breathing* (`64002`) custom loop vs `DISCARD_UNTIL` | `DISCARD_UNTIL` already handles discard-until-match and moving the matched card | **Selected:** Reuse `DISCARD_UNTIL` |

## 5. Open Questions & Risks
- **Open Question:** None blocking; Stage 1 approved and ready for Stage 2 (`spec.md`).
- **Risk:** `cargo test` inside the standard sandbox hits read-only `~/.cargo/registry/src/` when dependencies aren't cached in-sandbox; mitigate by running `cargo test` with `BypassSandbox: true` (as documented in session handoff notes).
