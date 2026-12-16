# System Specification: Shadowland Scenario Pack (`003-shadowland`)

## 1. File Path Manifest
### Create
- `fixtures/post_load_action_list/5192debf-5c1a-4c4a-b40a-219333fb1747.json` (*Shadows in the Night* setup hook)
- `fixtures/post_load_action_list/e9e0bd46-428d-4599-835e-2e3b148df684.json` (*Shadow Labyrinth* setup hook)
- `fixtures/post_load_action_list/39366d43-85ca-4209-af92-b2d308fba546.json` (*Heart of Shadow* setup hook)
- `src/lib.rs` (thin library root exposing crate modules for integration tests)
- `tests/shadowland_contract.rs` (Stage 3 contract tests; locked read-only during Stage 4)

### Modify
- `src/main.rs` (delegate to `dragncards_mc::cli`)
- `src/cerebro.rs` (`SetType::Special` serde + `Display`)
- `src/cli/decks.rs` (`SetType::Special` deck building + menu omission + `has_villain_or_leader` inspecting `set.requires`)
- `json/cardProperties.json` (`onDiscardActionList` string property, default `null`)
- `json/functions.json` (`SET_VILLAIN_HEALTH`, `SHUFFLE_TOP_N_CARDS`, `SHADOWLAND_SELECT_DARK_PROTEGE`, `DISCARD_CARD`)
- `json/prompts.json` (`shadowlandDarkProtegePrompt`)
- `json/actionLists.json` (`shadowlandPrepareDarkProtege`, `shadowsInTheNightSetHealth`, `shadowsInTheNightRevealVillain`, `shadowsInTheNightFlipVillain`, `shadowLabyrinthRevealProtege`)
- `json/automation.json` (`$VILLAIN_CARD` reset + Expert single-sided `stage == "A"` guard + `cards` entries for `65001`, `65002`, `65039`, `65041`, `65045`)
- `json/announcements.json` (Shadowland release note)
- `docs/SCENARIO_TRACKER.md` (Shadowland wave checklist)
- `marvelcdb.tsv` (regenerated via `cargo run -- database --offline`)
- `json/preBuiltDecks.json` (regenerated via `cargo run -- decks --offline`)
- `json/deckMenu.json` (regenerated via `cargo run -- decks --offline`)

## 2. Public Contract & Internal Design

### Public Interfaces (Contract)
- **Seam & Dependency Discipline:** `dragncards-mc` exposes its modules via a thin library root (`src/lib.rs`) paired with the CLI entrypoint (`src/main.rs`) and zero new external dependencies. Existing `cerebro::get_sets(Some(true))` and `cli::decks::execute` seams already expose deserialization and offline deck/menu generation without gratuitous adapter traits (Deletion Test passed). Cross-cutting DragnLang interfaces in `json/` expose stable named functions, prompts, action lists, and card automation hooks consumed by scenario `postLoadActionList` scripts.

#### A. Rust Ingestion Contract (`src/cerebro.rs`)
```rust
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Hash)]
pub enum SetType {
    #[serde(rename = "Campaign Set")]
    Campaign,
    #[serde(rename = "Hero Set")]
    Hero,
    #[serde(rename = "Leader Set")]
    Leader,
    #[serde(rename = "Modular Set")]
    Modular,
    #[serde(rename = "Nemesis Set")]
    Nemesis,
    #[serde(rename = "Special Set")]
    Special,
    #[serde(rename = "Supplementary Set")]
    Supplementary,
    #[serde(rename = "Villain Set")]
    Villain,
}

impl fmt::Display for SetType {
    /// Formats `SetType::Special` as `"Special"`, matching `"<Set Name> (Special)"` deck labels.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        todo!()
    }
}
```

#### B. DragnLang Functions (`json/functions.json`)
- **`SET_VILLAIN_HEALTH($CARD_ID, {$INCREASE_HIT_POINTS: 0})`**
  - Reads `$CARD.currentFace.hitPointsFixed` and `$CARD.currentFace.hitPointsScaling` (instead of hardcoded `$CARD.sides.A.*`), multiplies scaling HP by `$GAME.numPlayers`, adds `$INCREASE_HIT_POINTS` when `> 0`, logs `"Set villain hit points to {{$HIT_POINTS}}."`, and sets `/villainHitPoints`.
