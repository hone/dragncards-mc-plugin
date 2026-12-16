---
status: idea
updated: 2026-12-15
---

# RFC: Elektra Hero Pack (`002-elektra`)

## 1. Problem Statement
The *Elektra* hero pack (Pack `63`, `a18f099a-e57b-464f-9e6b-ded97671cea7`, MarvelCDB `63001a`–`63039`) introduces three mechanics that go beyond standard hero pack ingestion:

1. **Ninja Deck (`Ninja`, Supplementary Set `9c9ca42f-200f-4af8-8fb1-64c3c502a421`):** 6 facedown encounter treacheries (2× *Ninja Stars* `63002`, 2× *Ninja Strike* `63003`, 2× *Ninja Vanish* `63004`) that shuffle into the encounter deck when triggered, and—when discarded *from play*—either shuffle back into the Ninja deck or go to the encounter discard pile if their trigger wasn't satisfied. Importantly, `sharedEncounterDeck.onCardEnter` in `json/groups.json` overwrites `deckGroupId` and `discardGroupId` to `sharedEncounterDeck` / `sharedEncounterDiscard`, stripping the card's link back to Elektra's `playerNDeck2`.
2. ***Double-Cross* (`63034`, Justice Player Side Scheme, `Victory 0`) + Linked Treacheries (`63035` *Backstab*, `63036` *Misdirect*, `63037` *Sabotage*):** When *Double-Cross* is defeated into the Victory Display (and no copy is already there), its 3 set-aside Justice treacheries shuffle into the **top 10 cards** of the encounter deck (or the whole deck if fewer than 10 cards remain).
3. ***Elektra's Sai* (`63012A` / `63012B`) dual artwork:** Cerebro models *Elektra's Sai* as a single `Card` (`Id: "63012A"`) with two `UniqueArt: true` printings (`63012A`/`12A`/`#12` and `63012B`/`12B`/`#13`), while MarvelCDB lists a single `"63012"` entry with `quantity: 2`. Without special handling, `database::uuid()` collides both printings on the same UUID, `database::card_back()` misclassifies `63012A` as `CardBack::MultiSided`, and `marvelcdb::card_id()` misses `"63012"`.

## 2. Goals & Non-Goals
### Goals
- Support Elektra (`c777ddd4-f43e-41f7-acfb-45f4c99c85ff`), Elektra Nemesis (`505cc4e9-f51e-4893-8eff-eb13a0126ae4`), and Ninja (`9c9ca42f-200f-4af8-8fb1-64c3c502a421`) in `preBuiltDecks.json`, `deckMenu.json`, and `mc4db` (`Ctrl+K`) imports.
- Load the 6-card Ninja deck into `playerNDeck2`, track Elektra's seat across zone moves, log remaining Ninja deck card counts whenever cards leave or re-enter it, and implement **Option A** (in-play discard popup: *Shuffle into Ninja Deck* vs *Discard to Encounter Discard*) using the generic `onDiscardActionList` card property primitive introduced in `003-shadowland`.
- Reuse the `SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)` DragnLang helper introduced in `003-shadowland` (`json/functions.json`), and add `Shift+A` abilities for Elektra's Ninja-deck cards (`63001B`, `63007`, `63008`, `63009`, `63011`) plus a `playerNDeck2` group menu action.
- Auto-load *Double-Cross*'s 3 linked treacheries (`63035`–`63037`) into `playerNOutOfPlay` via a bundle and shuffle them into the top 10 cards of `sharedEncounterDeck` when *Double-Cross* enters `sharedVictoryDisplay` for the first time.
- Preserve **both** *Elektra's Sai* artworks (`63012A` and `63012B`) in both pre-built decks and `mc4db` imports.

### Non-Goals
- *Shadowland* scenario pack mechanics (`003-shadowland`) or automated pack auditing (`004-new-pack-audit`).
- Reworking Daredevil's Sense Deck (`90b13a05-...`) or Doctor Strange's Invocation Deck.

