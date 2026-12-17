---
status: done
updated: 2026-12-16
amends: [004-new-pack-audit]
---

# RFC: Elektra Hero Pack (`002-elektra`)

## 1. Problem Statement
The *Elektra* hero pack (Pack `63`, `a18f099a-e57b-464f-9e6b-ded97671cea7`, MarvelCDB `63001a`–`63039`) surfaces 10 real findings under `dragncards-mc audit --offline --pack elektra --cards` (4 `lettered-id-card-back`, 2 `marvelcdb-parity`, 4 `linked-or-special-set`; 0 overrides needed in `fixtures/audit_overrides.toml`) plus two rule/hook gaps identified during pack intake:

1. **Ninja Deck (`Ninja`, Supplementary Set `9c9ca42f-200f-4af8-8fb1-64c3c502a421`):** 6 facedown encounter treacheries (2× *Ninja Stars* `63002`, 2× *Ninja Strike* `63003`, 2× *Ninja Vanish* `63004`) that shuffle into the encounter deck when triggered, and—when discarded *from play*—either shuffle back into the Ninja deck or go to the encounter discard pile if their trigger wasn't satisfied. Importantly, `sharedEncounterDeck.onCardEnter` in `json/groups.json` overwrites `deckGroupId` and `discardGroupId` to `sharedEncounterDeck` / `sharedEncounterDiscard`, stripping the card's link back to Elektra's `playerNDeck2`.
2. ***Double-Cross* (`63034`, Justice Player Side Scheme, `Victory 0`) + Linked Treacheries (`63035` *Backstab*, `63036` *Misdirect*, `63037` *Sabotage*):** When *Double-Cross* is defeated into the Victory Display (and no copy is already there), its 3 set-aside Justice treacheries shuffle into the **top 10 cards** of the encounter deck (or the whole deck if fewer than 10 cards remain).
3. ***Elektra's Sai* (`63012A` / `63012B`) dual artwork:** Cerebro models *Elektra's Sai* as a single `Card` (`Id: "63012A"`) with two `UniqueArt: true` printings (`63012A`/`12A`/`#12` and `63012B`/`12B`/`#13`), while MarvelCDB lists a single `"63012"` entry with `quantity: 2` and DragnCards' frontend `loadMarvelCdb` (`useImportViaUrl.js`) maps `marvelcdbId -> databaseId` 1:1. Without special handling, `database::uuid()` collides both printings on the same UUID, `database::card_back()` misclassifies `63012A` as `CardBack::MultiSided`, `marvelcdb::card_id()` misses `"63012"`, `process_hero_deck` multiplies each printing by `quantity: 2`, and imports spawn two identical artworks.
4. **Enters-play counters (`63015` *Shang-Chi*):** `"Shang-Chi enters play with 10 ring counters on him."` is missed by `src/rules.rs::uses()`, which currently only matches `Uses (N ... counters)` phrasing (affecting *Shang-Chi* plus ~21 older official cards using fixed `"enters play with N ... counters"` text).
5. **Elektra Nemesis shuffle-on-defeat minions (`63029` *Aka*, `63032` *Hand Blademaster*, `63033` *Hand Archer*):** All three share `"When Defeated: Shuffle this card into the encounter deck."`, motivating a reusable `discardOrShuffleIntoDeck` `onDiscardActionList` hook rather than one-off card logic.