- **`SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)`**
  - Moves `min($COUNT, LENGTH($GAME.groupById.$SOURCE_GROUP_ID.stackIds))` top cards from `$SOURCE_GROUP_ID` to `$DEST_GROUP_ID`, shuffles `$DEST_GROUP_ID`, and logs the count moved plus remaining card count in `$SOURCE_GROUP_ID`. No-ops with a clear log if `$SOURCE_GROUP_ID` is empty or `$COUNT <= 0`.
- **`SHADOWLAND_SELECT_DARK_PROTEGE($VILLAIN_DB_ID, $POST_SELECT_ACTION_LIST)`**
  - When `$VILLAIN_DB_ID == "random"`, picks an index via `RANDOM_INT(0, 5)` and indexes `$PROTEGE_IDS.[$RAND_IDX]` across the 6 *Dark Protégé* villain UUIDs.
  - Moves the chosen villain's exact 5 linked cards into `sharedEncounterDeck` (`currentSide: "B"`), shuffles `sharedEncounterDeck`, and deletes (`DELETE_CARD`) the 5 unchosen villains and 5 unchosen linked cards so the chosen villain is the unique remaining *Dark Protégé* villain in game state.
  - Moves the chosen villain into `sharedOutOfPlay` (`currentSide: "A"`), and if `$POST_SELECT_ACTION_LIST` is defined (`!= null`), invokes `["ACTION_LIST", "$POST_SELECT_ACTION_LIST"]`—keeping `SHADOWLAND_SELECT_DARK_PROTEGE` free of scenario-specific setup rules.
- **`DISCARD_CARD($DISCARD_CARD_ID, {$CONTROLLER: "$ALIAS_N"})`**
  - Generic card-level discard hook: before standard discard handling (after `Sense Deck` / before or alongside existing special checks), if `$DISCARD_CARD.inPlay == true` and `$DISCARD_CARD.onDiscardActionList != null`, invokes `["ACTION_LIST", "$DISCARD_CARD.onDiscardActionList"]` instead of discarding `$DISCARD_CARD`—with zero scenario, set, or UUID hardcoding.

#### B2. Card Properties (`json/cardProperties.json`)
- Add `"onDiscardActionList": {"type": "string", "default": null}`.