## 3. Proposal
1. **Ninja Deck (`playerNDeck2`) & Seat Tracking:**
   - Map `NINJA_DECK_SET_ID` (`9c9ca42f-200f-4af8-8fb1-64c3c502a421`) to `playerNDeck2` in `src/cli/decks.rs`, and auto-load `"Ninja (Supplementary)"` in `json/automation.json` when Elektra (`63001A`/`63001B`) is detected (covering both pre-built decks and `mc4db` imports).
   - Record Elektra's player seat (`$ELEKTRA_PLAYER` or card `owner` / game property) on load so that even after `sharedEncounterDeck.onCardEnter` overwrites `deckGroupId` / `discardGroupId`, any card with `sides.A.set == "Ninja"` still knows which `playerNDeck2` belongs to Elektra.
   - Add a `menuOptions` entry on Elektra's `playerNDeck2` (or `groupMenu`) to shuffle the top card of the Ninja deck into `sharedEncounterDeck` for players who prefer clicking over `Shift+A`.
2. **Reuse `SHUFFLE_TOP_N_CARDS` Helper & `Shift+A` Abilities:**
   - Call `SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)` (added in `003-shadowland` under `json/functions.json`) to move up to `$COUNT` top cards from source to destination, shuffle the destination, and log the action plus remaining source card count.
   - Wire `Shift+A` abilities on:
     - `63001B` (*Elektra Natchios*): shuffle top 1 from Ninja deck into `sharedEncounterDeck`.
     - `63007` (*Killer Blow*), `63008` (*Move Unseen*): shuffle top 1 from Ninja deck into `sharedEncounterDeck`.
     - `63009` (*Sai Strike*): count *Elektra's Sai* in play controlled by `$PLAYER_N` and shuffle that many from Ninja deck into `sharedEncounterDeck`.
     - `63011` (*White Tiger*): shuffle top 1 from Ninja deck into `sharedEncounterDeck`.
3. **Option A In-Play Ninja Discard Prompt (reusing `onDiscardActionList`):**
   - Reuse the generic `onDiscardActionList` card property (`json/cardProperties.json` + generic `DISCARD_CARD` dispatch introduced in `003-shadowland`) by assigning `onDiscardActionList = "elektraNinjaDiscardPrompt"` on all 6 Ninja cards (`sides.A.set == "Ninja"`) at load time, avoiding any Ninja-specific branch inside `DISCARD_CARD`:
     - When **in play**, `DISCARD_CARD` dispatches to `elektraNinjaDiscardPrompt` (`ninjaDiscardChoice` in `json/prompts.json`) offering:
       1. *Shuffle into Ninja Deck* (reset rotation/tokens, move to `{{$ELEKTRA_PLAYER}}Deck2`, shuffle, and log remaining card count in Ninja deck).
       2. *Discard to Encounter Discard* (move to `sharedEncounterDiscard` and log).
     - When **not in play** (e.g., boost card or milled), `DISCARD_CARD` skips `onDiscardActionList` and discards directly to `sharedEncounterDiscard` with no popup.
4. ***Double-Cross* (`63034`) + Linked Treacheries (`63035`–`63037`):**
   - Build a `"Double-Cross [treachery bundle]"` in `src/cli/decks.rs` (`63035` *Backstab*, `63036` *Misdirect*, `63037` *Sabotage* in `playerNOutOfPlay`; their `Treachery` type already produces `CardBack::Encounter`).
   - Auto-load that bundle in `json/automation.json` whenever `63034` is detected in a loaded player deck (matching *Specialized Training* and *New Recruits*).
   - In `discardVictoryChoice` (`json/prompts.json`) when placing `63034` into `sharedVictoryDisplay` (plus a `Shift+A` fallback on `63034`), check whether another copy of `63034` is already in `sharedVictoryDisplay`; if not, take the top `min(10, len(sharedEncounterDeck))` cards + the 3 set-aside treacheries, shuffle them together, and place them back on top of `sharedEncounterDeck`.