## 2. Goals & Non-Goals
### Goals
- Ingest Elektra (`c777ddd4-f43e-41f7-acfb-45f4c99c85ff`), Elektra Nemesis (`505cc4e9-f51e-4893-8eff-eb13a0126ae4`), and Ninja (`9c9ca42f-200f-4af8-8fb1-64c3c502a421`) cleanly across `marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`, MarvelCDB URL imports, and `mc4db` (`Ctrl+K`) imports, with `cargo run -- audit --offline --pack elektra --strict` reporting 0 findings.
- Load `Ninja (Supplementary)` (6 cards) into `playerNDeck2` visible with `$HAS_DISCARD = false` (matching Daredevil's Sense Deck), explicitly record Elektra's player seat across zone moves, log remaining Ninja deck card counts whenever cards leave or re-enter it, implement **Option A** (in-play discard popup `elektraNinjaDiscardPrompt`: *Shuffle into Ninja Deck* vs *Discard to Encounter Discard*) using `onDiscardActionList`, add `Shift+A` abilities reusing `SHUFFLE_TOP_N_CARDS` on `63001B`, `63007`, `63008`, `63009`, and `63011`, and expose a `playerNDeck2` menu/click action if supported cleanly.
- Build `"Double-Cross [treachery bundle]"` (`63035`–`63037` in `playerNOutOfPlay`), auto-load it when `63034` is detected in a loaded player deck, and trigger the top-10 encounter deck shuffle in `discardVictoryChoice` (`json/prompts.json`) when placing `63034` into `sharedVictoryDisplay` for the first time (guarded against falsely firing `encounterDeckEmptied` when `< 10` cards) plus a `Shift+A` fallback on `63034`.
- Preserve **both** *Elektra's Sai* artworks (`63012A` and `63012B`) with distinct `database_id`s, `CardBack::Player`, and `/official/63012A.jpg` + `/official/63012B.jpg` in pre-built decks (`1×` each) and via a `postLoadActionList` duplicate-art swap covering MarvelCDB URL and `mc4db` imports.
- Extend `src/rules.rs::uses()` to parse fixed `"enters play with N ... counters"` text (requiring whitespace after the integer so player-scaling `{i}` expressions like `2{i} infamy counters` are excluded), giving `63015` *Shang-Chi* `uses = 10` (and fixing ~21 older official cards).
- Add a reusable generic `discardOrShuffleIntoDeck` `onDiscardActionList` + prompt (*Shuffle into Deck* via `$DISCARD_CARD.deckGroupId` vs *Discard Pile* via `$DISCARD_CARD.discardGroupId`) and assign it on load to `63029` *Aka*, `63032` *Hand Blademaster*, and `63033` *Hand Archer*.
- Regenerate derived artifacts (`marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`).

### Non-Goals
- Combined Shadowland + Iron Fist + Elektra release note in `json/announcements.json` (handled after `002-elektra` completes).
- Retroactively attaching `discardOrShuffleIntoDeck` to prior packs' minions (*Crane Daughter*, *Machete*, *Kirigi*, etc.).
- Reworking Daredevil's Sense Deck (`90b13a05-...`), Doctor Strange's Invocation Deck, or `005-dragnlang-lint`.
- Automating the remaining Pack #63 cards explicitly reviewed and left manual on the tabletop:
  - **Elektra Hero & Obligation:** `63001A` *Elektra* (*Villainous* / *Killer Instinct* cancel), `63005` *Daredevil*, `63006` *Acrobatic Prowess*, `63010` *Resurrection Altar*, `63012A`/`63012B` *Elektra's Sai* (action text), `63013` *History with the Hand* (form-change discard; `+1/+1` hand size already parsed), `63014` *Stealth Mastery*, `63028` *Conditioned by the Hand*.
  - **Elektra Nemesis:** `63030` *The Fist Fits in the Hand* (`hazard=1` already parsed), `63031` *Hand Katana*.
  - **Aspect & Basic:** `63015` *Shang-Chi* (action text), `63016` *Black Cat*, `63017` *Combo Move*, `63018` *Chain Reaction*, `63019` *Nerve Strike*, `63020` *Flow of Battle*, `63021` *Shuriken* (action text; `uses=3` already parsed), `63022` *Stone*, `63023` *Hunting Shadows* (interactive top-8 search), `63024`–`63027` reprints (*Energy*, *Genius*, *Strength*, *Dance with the Devil*), `63038` *Moondragon*, `63039` *Moon Knight*.

## 3. Proposal

### Pack #63 4-Bucket Automation Triage (All 39 Printings)

| Bucket | Scope & Cards | Where It Lands |
| :--- | :--- | :--- |
| **1. Pipeline / Data Must-Haves** | • `63012A` / `63012B` *Elektra's Sai* (`ELEKTRAS_SAI_ID_BASE = "63012"`, `CardBack::Player`, `"63012"` MarvelCDB ID, `1×` each in pre-built hero deck)<br>• `Ninja (Supplementary)` (`9c9ca42f-200f-4af8-8fb1-64c3c502a421`: 2× `63002`, 2× `63003`, 2× `63004`) mapped to `playerNDeck2`<br>• `"Double-Cross [treachery bundle]"` (`63035` *Backstab*, `63036` *Misdirect*, `63037` *Sabotage*) in `playerNOutOfPlay`<br>• `63015` *Shang-Chi* fixed `"enters play with 10 ring counters"` → `uses = 10` (excluding `{i}` scaling expressions) | `src/dragncards/database.rs`, `src/marvelcdb.rs`, `src/cli/decks.rs`, `src/rules.rs` |
| **2. Setup & Lifecycle Triggers** | • Elektra (`63001A`/`63001B`) load: auto-load `"Ninja (Supplementary)"`, toggle `playerNDeck2` visible (`$HAS_DISCARD = false`), record Elektra's player seat, assign `onDiscardActionList = "elektraNinjaDiscardPrompt"` on all 6 Ninja cards<br>• Ninja cards (`63002`–`63004`): Option A in-play discard prompt (*Shuffle into Ninja Deck* w/ count log vs *Discard to Encounter Discard*); out-of-play discards route straight to `sharedEncounterDiscard`<br>• *Double-Cross* (`63034`): auto-load `"Double-Cross [treachery bundle]"`; on first move into `sharedVictoryDisplay` via `discardVictoryChoice`, shuffle `63035`–`63037` into top `min(10, len)` of `sharedEncounterDeck` without triggering `encounterDeckEmptied`<br>• *Elektra's Sai* (`63012A`/`63012B`): `postLoadActionList` swaps 2nd duplicate copy to alternate art for MarvelCDB URL / `mc4db` imports<br>• Elektra Nemesis (`63029` *Aka*, `63032` *Hand Blademaster*, `63033` *Hand Archer*): reusable `discardOrShuffleIntoDeck` `onDiscardActionList` + prompt (*Shuffle into Deck* vs *Discard Pile*) | `json/automation.json`, `json/prompts.json`, `json/actionLists.json` |
| **3. Ergonomic `Shift+A` Candidates** | • `63001B` *Elektra Natchios*, `63007` *Killer Blow*, `63008` *Move Unseen*, `63011` *White Tiger*: shuffle top 1 Ninja card into `sharedEncounterDeck` via `SHUFFLE_TOP_N_CARDS`<br>• `63009` *Sai Strike*: count *Elektra's Sai* in play controlled by `$PLAYER_N` and shuffle that many Ninja cards into `sharedEncounterDeck`<br>• `63034` *Double-Cross*: `Shift+A` fallback for the top-10 shuffle<br>• `playerNDeck2` menu/click action (if supported cleanly) to shuffle top 1 Ninja card into `sharedEncounterDeck` | `json/automation.json` (`automation.cards.<uuid>.ability.A`), `json/groupMenu.json` (if applicable) |
| **4. Reviewed — Leave Manual** | All remaining Pack #63 cards listed under *Non-Goals* (`63001A`, `63005`, `63006`, `63010`, `63012A`/`B` action text, `63013` form-change discard, `63014`, `63015` action text, `63016`–`63028`, `63030`, `63031`, `63038`, `63039`) | `rfc.md` *Non-Goals* |

### Architecture & Component Flow
1. **Ninja Deck (`playerNDeck2`), Seat Tracking & `Shift+A`:**
   - Map `NINJA_DECK_SET_ID` (`9c9ca42f-200f-4af8-8fb1-64c3c502a421`) to `playerNDeck2` in `src/cli/decks.rs`, and auto-load `"Ninja (Supplementary)"` in `json/automation.json` when Elektra (`63001A`/`63001B`) is detected (covering pre-built decks, MarvelCDB URL imports, and `mc4db` imports), calling `TOGGLE_PLAYER_DECK_2($PLAYER_N, true, false)` so `playerNDeck2` is visible without `playerNDiscard2`.
   - Record Elektra's player seat explicitly on load so that even after `sharedEncounterDeck.onCardEnter` overwrites `deckGroupId` / `discardGroupId`, any Ninja card (`sides.A.set == "Ninja"`) still resolves Elektra's `playerNDeck2`.
   - Reuse `SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)` (`json/functions.json`) for `Shift+A` abilities on `63001B`, `63007`, `63008`, `63009` (counting controlled *Elektra's Sai*), and `63011`, plus a `playerNDeck2` menu option if supported cleanly.
   - Assign `onDiscardActionList = "elektraNinjaDiscardPrompt"` on all 6 Ninja cards at load time: when `inPlay` is true, `DISCARD_CARD` opens `ninjaDiscardChoice` (*Shuffle into Ninja Deck* resetting rotation/tokens, moving to `{{$ELEKTRA_PLAYER}}Deck2`, shuffling, and logging remaining count vs *Discard to Encounter Discard*); when `inPlay` is false, `DISCARD_CARD` discards straight to `sharedEncounterDiscard`.
2. **Reusable Nemesis Shuffle-on-Defeat Hook (`discardOrShuffleIntoDeck`):**
   - Add a generic `discardOrShuffleIntoDeck` action list in `json/actionLists.json` paired with a prompt in `json/prompts.json` (*Shuffle into Deck* using `$DISCARD_CARD.deckGroupId` vs *Discard Pile* using `$DISCARD_CARD.discardGroupId`, clearing rotation/tokens and logging).
   - Assign `onDiscardActionList = "discardOrShuffleIntoDeck"` at load time to `63029` *Aka*, `63032` *Hand Blademaster*, and `63033` *Hand Archer*.
3. ***Double-Cross* (`63034`) + Linked Treacheries (`63035`–`63037`):**
   - Build `"Double-Cross [treachery bundle]"` in `src/cli/decks.rs` (`63035`–`63037` in `playerNOutOfPlay`) and auto-load it in `json/automation.json` when `63034` is detected in a loaded player deck.
   - In `discardVictoryChoice` (`json/prompts.json`) when placing `63034` into `sharedVictoryDisplay` (plus a `Shift+A` fallback on `63034`), check whether another copy of `63034` is already in `sharedVictoryDisplay`; if not, shuffle `63035`–`63037` into the top `min(10, len(sharedEncounterDeck))` cards without letting `sharedEncounterDeck.stackIds` become empty mid-operation.
4. ***Elektra's Sai* (`63012A` & `63012B`) Dual Artwork:**
   - Add `ELEKTRAS_SAI_ID_BASE = "63012"` to `src/dragncards/database.rs` (`uuid()` and `card_back()`) so `63012A` and `63012B` receive distinct `database_id`s, `CardBack::Player`, and `/official/63012A.jpg` + `/official/63012B.jpg`.
   - Update `src/marvelcdb.rs` (`card_id`) so pack `"63"` positions `"12A"` / `"12B"` map to `"63012"`, and update `src/cli/decks.rs` (`process_hero_deck`) so `63012A` and `63012B` each load quantity `1` instead of `2`.
   - In `json/automation.json` `postLoadActionList`, detect duplicate *Elektra's Sai* copies on player deck load (covering MarvelCDB URL and `mc4db` imports) and swap the second copy to the alternate printing (`databaseId` / `imageUrl`).
5. **Enters-Play Fixed Counters (`src/rules.rs`):**
   - Extend `CardRules::uses()` to match fixed `"enters play with <N> <words> counter(s)"` phrasing (requiring whitespace after `<N>` to exclude player-scaling `{i}` expressions), giving `63015` *Shang-Chi* `uses = 10`.
6. **Derived Artifacts:**
   - Regenerate `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json` via `cargo run -- database --offline` and `cargo run -- decks --offline`.

### Verification Strategy
- **Rust unit & contract tests (`cargo test`):** Verify `63012A`/`63012B` distinct `database_id`s, `CardBack::Player`, `image_url`s, and `"63012"` MarvelCDB ID; verify `Elektra (Hero)` has `1× 63012A` + `1× 63012B`, `Ninja (Supplementary)` has 6 cards in `playerNDeck2`, and `"Double-Cross [treachery bundle]"` has 3 cards in `playerNOutOfPlay`; verify `rules.rs::uses()` parses `63015` *Shang-Chi* (`uses = 10`) while rejecting `2{i}` scaling expressions.
- **Pack audit (`cargo run -- audit --offline --pack elektra --strict`):** Confirm 0 un-overridden findings after regenerating `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json`.
- **JSON & DragnLang cross-reference checks:** Validate JSON syntax across `json/*.json`, verify every prompt, function, and actionList referenced in `automation.json`, `prompts.json`, and `actionLists.json` resolves cleanly, and verify no nested dotted object paths appear inside `{{...}}` interpolations.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Ninja discard: always auto-shuffle vs Option A (prompt when `inPlay`) | Auto-shuffle saves a click when triggered properly, but mis-routes when condition wasn't met | **Selected (Option A):** Prompt only when `$DISCARD_CARD.inPlay` is true |
| `playerNDeck2` UI visibility: visible with `$HAS_DISCARD = false` vs hidden | Visible takes 10% of the bottom hand bar, but gives players a clickable pile + native `(N)` count badge matching Daredevil's Sense Deck | **Selected:** Visible with `$HAS_DISCARD = false` |
| Reuse `SHUFFLE_TOP_N_CARDS` vs Elektra-only shuffle | Generic `(source, dest, count)` helper added in `003-shadowland` directly covers Elektra's Ninja-deck triggers | **Selected:** Reuse `SHUFFLE_TOP_N_CARDS` |
| *Elektra's Sai* imports: split only in `mc4db` vs `postLoadActionList` duplicate swap | `loadMarvelCdb` in DragnCards frontend (`useImportViaUrl.js`) maps `marvelcdbId -> databaseId` 1:1; `postLoadActionList` covers both MarvelCDB URL and `mc4db` imports | **Selected:** `postLoadActionList` duplicate swap |
| Hand nemesis minions (`63029`, `63032`, `63033`): leave manual vs reusable `discardOrShuffleIntoDeck` | Reusable generic `onDiscardActionList` + prompt keeps the 3 Hand minions ergonomic and establishes a clean primitive for future cards without touching prior packs | **Selected:** Add reusable `discardOrShuffleIntoDeck` hook |
| `63015` *Shang-Chi* enters-play counters: defer vs extend `rules.rs::uses()` here | Requiring whitespace after digits safely handles `"enters play with N ... counters"` for *Shang-Chi* (~21 cards total) while excluding `2{i}` scaling cards | **Selected:** Extend `rules.rs::uses()` in `002-elektra` |

## 5. Open Questions & Risks
- **Open Questions:** None blocking — all Stage 1 decisions resolved; ready for Stage 1 gate confirmation (`c/d?`) → `status: spec`.
- **Risks & Mitigations:**
  - `sharedEncounterDeck.onCardEnter` overwrites `deckGroupId` and `discardGroupId` on Ninja cards → mitigated by keying Ninja discard logic on `sides.A.set == "Ninja"` and storing Elektra's player seat explicitly.
  - *Double-Cross* top-10 shuffle when `sharedEncounterDeck` has `< 10` cards could falsely trigger `encounterDeckEmptied` if `sharedEncounterDeck.stackIds` temporarily hits length `0` while `sharedEncounterDiscard` is non-empty → mitigated in Stage 2 by shuffling in place when `<= 10` (moving the 3 treacheries directly into `sharedEncounterDeck` and shuffling) and only extracting the top 10 when `> 10` (keeping `> 0` cards in `sharedEncounterDeck` at all times).
  - `rules.rs::uses()` mis-parsing player-scaling `2{i}` counters (*Criminal Enterprise*, *State of Madness*, *Holding Cell*) → mitigated by requiring whitespace after the integer (`\d+\s+`) and adding explicit negative unit tests.