#### C. Verified *Dark Protégé* (`e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01`) 6×5 Linked Matrix
| Chosen Villain (`stage: "A"` `15{i}` HP, `stage: "B"` `18{i}` HP) | Villain UUID | 5 Linked Card UUIDs (`65018`–`65027`) |
| :--- | :--- | :--- |
| **Archpriestess** (`65012`) | `e50e280b-117d-513f-b748-7c90ce17cad8` | `f34cc38c-a3d7-5553-a9a1-9408e95ac2de` (`65019`), `2f13b64f-6033-5059-a6b4-87ec87bb76f6` (`65022`), `7b9c76a2-9879-5d37-9b71-4b9a88c932fd` (`65023`), `54eff049-7c38-5662-ad97-a21e8b2ff216` (`65024`), `d0fa600e-c6f1-560d-a9b6-2cab43a2494b` (`65026`) |
| **Daredevil** (`65013`) | `83825da9-eb57-51de-a1e3-37067a316361` | `f34cc38c-a3d7-5553-a9a1-9408e95ac2de` (`65019`), `ffd97c5e-58e9-50f0-8da5-c07da07ab7dd` (`65021`), `7b9c76a2-9879-5d37-9b71-4b9a88c932fd` (`65023`), `afd7172c-e914-5c36-ba01-f3193f9f1bbd` (`65025`), `a614bf2d-32bf-5550-9458-3846e61fb845` (`65027`) |
| **Elektra** (`65014`) | `fc16a2c1-c541-5565-9571-a84cfef733fb` | `4a3ca909-01d1-5562-ae20-db8fd710a836` (`65018`), `ffd97c5e-58e9-50f0-8da5-c07da07ab7dd` (`65021`), `7b9c76a2-9879-5d37-9b71-4b9a88c932fd` (`65023`), `54eff049-7c38-5662-ad97-a21e8b2ff216` (`65024`), `a614bf2d-32bf-5550-9458-3846e61fb845` (`65027`) |
| **Gorgon** (`65015`) | `4a22b4b3-428f-5cc3-a712-c799686a20f2` | `f34cc38c-a3d7-5553-a9a1-9408e95ac2de` (`65019`), `ba18bd46-da41-54b6-b6f4-9771bb7002f5` (`65020`), `2f13b64f-6033-5059-a6b4-87ec87bb76f6` (`65022`), `afd7172c-e914-5c36-ba01-f3193f9f1bbd` (`65025`), `d0fa600e-c6f1-560d-a9b6-2cab43a2494b` (`65026`) |
| **Lady Bullseye** (`65016`) | `3a598823-08d7-556b-a7b0-e08e76ac5b0b` | `4a3ca909-01d1-5562-ae20-db8fd710a836` (`65018`), `ba18bd46-da41-54b6-b6f4-9771bb7002f5` (`65020`), `ffd97c5e-58e9-50f0-8da5-c07da07ab7dd` (`65021`), `afd7172c-e914-5c36-ba01-f3193f9f1bbd` (`65025`), `d0fa600e-c6f1-560d-a9b6-2cab43a2494b` (`65026`) |
| **White Tiger** (`65017`) | `5611808a-5dee-522d-b98f-0c3d215f224c` | `4a3ca909-01d1-5562-ae20-db8fd710a836` (`65018`), `ba18bd46-da41-54b6-b6f4-9771bb7002f5` (`65020`), `2f13b64f-6033-5059-a6b4-87ec87bb76f6` (`65022`), `54eff049-7c38-5662-ad97-a21e8b2ff216` (`65024`), `a614bf2d-32bf-5550-9458-3846e61fb845` (`65027`) |

#### D. Prompts, Action Lists, & Automation Hooks (`json/prompts.json`, `json/actionLists.json`, `json/automation.json`)
- **`json/prompts.json`:**
  - `shadowlandDarkProtegePrompt($PLAYER, $POST_SELECT_ACTION_LIST)`: 7 options (`1` Random, `2` Archpriestess, `3` Daredevil, `4` Elektra, `5` Gorgon, `6` Lady Bullseye, `7` White Tiger) invoking `["SHADOWLAND_SELECT_DARK_PROTEGE", "<uuid_or_random>", "$POST_SELECT_ACTION_LIST"]`.
- **`json/actionLists.json`:**
  - `shadowlandPrepareDarkProtege`: moves all `Dark Protégé` cards out of `sharedVillain`, `sharedVillainDeck`, and `sharedEncounterDeck` into `sharedOutOfPlay` (`currentSide: "A"`).
  - `shadowsInTheNightSetHealth`: locates the active `Dark Protégé` villain in `sharedVillain` and calls `SET_VILLAIN_HEALTH` with `$EXPERT_BONUS` = `3 * $GAME.numPlayers` in Expert (or `0` in Standard).
  - `shadowsInTheNightRevealVillain`: moves the unique `Dark Protégé` villain into `sharedVillain` (`currentSide: "A"`), sets `/cardById/$PROTEGE.id/onDiscardActionList` to `"shadowsInTheNightFlipVillain"`, and invokes `shadowsInTheNightSetHealth`.
  - `shadowsInTheNightFlipVillain`: locates the Side-A `Dark Protégé` villain in `sharedVillain`, sets `currentSide: "B"`, clears `/cardById/$VILLAIN_ID/onDiscardActionList` to `null` (so Side B discards normally), resets `tokens/damage` to `0`, sets `tokens/tough` to `1`, invokes `shadowsInTheNightSetHealth`, toggles *Villain Position* (`c77ae08d-84ec-5092-a099-99aa1c92a389`) `currentSide` (`"A"` ↔ `"B"`), and deals 1 facedown encounter card to each player in `$PLAYER_ORDER` via `DEAL_ENCOUNTER_CARD(false, "sharedEncounterDeck", "$P")`.
  - `shadowLabyrinthRevealProtege`: moves *Shifting Corridors* (`4f1e9d17-d767-5788-b926-1ad31573db01`) to `sharedOutOfPlay`, finds the unique remaining `Dark Protégé` villain, discards all cards with `$CARD.parentCardId == $PROTEGE.id && $CARD.id != $PROTEGE.id`, sets `/cardById/$PROTEGE.id/tokens` to `{}`, moves `$PROTEGE` to `sharedVillain`, sets `currentSide` to `"B"` (plus `tokens/tough: 1`) in Expert or `"A"` in Standard, and calls `SET_VILLAIN_HEALTH($PROTEGE.id)`.