5. ***Elektra's Sai* (`63012A` & `63012B`) Dual Artwork:**
   - Add `ELEKTRAS_SAI_ID_BASE = "63012"` to `src/dragncards/database.rs` (`uuid()` and `card_back()`) so `63012A` and `63012B` receive distinct `database_id`s, `CardBack::Player`, and `/official/63012A.jpg` + `/official/63012B.jpg`.
   - Update `src/marvelcdb.rs` (`card_id`) / `src/cli/decks.rs` so `12A` and `12B` each load quantity `1` in pre-built decks, and update `mc4db` import (`importMc4dbDeck` in `json/actionLists.json` or a bundled/UUID convention) so importing `"63012"` qty `2` splits into `1× 63012A` + `1× 63012B`.

### Verification Strategy
- **Rust tests (`cargo test`):** Verify `63012A` and `63012B` have distinct `database_id`s, `CardBack::Player`, and distinct `image_url`s; verify `Elektra (Hero)` pre-built deck includes both `63012A` and `63012B` (qty 1 each); verify `Ninja (Supplementary)` has 6 cards in `playerNDeck2` and `Double-Cross [treachery bundle]` has 3 cards in `playerNOutOfPlay`.
- **JSON & cross-reference checks:** `make lint` / `python3 -m json.tool` across `json/*.json`, verify every prompt/function/actionList referenced in `automation.json` and `prompts.json` exists, and inspect `Double-Cross` / `Ninja` / `Elektra's Sai` rules in `json/preBuiltDecks.json` and `marvelcdb.tsv`.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Ninja discard: always auto-shuffle vs Option A (prompt when `inPlay`) | Auto-shuffle saves a click when triggered properly, but mis-routes when condition wasn't met | **Selected (Option A):** Prompt only when `$DISCARD_CARD.inPlay` is true |
| `playerNDeck2` UI visibility: visible without discard (`$HAS_DISCARD = false`) vs hidden | Visible takes 10% of the bottom hand bar, but gives players a clickable/right-clickable pile + native `(N)` count badge if they don't use `Shift+A` | **Open Question** (to finalize in Stage 1 of `002`) |
| Reuse `SHUFFLE_TOP_N_CARDS` vs Elektra-only shuffle | Generic `(source, dest, count)` helper added in `003-shadowland` directly covers Elektra's Ninja-deck triggers | **Selected:** Reuse `SHUFFLE_TOP_N_CARDS` |

## 5. Open Questions & Risks
- **Open Question 1 (`playerNDeck2` UI visibility):** Confirm whether to show `playerNDeck2` without discard (`$HAS_DISCARD = false`, showing native `(N)` count + right-click `menuOptions`) or keep `playerNDeck2` hidden and rely purely on chat count logs + `Shift+A` / `pluginMenu`.
- **Open Question 2 (`mc4db` dual-art split for `"63012"`):** Decide whether `importMc4dbDeck` handles `"63012"` qty `2` directly in DragnLang (`actionLists.json`) or via a special mapping when building player decks.
- **Risk:** `sharedEncounterDeck.onCardEnter` overwrites `deckGroupId` and `discardGroupId` on Ninja cards; mitigated by keying Ninja discard logic on `sides.A.set == "Ninja"` and storing Elektra's player seat explicitly.
- **Risk:** *Double-Cross* top-10 shuffle when `sharedEncounterDeck` has `< 10` cards; mitigated by clamping `min(10, length(sharedEncounterDeck))` (or moving `sharedEncounterDeck` cards out/in cleanly without triggering `encounterDeckEmptied` falsely if all cards are temporarily moved!). *Important implementation note:* temporarily moving all encounter deck cards out could trigger `encounter2`/encounter deck empty listeners if not ordered carefully—move/interleave or check `<= 10` carefully in Stage 2.
