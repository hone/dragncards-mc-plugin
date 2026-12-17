# System Specification: Elektra Hero Pack (`002-elektra`)

## 1. File Path Manifest
### Create
- `tests/elektra_contract.rs` (Stage 3 contract tests; locked read-only during Stage 4)

### Modify
- `tests/new_pack_audit_contract.rs` (amend `004-new-pack-audit` `INV-7` offline corpus check to drop obsolete pending-Elektra assertions now that `tests/elektra_contract.rs::inv3` owns Pack 63)
- `src/rules.rs` (`CardRules::uses` extended to parse fixed `"enters play with N ... counter(s)"` phrasing while excluding `{i}` scaling expressions)
- `src/dragncards/database.rs` (include `"63012"` in the single-sided lettered-ID allowlist used by `uuid()` and `card_back()`)
- `src/marvelcdb.rs` (`card_id()` maps pack `"63"` positions `"12A"` and `"12B"` to `"63012"`)
- `src/cli/decks.rs` (`NINJA_DECK_SET_ID` → `playerNDeck2`; `"Double-Cross [treachery bundle]"` (`63035`–`63037`) → `playerNOutOfPlay`; `process_hero_deck` uses `printing.set_number.length()` when multiple printings in the same hero deck share a `marvelcdb_id`)
- `json/actionLists.json` (`elektraNinjaDiscardPrompt`, `discardOrShuffleIntoDeck`, `doubleCrossShuffleTreacheries`)
- `json/prompts.json` (`elektraNinjaDiscardChoice`, `discardOrShuffleIntoDeckChoice`, and *Double-Cross* trigger inside `discardVictoryChoice`)
- `json/automation.json` (`postLoadActionList` for Elektra Ninja deck/UI/seat/`menuOptions`, Hand nemesis minions `onDiscardActionList`, *Double-Cross* bundle auto-load & `owner`, *Elektra's Sai* duplicate-art swap; `automation.cards` `Shift+A` entries for `63001B`, `63007`, `63008`, `63009`, `63011`, `63034`)
- `marvelcdb.tsv` (regenerated via `cargo run -- database --offline`)
- `json/preBuiltDecks.json` (regenerated via `cargo run -- decks --offline`)
- `json/deckMenu.json` (regenerated via `cargo run -- decks --offline`)

## 2. Public Contract & Internal Design

### Public Interfaces (Contract)
- **Seam & Dependency Discipline:** Zero new external dependencies; zero edits to `json/functions.json`, `json/cardProperties.json`, or `json/gameProperties.json` (reuses `SHUFFLE_TOP_N_CARDS`, `DISCARD_CARD` generic `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`, built-in `SHUFFLE_TOP_X`, and immutable card `owner`). Deletion Test passed: no gratuitous wrapper traits or adapter modules introduced.

#### A. Rust Rules, Database & MarvelCDB Contracts (`src/rules.rs`, `src/dragncards/database.rs`, `src/marvelcdb.rs`)
```rust
// src/rules.rs
pub trait CardRules {
    /// Parses static counter counts from `Uses (N ... counters)` and fixed
    /// `"enters play with N ... counter(s)"` clauses (requiring whitespace after `N`
    /// so player-scaling `{i}` expressions such as `2{i} infamy counters` are excluded).
    fn uses(&self) -> Option<usize> {
        todo!()
    }
}

// src/dragncards/database.rs
/// Computes a deterministic v5 UUID (`NAMESPACE_OID`) for a Cerebro card code.
/// Dual-art single-sided cards in the allowlist (including `"63012"` for *Elektra's Sai*)
/// retain their full lettered code (`"63012A"`, `"63012B"`) so each artwork gets a distinct UUID,
/// `CardBack::Player`, and `/official/63012A.jpg` / `/official/63012B.jpg`.
pub fn uuid(code: &str) -> Uuid {
    todo!()
}

// src/marvelcdb.rs
/// Derives the MarvelCDB card code from Cerebro pack number and pack position.
/// Maps pack `"63"` positions `"12A"` / `"12B"` (*Elektra's Sai*) to `"63012"`.
pub fn card_id(pack_number: &str, pack_position: &str) -> String {
    todo!()
}
```

- Verified *Elektra's Sai* UUIDs (`Uuid::new_v5(&Uuid::NAMESPACE_OID, ...)`):
  - `"63012A"` → `ef9a355e-236a-58d8-ad00-36fbca63fc45` (`CardBack::Player`, `"/official/63012A.jpg"`, `marvelcdb_id: "63012"`)
  - `"63012B"` → `2e95845a-3926-5a94-960c-03125f239796` (`CardBack::Player`, `"/official/63012B.jpg"`, `marvelcdb_id: "63012"`)

#### B. Pre-Built Decks Contract (`src/cli/decks.rs`)
- **`Ninja (Supplementary)`** (`NINJA_DECK_SET_ID = 9c9ca42f-200f-4af8-8fb1-64c3c502a421`):
  - Mapped to `"playerNDeck2"`, producing `"Ninja (Supplementary)"` in `json/preBuiltDecks.json` with 6 total cards:
    - `2×` *Ninja Stars* (`63002`, `076d2488-95ac-51f0-acef-3e174e55b86e`)
    - `2×` *Ninja Strike* (`63003`, `6be09cf6-72ae-5ac2-8165-ca07b32b60bf`)
    - `2×` *Ninja Vanish* (`63004`, `a60735e4-7373-56b8-a75d-7d5cd8231fe7`)
- **`Double-Cross [treachery bundle]`**:
  - Built in `json/preBuiltDecks.json` with 3 cards loaded into `"playerNOutOfPlay"` (`quantity: 1` each):
    - `1×` *Backstab* (`63035`, `e528bde5-4ba7-5d85-96a7-0901b510dd26`)
    - `1×` *Misdirect* (`63036`, `39cdcf0a-c40d-5fde-a3f1-24d442c7115c`)
    - `1×` *Sabotage* (`63037`, `84e424da-70c3-5e1d-b012-595e4c0fb27e`)
- **`Elektra (Hero)`**:
  - Includes `1×` *Elektra's Sai* `63012A` (`ef9a355e-236a-58d8-ad00-36fbca63fc45`) and `1×` *Elektra's Sai* `63012B` (`2e95845a-3926-5a94-960c-03125f239796`).

#### C. DragnLang Action Lists & Prompts (`json/actionLists.json`, `json/prompts.json`)
- **`elektraNinjaDiscardPrompt` (`json/actionLists.json`):**
  - Executed via `$DISCARD_CARD.onDiscardActionList` inside `DISCARD_CARD`.
  - Binds `$OWNER` from `$DISCARD_CARD.owner` (falling back to `$PLAYER_N` if `null`) and invokes `["PROMPT", "$PLAYER_N", "elektraNinjaDiscardChoice", "$PLAYER_N", "$DISCARD_CARD.id", "$OWNER"]`.
- **`elektraNinjaDiscardChoice($PLAYER, $CARD_ID, $OWNER)` (`json/prompts.json`):**
  - Option `1` (*"Shuffle into Ninja Deck"*, hotkey `"1"`): reads `$CARD_NAME = $GAME.cardById.$CARD_ID.sides.A.name`, resets `rotation` to `0` and `tokens` to `{}`, moves `$CARD_ID` to `$NINJA_DECK_ID` (`"{{$OWNER}}Deck2"`) at `0`, shuffles `$NINJA_DECK_ID`, binds `$REMAINING` from `LENGTH($GAME.groupById.$NINJA_DECK_ID.stackIds)`, and logs `"{{$GAME.playerInfo.$PLAYER.alias}} shuffled {{$CARD_NAME}} into the Ninja deck ({{$REMAINING}} remaining)."` (flat scalar variables only; zero nested dotted paths in `{{...}}`).
  - Option `2` (*"Discard to Encounter Discard"*, hotkey `"2"`): reads `$CARD_NAME = $GAME.cardById.$CARD_ID.sides.A.name`, resets `rotation` to `0` and `tokens` to `{}`, moves `$CARD_ID` to `"sharedEncounterDiscard"` at `0`, and logs `"{{$GAME.playerInfo.$PLAYER.alias}} discarded {{$CARD_NAME}} to the encounter discard pile."`.
- **`discardOrShuffleIntoDeck` (`json/actionLists.json`):**
  - Generic reusable `onDiscardActionList` hook (zero card, set, or UUID hardcoding) invoking `["PROMPT", "$PLAYER_N", "discardOrShuffleIntoDeckChoice", "$PLAYER_N", "$DISCARD_CARD.id"]`.
- **`discardOrShuffleIntoDeckChoice($PLAYER, $CARD_ID)` (`json/prompts.json`):**
  - Option `1` (*"Shuffle into Deck"*, hotkey `"1"`): binds `$DISC_CARD = $GAME.cardById.$CARD_ID`, `$DECK_GROUP_ID = $DISC_CARD.deckGroupId`, `$CARD_NAME = $DISC_CARD.sides.A.name`, `$DECK_LABEL = $GAME.groupById.$DECK_GROUP_ID.label`, resets `rotation` to `0` and `tokens` to `{}`, moves `$CARD_ID` to `$DECK_GROUP_ID` at `0`, shuffles `$DECK_GROUP_ID`, and logs `"{{$GAME.playerInfo.$PLAYER.alias}} shuffled {{$CARD_NAME}} into {{$DECK_LABEL}}."`.
  - Option `2` (*"Discard Pile"*, hotkey `"2"`): binds `$DISC_CARD = $GAME.cardById.$CARD_ID`, `$CARD_NAME = $DISC_CARD.sides.A.name`, resets `rotation` to `0` and `tokens` to `{}`, moves `$CARD_ID` to `$DISC_CARD.discardGroupId` at `0`, and logs `"{{$GAME.playerInfo.$PLAYER.alias}} discarded {{$CARD_NAME}} to the discard pile."`.
- **`doubleCrossShuffleTreacheries` (`json/actionLists.json`):**
  - Counts copies of *Double-Cross* (`databaseId == "09b3c96c-7510-5a35-b581-f325e8af9f5b"` or `sides.A.name == "Double-Cross" && sides.A.type == "Player Side Scheme"`) in `sharedVictoryDisplay`. Only proceeds when count `<= 1` (preventing duplicate triggers when a second copy of *Double-Cross* enters Victory Display).
  - Resolves target out-of-play group (`{{$OWNER}}OutOfPlay` when owner is known, otherwise any group ID containing `"OutOfPlay"`), moves up to 1 copy each of *Backstab* (`63035`, `e528bde5-4ba7-5d85-96a7-0901b510dd26`), *Misdirect* (`63036`, `39cdcf0a-c40d-5fde-a3f1-24d442c7115c`), and *Sabotage* (`63037`, `84e424da-70c3-5e1d-b012-595e4c0fb27e`) (also matching by `sides.A.name` + `sides.A.type == "Treachery"` for `mc4db` imports) to `"sharedEncounterDeck"` at index `0`, counting `$MOVED_COUNT`.
  - If `$MOVED_COUNT > 0`, calls `["SHUFFLE_TOP_X", "sharedEncounterDeck", ["ADD", 10, "$MOVED_COUNT"]]` and logs the shuffle (in-place top-X shuffle clamps automatically when encounter deck has `< 10` cards and never empties `sharedEncounterDeck`, preventing false `encounterDeckEmptied` triggers).
- **`discardVictoryChoice` (`json/prompts.json`, Option 1):**
  - Before moving `$CARD_ID` into `sharedVictoryDisplay`, checks whether `$GAME.cardById.$CARD_ID` is *Double-Cross* (`databaseId == "09b3c96c-7510-5a35-b581-f325e8af9f5b"` or `sides.A.name == "Double-Cross"`) and no copy of *Double-Cross* is already in `sharedVictoryDisplay`; after moving `$CARD_ID` into `sharedVictoryDisplay`, invokes `["ACTION_LIST", "doubleCrossShuffleTreacheries"]` when that pre-move check passed.

#### D. Automation & Card Abilities (`json/automation.json`)
- **`postLoadActionList` per-card loop (`FOR_EACH_VAL $CARD_ID $GAME.loadedCardIds`):**
  - Ninja cards (`sides.A.set == "Ninja"`): `SET /cardById/$CARD_ID/owner "$PLAYER_N"` and `SET /cardById/$CARD_ID/onDiscardActionList "elektraNinjaDiscardPrompt"`.
  - Hand nemesis minions (`databaseId` in `["ba68c2c3-1614-5011-9617-6066f144f651", "baf8d3eb-ac20-5fae-bb88-72e60e7361cd", "39ef68d7-0c39-56fb-bd6f-9b26188e8df3"]` or `sides.A.type == "Minion"` with `sides.A.name` in `["Aka", "Hand Blademaster", "Hand Archer"]`): `SET /cardById/$CARD_ID/onDiscardActionList "discardOrShuffleIntoDeck"`.
  - *Double-Cross* (`databaseId == "09b3c96c-7510-5a35-b581-f325e8af9f5b"` or `sides.A.name == "Double-Cross" && sides.A.type == "Player Side Scheme"`): `SET /cardById/$CARD_ID/owner "$PLAYER_N"` and `DEFINE $DOUBLE_CROSS true`.
  - Linked *Double-Cross* treacheries (`databaseId` in `["e528bde5-4ba7-5d85-96a7-0901b510dd26", "39cdcf0a-c40d-5fde-a3f1-24d442c7115c", "84e424da-70c3-5e1d-b012-595e4c0fb27e"]` or `sides.A.type == "Treachery"` with `sides.A.name` in `["Backstab", "Misdirect", "Sabotage"]`): `SET /cardById/$CARD_ID/owner "$PLAYER_N"`.
- **`postLoadActionList` `$LOADED_PLAYER_DECK` block:**
  - Elektra identity (`$IDENTITY_CARD.databaseId == "d5a7ad10-4622-538d-ac74-2694d1a9fe74"` or `$IDENTITY_CARD.sides.$HERO_SIDE.name == "Elektra"`):
    - `SET /groupById/{{$PLAYER_N}}Deck2/label "Ninja Deck"` and `SET /groupById/{{$PLAYER_N}}Deck2/tableLabel "Ninja Deck"`.
    - `SET /groupById/{{$PLAYER_N}}Deck2/menuOptions` to `["LIST", {"label": "Shuffle top card into Encounter Deck", "actionList": [["SHUFFLE_TOP_N_CARDS", "$ACTIVE_GROUP_ID", "sharedEncounterDeck", 1]]}]`.
    - `LOAD_CARDS "Ninja (Supplementary)"`.
    - `DEFINE $PLAYER_N_DECK_2_NO_DISCARD true` (causing the existing `TOGGLE_PLAYER_DECK_2` check to display `playerNDeck2` with `$HAS_DISCARD = false`).
  - *Double-Cross* bundle: when `DEFINED($DOUBLE_CROSS)`, `LOAD_CARDS "Double-Cross [treachery bundle]"` and `DEFINE $DOUBLE_CROSS null`.
  - *Elektra's Sai* duplicate-art swap: filter cards in `{{$PLAYER_N}}Deck` with `sides.A.name == "Elektra's Sai"`; if `LENGTH >= 2` and `$SAIS.[0].sides.A.imageUrl == $SAIS.[1].sides.A.imageUrl`, update `$SAIS.[1]`'s `sides/A/imageUrl` to `"/official/63012A.jpg"` (and `databaseId` to `"ef9a355e-236a-58d8-ad00-36fbca63fc45"` if non-null) when copy 0 uses `63012B`, otherwise to `"/official/63012B.jpg"` (and `databaseId` to `"2e95845a-3926-5a94-960c-03125f239796"` if non-null).
- **`automation.cards` `Shift+A` abilities:**
  - `d5a7ad10-4622-538d-ac74-2694d1a9fe74` (`63001B` *Elektra Natchios*): `ability.B` → `SHUFFLE_TOP_N_CARDS("{{$PLAYER_N}}Deck2", "sharedEncounterDeck", 1)`
  - `2f12d9b2-647f-5804-95f4-c5805b700c53` (`63007` *Killer Blow*): `ability.A` → `SHUFFLE_TOP_N_CARDS("{{$PLAYER_N}}Deck2", "sharedEncounterDeck", 1)`
  - `b32d369a-475a-5d78-8313-4e116dc9fa40` (`63008` *Move Unseen*): `ability.A` → `SHUFFLE_TOP_N_CARDS("{{$PLAYER_N}}Deck2", "sharedEncounterDeck", 1)`
  - `b2ceed97-1730-594a-b427-f115ee7d5ec6` (`63009` *Sai Strike*): `ability.A` → counts in-play cards with `controller == $PLAYER_N && sides.A.name == "Elektra's Sai"` and calls `SHUFFLE_TOP_N_CARDS("{{$PLAYER_N}}Deck2", "sharedEncounterDeck", "$SAI_COUNT")`
  - `1b4c1bd9-4a65-5fc8-8e00-95acfd5ed370` (`63011` *White Tiger*): `ability.A` → `SHUFFLE_TOP_N_CARDS("{{$PLAYER_N}}Deck2", "sharedEncounterDeck", 1)`
  - `09b3c96c-7510-5a35-b581-f325e8af9f5b` (`63034` *Double-Cross*): `ability.A` → `["ACTION_LIST", "doubleCrossShuffleTreacheries"]`

### Internal Module Design (Non-Contract Blueprint)
- **`src/rules.rs`:** Extend `CardRules::uses()` with an additional regex matching `(?i)enters play with\s+(?<number>\d+)\s+(?:[a-zA-Z\s-]+?\s+)?counters?` so fixed integer counter clauses match while `2{i}` player-scaling expressions (no whitespace between `2` and `{i}`) do not match.
- **`src/dragncards/database.rs`:** Consolidate the single-sided lettered-ID bases (including `"63012"` for *Elektra's Sai*) into `SINGLE_SIDED_LETTERED_ID_BASES` with `is_single_sided_lettered_id()` shared by `uuid()` and `card_back()`.
- **`src/marvelcdb.rs`:** Normalize Pack `63` `12A`/`12B` positions to `"63012"` in `card_id()`.
- **`src/cli/decks.rs`:**
  - In `process_hero_deck`, count how many cards in the player card slice resolve to the same `marvelcdb_id`; when count `> 1` and `printing.set_number` is present (e.g., *Elektra's Sai* `12A` / `12B` sharing `"63012"`), use `printing.set_number.length()` (`1` each) instead of MarvelCDB's total `quantity` (`2`).
  - In `process_sets_by_packs`, map `NINJA_DECK_SET_ID` (`SetType::Supplementary`) to `"playerNDeck2"`.
  - Build `"Double-Cross [treachery bundle]"` (`63035`–`63037`, `loadGroupId: "playerNOutOfPlay"`) alongside `"Specialized Training [specialist bundle]"` and `"New Recruits [ally bundle]"`.
- **Derived Artifacts (`marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`):** Regenerated offline from updated Rust code and unchanged `fixtures/cerebro/` + `fixtures/marvelcdb.json`.

## 3. Invariants & Safety Constraints
- **INV-1 (Fixed enters-play counter parsing):** `CardRules::uses()` returns `Some(10)` for `63015` *Shang-Chi* (`"Shang-Chi enters play with 10 ring counters on him."`), preserves `Uses (N ... counters)` behavior (`63021` *Shuriken* `uses = 3`), and returns `None` for player-scaling `{i}` expressions such as `2{i} infamy counters` (*Criminal Enterprise* `02006A`, *State of Madness* `02006B`, *Holding Cell* `50105A`).
- **INV-2 (*Elektra's Sai* dual-art pipeline):** `63012A` and `63012B` resolve to distinct UUIDs (`ef9a355e-236a-58d8-ad00-36fbca63fc45` and `2e95845a-3926-5a94-960c-03125f239796`), `CardBack::Player`, distinct `image_url`s (`"/official/63012A.jpg"` and `"/official/63012B.jpg"`), and `marvelcdb_id = "63012"`; `Elektra (Hero)` in `json/preBuiltDecks.json` contains exactly `1× 63012A` and `1× 63012B`.
- **INV-3 (Ninja set, *Double-Cross* bundle & zero audit findings):** `Ninja (Supplementary)` in `json/preBuiltDecks.json` has 6 cards in `playerNDeck2` (`2×` each of `63002`–`63004`); `"Double-Cross [treachery bundle]"` has 3 cards in `playerNOutOfPlay` (`63035`–`63037`); `cargo run -- audit --offline --pack elektra --strict` exits `0` with 0 findings and zero changes to `fixtures/audit_overrides.toml` (and `tests/new_pack_audit_contract.rs::inv7_offline_corpus_iron_fist_clean` removes the obsolete pending-Elektra assertions while keeping Pack 64 verified clean).
- **INV-4 (Elektra Ninja Deck UI, seat tracking, `menuOptions` & Option A discard):** Loading Elektra auto-loads `"Ninja (Supplementary)"`, toggles `playerNDeck2` visible with `$HAS_DISCARD = false`, sets `label`/`tableLabel` to `"Ninja Deck"` and `menuOptions` to shuffle top 1 card into `sharedEncounterDeck`, stamps `owner = "$PLAYER_N"` and `onDiscardActionList = "elektraNinjaDiscardPrompt"` on all 6 Ninja cards, and `elektraNinjaDiscardChoice` moves back to `{{$OWNER}}Deck2` (shuffling and logging remaining count) or `sharedEncounterDiscard` when in play while leaving out-of-play discards untouched by `onDiscardActionList`.
- **INV-5 (Reusable `discardOrShuffleIntoDeck` hook):** `discardOrShuffleIntoDeck` in `json/actionLists.json` and `discardOrShuffleIntoDeckChoice` in `json/prompts.json` contain zero card, set, or UUID hardcoding, and `postLoadActionList` assigns `onDiscardActionList = "discardOrShuffleIntoDeck"` on `63029` *Aka*, `63032` *Hand Blademaster*, and `63033` *Hand Archer* without touching prior packs.
- **INV-6 (*Double-Cross* bundle auto-load & top-10 shuffle):** Loading a deck containing *Double-Cross* (`63034`) auto-loads `"Double-Cross [treachery bundle]"`; `discardVictoryChoice` Option 1 and `63034` `Shift+A` invoke `doubleCrossShuffleTreacheries`, which guards against a duplicate *Double-Cross* already in `sharedVictoryDisplay` and shuffles `63035`–`63037` via `SHUFFLE_TOP_X("sharedEncounterDeck", 10 + $MOVED_COUNT)` so `sharedEncounterDeck` is never emptied and `encounterDeckEmptied` cannot falsely trigger.
- **INV-7 (*Elektra's Sai* import duplicate-art swap):** `postLoadActionList` detects `>= 2` copies of `"Elektra's Sai"` in `{{$PLAYER_N}}Deck` sharing the same `imageUrl` (covering MarvelCDB URL and `mc4db` imports) and swaps the second copy to the alternate art/UUID (`63012A` ↔ `63012B`).
- **INV-8 (`Shift+A` card abilities):** `json/automation.json` registers `Shift+A` abilities for `63001B` (side `B`), `63007`, `63008`, `63009` (counting controlled in-play *Elektra's Sai*), `63011` (all reusing `SHUFFLE_TOP_N_CARDS`), and `63034` (`doubleCrossShuffleTreacheries`).
- **INV-9 (JSON & DragnLang safety):** All modified JSON files parse cleanly (`python3 -m json.tool`), contain zero nested dotted variable paths inside `{{...}}` interpolations, and every referenced prompt, function, and actionList name exists in `json/`.

## 4. Verification Targets
- **Contract Test Target:** `tests/elektra_contract.rs` (against `src/lib.rs`) covering `INV-1` through `INV-9`, plus `tests/new_pack_audit_contract.rs` (`inv7_offline_corpus_iron_fist_clean`, amended for `004-new-pack-audit` to remove obsolete pending-Elektra assertions).
- **Verification Commands:**
  - `cargo test` (`BypassSandbox: true` if `~/.cargo/registry/src/` is read-only in sandbox)
  - `cargo run -- database --offline && cargo run -- decks --offline`
  - `cargo run -- audit --offline --pack elektra --strict`
  - `python3 -m json.tool` over `json/*.json`
  - `/var/home/hone/Projects/agents/dev-skills/plugins/gwen/bin/gwen verify-skills AGENTS.md docs/`