- **`json/automation.json`:**
  - `postLoadActionList`: reset `["DEFINE", "$VILLAIN_CARD", null]` before scanning `sharedVillain`, and guard the Expert `stage == "A"` flip with `["EQUAL", "$VILLAIN_CARD.sides.B.type", "Villain"]`.
  - `cards` entries:
    - `808c4d4b-491b-5332-9372-16fa15967b68` (`65001` *A Barricade of Blades*): `ability.B` → `["ACTION_LIST", "shadowsInTheNightFlipVillain"]`
    - `7f2a1a10-4dfe-5a1f-993d-46c2a1b09a1a` (`65002` *Fortress Lockdown*): `ability.B` → `["ACTION_LIST", "shadowsInTheNightFlipVillain"]`
    - `2ce1d3ce-bcfc-5591-b4de-a3a8f5d03d69` (`65039` *Chamber of Vile Secrets*): `rules.chamberOfVileSecretsEnteredPlay` (`listenTo: ["/cardById/$THIS_ID/inPlay"]`, condition `$THIS.inPlay == true && (PREV($THIS.inPlay) == false || PREV($THIS.inPlay) == null) && $THIS.groupId == "sharedMainScheme"`, then `["ACTION_LIST", "shadowLabyrinthRevealProtege"]`) + `ability.A` → `["ACTION_LIST", "shadowLabyrinthRevealProtege"]`
    - `904b92f7-3bf4-55b0-9013-59e4a653be6a` (`65041` *Lord Deathstrike*): `ability.A` → if *Shifting Corridors* (`4f1e9d17-d767-5788-b926-1ad31573db01`) is in `sharedVillain`, call `SHUFFLE_TOP_N_CARDS("sharedEncounterDeck", "sharedEncounter2Deck", 2)`; else `DEAL_ENCOUNTER_CARD(true, "sharedEncounter2Deck", "$PLAYER_N")`
    - `6367c1a8-8e45-5f32-a3eb-1ad6e35bed08` (`65045` *Sudden Shift*): `ability.A` → `MOVE_STACKS("sharedEncounter2Discard", "sharedEncounter2Deck")`, `SHUFFLE_TOP_N_CARDS("sharedEncounterDeck", "sharedEncounter2Deck", 3)`, `DEAL_ENCOUNTER_CARD(true, "sharedEncounter2Deck", "$PLAYER_N")`

### Internal Module Design (Non-Contract Blueprint)
- **`src/cli/decks.rs`:**
  - `process_sets_by_packs`: route `SetType::Special` cards through `dragncards::decks::default_load_group_encounter(card)` so `process_required_modular_sets` resolves `Dark Protégé (Special)`. Omit `SetType::Special` in the `deckMenu` match arm (`SetType::Special => ()`) so it does not appear as a standalone modular choice.
  - Extend `has_villain_or_leader` to check both `set_cards` and any sets listed in `set.requires` so *Shadows in the Night* (`5192debf-5c1a-4c4a-b40a-219333fb1747`) emits `["LOAD_MODE"]` without emitting `["LOAD_MODE"]` for villain-less scenarios (such as *Art Museum Heist* or *Wrecking Crew*).
- **Scenario 1 (`fixtures/post_load_action_list/5192debf-5c1a-4c4a-b40a-219333fb1747.json`, *Shadows in the Night*):**
  - Move `c77ae08d-84ec-5092-a099-99aa1c92a389` (`65003A` *The Streets Below* - Villain Position) and `8d1a7d56-9371-5020-b5c0-76e05d03afa3` (`65004A` *The Streets Below* - Hero Position) from `sharedEncounterDeck` into `sharedVillain` (`currentSide: "A"`).
  - Run `ACTION_LIST("shadowlandPrepareDarkProtege")` and open `PROMPT("$PLAYER_N", "shadowlandDarkProtegePrompt", "$PLAYER_N", "shadowsInTheNightRevealVillain")`.
- **Scenario 2 (`fixtures/post_load_action_list/e9e0bd46-428d-4599-835e-2e3b148df684.json`, *Shadow Labyrinth*):**
  - Locate *Shifting Corridors* (`4f1e9d17-d767-5788-b926-1ad31573db01`) in `sharedVillain` and set `tokens/generic` to `7 * $GAME.numPlayers` (Expert) or `10 * $GAME.numPlayers` (Standard).
  - Move all cards in `sharedEncounterDeck` whose `sides.A.traits` contains `"Trap!"` (`65040` + `65050`–`65056`) into `sharedEncounter2Deck` **first** (stamping `deckGroupId: "sharedEncounter2Deck"` and `discardGroupId: "sharedEncounter2Discard"` on every `Trap!` card).
  - **Then** `SET /groupById/sharedEncounter2Deck/onCardEnter` to `{"currentSide": "B", "controller": "shared", "inPlay": false}` (dropping `deckGroupId` and `discardGroupId` so non-`Trap!` encounter cards later shuffled into `sharedEncounter2Deck` keep their original `discardGroupId: "sharedEncounterDiscard"`).
  - Call `TOGGLE_ENCOUNTER_2_DECK(true)`, shuffle `sharedEncounter2Deck` and `sharedEncounterDeck`, run `ACTION_LIST("shadowlandPrepareDarkProtege")`, and open `PROMPT("$PLAYER_N", "shadowlandDarkProtegePrompt", "$PLAYER_N", null)`.
- **Scenario 3 (`fixtures/post_load_action_list/39366d43-85ca-4209-af92-b2d308fba546.json`, *Heart of Shadow*):**
  - For each `$PLAYER_I` in `$PLAYER_ORDER`, find one copy of *Creeping Corruption* (`105d83d1-892f-5ac7-a4b6-92e3eb6b0d19`, `65072A`) in `sharedEncounterDeck` and move it into `{{$PLAYER_I}}Play1` (`currentSide: "A"`).
  - Move all remaining copies of `105d83d1-892f-5ac7-a4b6-92e3eb6b0d19` from `sharedEncounterDeck` into `sharedOutOfPlay` (`currentSide: "A"`), then shuffle `sharedEncounterDeck`.
- **Release Bookkeeping (`json/announcements.json`, `docs/SCENARIO_TRACKER.md`, derived artifacts):**
  - Prepend *Shadowland* Scenario Pack announcement to `json/announcements.json`.
  - Add *Shadowland* section to `docs/SCENARIO_TRACKER.md` with checked entries for `5192debf-...`, `e9e0bd46-...`, and `39366d43-...`.
  - Regenerate `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json` via offline CLI commands.

## 3. Invariants & Safety Constraints
- **INV-1 (`SetType::Special` ingestion & menu omission):** `fixtures/cerebro/sets.json` deserializes cleanly with `SetType::Special` (`"Special Set"`, `Display` = `"Special"`), produces `"Dark Protégé (Special)"` in `json/preBuiltDecks.json` containing all 16 cards loaded via `default_load_group_encounter`, and omits `SetType::Special` from `json/deckMenu.json`.
- **INV-2 (`LOAD_MODE` for required-villain scenarios):** `Shadows in the Night (Scenario)` emits `["LOAD_MODE"]` in its generated `postLoadActionList` via `set.requires` inspection without emitting `["LOAD_MODE"]` for scenarios that have no villain or leader in themselves or their required sets.
- **INV-3 (Shared special set purity):** `Dark Protégé` (`e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01`) has no scenario-specific `fixtures/post_load_action_list/e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01.json` file; all setup orchestration is initiated by Scenario 1 and Scenario 2 hooks.
- **INV-4 (`SET_VILLAIN_HEALTH` active-face resolution):** `SET_VILLAIN_HEALTH` reads `$CARD.currentFace.hitPointsFixed` / `$CARD.currentFace.hitPointsScaling` (never hardcoded `sides.A`), applying `$INCREASE_HIT_POINTS` for both Side A (`15{i}`) and Side B (`18{i}`) and preserving behavior for existing single-sided villains.
- **INV-5 (Single-sided `stage: "A"` Expert guard & `$VILLAIN_CARD` reset):** `json/automation.json` `postLoadActionList` resets `["DEFINE", "$VILLAIN_CARD", null]` before scanning `sharedVillain` and flips a `stage == "A"` villain to Side `"B"` in Expert mode only when `$VILLAIN_CARD.sides.B.type == "Villain"`, keeping *Shifting Corridors* (`65037`) face-up on Side `"A"`.
- **INV-6 (*Dark Protégé* 6×5 linked matrix & uniqueness):** Each of the 6 *Dark Protégé* villains maps to its exact 5 `Linked (...)` card UUIDs (verified against `fixtures/cerebro/cards.json`), `shadowlandDarkProtegePrompt` offers Random + all 6 villains, and `SHADOWLAND_SELECT_DARK_PROTEGE` indexes `$PROTEGE_IDS.[$RAND_IDX]`, deletes (`DELETE_CARD`) the 5 unchosen villains and 5 unchosen linked cards, and invokes optional `$POST_SELECT_ACTION_LIST` without embedding scenario-specific rules.
- **INV-7 (Generic `onDiscardActionList` primitive & *Shadows in the Night* Side A → B flip):** `json/cardProperties.json` defines `onDiscardActionList` (`type: "string"`, `default: null`); `DISCARD_CARD` has a single generic in-play dispatch to `["ACTION_LIST", "$DISCARD_CARD.onDiscardActionList"]` with zero scenario/set/UUID hardcoding; `shadowsInTheNightRevealVillain` sets `onDiscardActionList` to `"shadowsInTheNightFlipVillain"` and calls `shadowsInTheNightSetHealth`; `shadowsInTheNightFlipVillain` clears `onDiscardActionList` to `null` after flipping to Side B and reuses `shadowsInTheNightSetHealth` (and `65001B`/`65002B` also bind `Shift+A` to `shadowsInTheNightFlipVillain`).
- **INV-8 (*Shadow Labyrinth* Trap Deck `onCardEnter` preservation & `SHUFFLE_TOP_N_CARDS`):** Scenario 2 moves `Trap!`-traited cards into `sharedEncounter2Deck` before narrowing `/groupById/sharedEncounter2Deck/onCardEnter` to `{"currentSide": "B", "controller": "shared", "inPlay": false}`, leaving `json/gameProperties.json`, `DISCARD_CARD`, and *MojoMania*/*Spiral* untouched; `SHUFFLE_TOP_N_CARDS` clamps moves to available stack count.
- **INV-9 (*Heart of Shadow* setup):** Scenario 3 places 1 copy of *Creeping Corruption* (`65072A`, `105d83d1-892f-5ac7-a4b6-92e3eb6b0d19`) face-up into `{{$PLAYER_I}}Play1` for each player in `$PLAYER_ORDER`, moves remaining copies to `sharedOutOfPlay`, and shuffles `sharedEncounterDeck`.
- **INV-10 (DragnLang safety & cross-reference integrity):** All created and modified JSON files parse cleanly (`python3 -m json.tool`), contain zero nested dotted paths inside `{{...}}` interpolations, and every referenced card UUID, prompt ID, function name, and actionList name exists in the repository.

## 4. Verification Targets
- **Contract Test Target:** `tests/shadowland_contract.rs` (against `src/lib.rs`) covering `INV-1` through `INV-10`.
- **Verification Commands:**
  - `cargo test` (run with `BypassSandbox: true` if `~/.cargo/registry/src/` is read-only in sandbox)
  - `cargo run -- database --offline && cargo run -- decks --offline`
  - `python3 -m json.tool` across `json/*.json` and `fixtures/post_load_action_list/*.json` (used in place of `make lint` when `jq` is absent on devbox)
  - `/var/home/hone/Projects/agents/dev-skills/plugins/gwen/bin/gwen verify-skills AGENTS.md docs/`
