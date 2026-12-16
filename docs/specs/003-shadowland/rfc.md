---
status: done
updated: 2026-12-15
---

# RFC: Shadowland Scenario Pack (`003-shadowland`)

## 1. Problem Statement
The *Shadowland* scenario pack (Pack `65`, `14f17ec9-65b2-48d5-ae3f-84c01125f98f`) introduces a new Cerebro set classification (`Special Set`) and three scenarios with complex setup, villain stage transitions, and secondary deck mechanics that default plugin automation does not yet handle:

1. **Rust ingestion prerequisites (`Special Set` & required-villain `LOAD_MODE`):**
   - Refreshed Cerebro fixtures include *Dark Protégé* (`e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01`) with `"Type": "Special Set"`. `SetType` in `src/cerebro.rs` lacks a `Special` variant, blocking `sets.json` deserialization for `cargo test` and `cargo run -- decks --offline`.
   - *Shadows in the Night* (`5192debf-5c1a-4c4a-b40a-219333fb1747`) stores its villains in its required set (*Dark Protégé*), so `has_villain_or_leader` in `src/cli/decks.rs` must also inspect `set.requires` to emit `["LOAD_MODE"]`.
2. **Global DragnCards automation bugs:**
   - `SET_VILLAIN_HEALTH` in `json/functions.json` reads `$CARD.sides.A.hitPointsFixed` / `hitPointsScaling` instead of `$CARD.currentFace`, breaking HP calculation whenever a villain flips to Side B.
   - `postLoadActionList` in `json/automation.json` flips any `stage == "A"` villain to Side `"B"` in Expert mode without checking whether `$VILLAIN_CARD.sides.B.type == "Villain"`, which would flip single-sided *Shifting Corridors* (`65037`) facedown.
3. **Scenario 1 — *Shadows in the Night* (`5192debf-5c1a-4c4a-b40a-219333fb1747`):** Requires *Dark Protégé* (`e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01`, `Special Set`), starts with both *The Streets Below* environments (`65003A`, `65004A`) in play, chooses 1 of 6 double-sided *Dark Protégé* villains (`65012`–`65017`, stages `A`/`B`) + its **5** linked cards (`65018`–`65027`), applies `+3{i}` HP in Expert mode, and flips the same villain card from Side A to Side B (resetting HP, adding Tough, flipping the Villain Position environment, dealing 1 facedown encounter card per player) instead of advancing a `sharedVillainDeck` stack.
4. **Scenario 2 — *Shadow Labyrinth* (`e9e0bd46-428d-4599-835e-2e3b148df684`):** Requires *Dark Protégé* and *Deadly Contraptions* (`8320504d-9fc5-48bd-97f7-09639fdf800e`), uses *Shifting Corridors* (`65037`, `stage: "A"`, HP `∞`) as the Stage 1 villain with `10{i}` (`7{i}` Expert) passage counters, keeps the chosen *Dark Protégé* set aside until Main Scheme `2A` (*Chamber of Vile Secrets*) swaps it in (Side A Standard / Side B Expert), and builds a **Trap Deck** (`sharedEncounter2Deck`) from all `Trap!`-traited cards (`65040` *Whisper in the Dark*, `65050`–`65056`). Non-`Trap!` encounter cards can be shuffled into the Trap Deck (*Lord Deathstrike* `65041` top 2, *Sudden Shift* `65045` top 3), and `sharedEncounter2Deck.onCardEnter` currently stamps every entering card with `discardGroupId: "sharedEncounter2Discard"`.
5. **Scenario 3 — *Heart of Shadow* (`39366d43-85ca-4209-af92-b2d308fba546`):** Requires *Black Flower* (`d9c62cf5-dac9-4f13-b06a-453b81373399`) and puts 1 *Creeping Corruption* (`65072A`, Permanent) into play per player during setup.

## 2. Goals & Non-Goals
### Goals
- Add `SetType::Special` (`"Special Set"`) to `src/cerebro.rs` and `src/cli/decks.rs` (built via `default_load_group_encounter`, omitted from `deckMenu.json`) and extend `has_villain_or_leader` in `src/cli/decks.rs` to inspect `set.requires` so *Shadows in the Night* emits `["LOAD_MODE"]`.
- Fix `SET_VILLAIN_HEALTH` in `json/functions.json` to read `$CARD.currentFace` (supporting Side B HP `18{i}` on all 6 *Dark Protégé* villains), and guard the Expert `stage == "A"` flip in `json/automation.json` with `$VILLAIN_CARD.sides.B.type == "Villain"`.
- Introduce reusable `SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)` in `json/functions.json` (also usable later by `002-elektra`).
- Build a shared *Dark Protégé* selection prompt (pick a specific Protégé or Random) + helper that moves the chosen villain's 5 linked cards into `sharedEncounterDeck` and deletes the 5 unchosen villains and 5 unchosen linked cards (`DELETE_CARD`), invoked from Scenario 1 & Scenario 2 `fixtures/post_load_action_list/<uuid>.json` (keeping `Dark Protégé` itself free of scenario-specific hooks).
- Automate *Shadows in the Night* setup (`65003A`/`65004A`, Protégé Side A, Expert `+3{i}` HP) and Side A → Side B defeat transition using a generic `onDiscardActionList` card property (`json/cardProperties.json` + single generic in-play dispatch in `DISCARD_CARD`), plus `Shift+A` on `1B`/`2B`.
- Automate *Shadow Labyrinth* setup (*Shifting Corridors* passage counters, Trap Deck in `sharedEncounter2Deck`, `onCardEnter` preservation so non-`Trap!` cards keep their own `discardGroupId`/`deckGroupId`, set-aside Protégé), `SHUFFLE_TOP_N_CARDS` abilities for *Lord Deathstrike* (`65041`) and *Sudden Shift* (`65045`), and the `1B` → `2A` *Shifting Corridors* → *Dark Protégé* swap.
- Automate *Heart of Shadow* setup (1 *Creeping Corruption* `65072A` into play per player; remaining copies set aside).
- Update `docs/SCENARIO_TRACKER.md`, `json/announcements.json`, and regenerate `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json`.

### Non-Goals
- Full rules automation of every encounter treachery/attachment in *Shadowland* (e.g., *Creeping Corruption* counter tracking or *Trap!* Avoid/Disarm/Trip choices), beyond setup, stage transitions, and Trap Deck card routing.
- Changes to *MojoMania* / *Spiral* Show Deck behavior in `sharedEncounter2Deck` or `json/gameProperties.json`.

## 3. Proposal
1. **Rust Ingestion (`src/cerebro.rs`, `src/cli/decks.rs`):**
   - Add `#[serde(rename = "Special Set")] Special` to `SetType` in `src/cerebro.rs`, formatting `Display` as `"Special"`.
   - In `src/cli/decks.rs`, build `SetType::Special` decks using `default_load_group_encounter` so `process_required_modular_sets` resolves *Dark Protégé* (`e98cf9ef-...`), omit `SetType::Special` from `deckMenu.json` (matching `SetType::Supplementary`), and extend `has_villain_or_leader` to check `set.requires` so *Shadows in the Night* emits `["LOAD_MODE"]`.
2. **Shared *Dark Protégé* Linked Matrix & Prompt (`prompts.json` / `functions.json` / `actionLists.json`):**
   Each *Dark Protégé* villain (`stage: "A"` `15{i}` HP; `stage: "B"` `18{i}` HP, `Steady.`, `Toughness.`) maps to exactly 5 linked cards (1 Attachment, 2 Minions, 1 Side Scheme, 1 Treachery):
   - **Archpriestess (`65012A`/`B`):** `65019` (*Krahllak's Blessing*), `65022` (*Lady Bullseye*), `65023` (*White Tiger*), `65024` (*Rite of Offering*), `65026` (*Darkness Within*)
   - **Daredevil (`65013A`/`B`):** `65019` (*Krahllak's Blessing*), `65021` (*Gorgon*), `65023` (*White Tiger*), `65025` (*Shadowy Plot*), `65027` (*Embraced by Darkness*)
   - **Elektra (`65014A`/`B`):** `65018` (*Art of the Kill*), `65021` (*Gorgon*), `65023` (*White Tiger*), `65024` (*Rite of Offering*), `65027` (*Embraced by Darkness*)
   - **Gorgon (`65015A`/`B`):** `65019` (*Krahllak's Blessing*), `65020` (*Archpriestess*), `65022` (*Lady Bullseye*), `65025` (*Shadowy Plot*), `65026` (*Darkness Within*)
   - **Lady Bullseye (`65016A`/`B`):** `65018` (*Art of the Kill*), `65020` (*Archpriestess*), `65021` (*Gorgon*), `65025` (*Shadowy Plot*), `65026` (*Darkness Within*)
   - **White Tiger (`65017A`/`B`):** `65018` (*Art of the Kill*), `65020` (*Archpriestess*), `65022` (*Lady Bullseye*), `65024` (*Rite of Offering*), `65027` (*Embraced by Darkness*)

   Setup action list `shadowlandPrepareDarkProtege` moves all `Dark Protégé` cards from `sharedVillain` / `sharedVillainDeck` / `sharedEncounterDeck` into `sharedOutOfPlay`. `shadowlandDarkProtegePrompt` prompts the player to choose one of the 6 villains or **Random**, and `SHADOWLAND_SELECT_DARK_PROTEGE($VILLAIN_DB_ID, $POST_SELECT_ACTION_LIST)` shuffles the 5 linked cards into `sharedEncounterDeck`, deletes (`DELETE_CARD`) the 5 unchosen villains and 5 unchosen linked cards (matching Kang `54791d56-...`), places the chosen villain in `sharedOutOfPlay`, and invokes optional `$POST_SELECT_ACTION_LIST`:
   - *Shadows in the Night* passes `"shadowsInTheNightRevealVillain"` (which reveals the chosen villain in `sharedVillain` Side A, sets `onDiscardActionList`, and invokes `shadowsInTheNightSetHealth`).
   - *Shadow Labyrinth* passes `null` (keeping the chosen villain set aside in `sharedOutOfPlay`).
3. **`SET_VILLAIN_HEALTH`, Expert Guard, & *Shadows in the Night* (`5192debf-5c1a-4c4a-b40a-219333fb1747`):**
   - Update `SET_VILLAIN_HEALTH` in `json/functions.json` to read `$CARD.currentFace.hitPointsFixed` / `$CARD.currentFace.hitPointsScaling` and preserve `$INCREASE_HIT_POINTS`.
   - Reset `["DEFINE", "$VILLAIN_CARD", null]` before scanning `sharedVillain` and guard the Expert `stage == "A"` flip in `json/automation.json` (`postLoadActionList`) with `["EQUAL", "$VILLAIN_CARD.sides.B.type", "Villain"]`.
   - Scenario 1 `postLoadActionList` puts `65003A` (Villain Position) and `65004A` (Hero Position) into `sharedVillain` and opens `shadowlandDarkProtegePrompt($PLAYER_N, "shadowsInTheNightRevealVillain")`, which sets `onDiscardActionList` to `"shadowsInTheNightFlipVillain"` and calls `shadowsInTheNightSetHealth` (`3 * $GAME.numPlayers` Expert HP bonus).
   - Define `"onDiscardActionList": {"type": "string", "default": null}` in `json/cardProperties.json` and add a single generic in-play branch to `DISCARD_CARD` (`$DISCARD_CARD.inPlay && $DISCARD_CARD.onDiscardActionList != null` → `["ACTION_LIST", "$DISCARD_CARD.onDiscardActionList"]`, with zero scenario, set, or UUID hardcoding).
   - When the Side-A Protégé is defeated in *Shadows in the Night* (`X` / `DISCARD_CARD` via `onDiscardActionList`, or `Shift+A` on `1B`/`2B`), `shadowsInTheNightFlipVillain` flips it to Side B, clears `onDiscardActionList` to `null` (so Side B discards normally), clears damage, adds a Tough token, calls `shadowsInTheNightSetHealth`, flips Villain Position (`65003`), and deals 1 facedown encounter card to each player. *Shadow Labyrinth* never sets `onDiscardActionList`.
4. ***Shadow Labyrinth* (`e9e0bd46-428d-4599-835e-2e3b148df684`) — Trap Deck, `onCardEnter` Primitive, & *Shifting Corridors*:**
   - Scenario 2 `postLoadActionList` puts *Shifting Corridors* (`65037`) in `sharedVillain` with `10 * numPlayers` (`7 * numPlayers` Expert) generic passage counters, moves all `Trap!`-traited cards (`65040` + `65050`–`65056`) from `sharedEncounterDeck` into `sharedEncounter2Deck` **first** (stamping them with `deckGroupId: "sharedEncounter2Deck"` and `discardGroupId: "sharedEncounter2Discard"`), **then** overwrites `/groupById/sharedEncounter2Deck/onCardEnter` to `{"currentSide": "B", "controller": "shared", "inPlay": false}` (dropping `deckGroupId` and `discardGroupId` so non-`Trap!` encounter cards later shuffled into the Trap Deck preserve their own `discardGroupId: "sharedEncounterDiscard"` without any scenario-specific game property or `DISCARD_CARD` branch), calls `TOGGLE_ENCOUNTER_2_DECK(true)`, shuffles both decks, and runs `shadowlandDarkProtegePrompt($PLAYER_N, null)`.
   - **Introduce `SHUFFLE_TOP_N_CARDS($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COUNT)`:** Add to `json/functions.json` and wire `Shift+A` abilities on *Lord Deathstrike* (`65041`: top 2 from `sharedEncounterDeck` into `sharedEncounter2Deck` if *Shifting Corridors* is in play, else reveal top of Trap Deck) and *Sudden Shift* (`65045`: move `sharedEncounter2Discard` + top 3 of `sharedEncounterDeck` into `sharedEncounter2Deck`, shuffle, reveal top of Trap Deck).
   - **`1B` → `2A` (*Chamber of Vile Secrets*) transition (`shadowLabyrinthRevealProtege`):** Triggered when `65039` enters `sharedMainScheme` (with a `PREV($THIS.inPlay)` transition guard so repositioning in play never re-triggers, plus `Shift+A` on `65039A`), moves *Shifting Corridors* to `sharedOutOfPlay`, finds the unique remaining `Dark Protégé` villain, discards attached cards and clears tokens on it, moves it to `sharedVillain`, sets `currentSide` to `"A"` (Standard) or `"B"` (Expert + Tough token), and calls `SET_VILLAIN_HEALTH`.
5. ***Heart of Shadow* (`39366d43-85ca-4209-af92-b2d308fba546`):**
   - Scenario 3 `postLoadActionList` moves 1 copy of *Creeping Corruption* (`65072A`) face-up into `{{$PLAYER_I}}Play1` for each player in `$PLAYER_ORDER`, sets remaining copies aside in `sharedOutOfPlay`, and shuffles `sharedEncounterDeck`.

### Verification Strategy
- **Rust tests (`cargo test`):** Verify `sets.json` deserializes cleanly with `SetType::Special`, `Dark Protégé (Special)` builds with all 16 cards and is omitted from `deckMenu.json`, `Shadows in the Night (Scenario)` emits `["LOAD_MODE"]`, and all Shadowland contract invariants pass.
- **Offline CLI generation & `postLoadActionList` checks:** Run `cargo run -- database --offline` and `cargo run -- decks --offline` and verify all three *Shadowland* scenarios load `Special Set` / required modulars cleanly and merge their `fixtures/post_load_action_list/<uuid>.json` hooks.
- **JSON & cross-reference checks:** Validate all JSON syntax (`python3 -m json.tool`), verify every UUID in `prompts.json`, `actionLists.json`, `functions.json`, `automation.json`, and `fixtures/post_load_action_list/` exists in `marvelcdb.tsv`, and verify zero nested `{{...}}` dotted paths.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Put setup hook on `Dark Protégé` (`e98cf9ef-...`) vs per-scenario `post_load_action_list` | Scenario 1 puts Protégé in play immediately while Scenario 2 keeps it set aside behind *Shifting Corridors*; shared modular/special sets must stay scenario-agnostic (`AGENTS.md`) | **Selected:** Shared helper + prompt called by Scenario 1 & Scenario 2 hooks |
| Track non-`Trap!` cards via `$GAME.trapDeckActive` in `DISCARD_CARD` vs clearing `deckGroupId`/`discardGroupId` in `sharedEncounter2Deck.onCardEnter` | A game flag pollutes `gameProperties.json` and `DISCARD_CARD` with scenario-specific logic; moving `Trap!` cards first then narrowing `onCardEnter` uses a native engine primitive and isolates *MojoMania* | **Selected:** Move `Trap!` cards first, then narrow `sharedEncounter2Deck.onCardEnter` |
| Generic `onDiscardActionList` card property vs checking `Shadows in the Night` inside `DISCARD_CARD` | A card property keeps `DISCARD_CARD` free of scenario/set/UUID hardcoding and is reusable by `002-elektra` (Ninja cards) via `actionLists.json` | **Selected:** `onDiscardActionList` in `cardProperties.json` + generic dispatch in `DISCARD_CARD` |
| Delete unused Protégé cards via `DELETE_CARD` vs leaving in `sharedOutOfPlay` | `DELETE_CARD` (matching Kang `54791d56-...`) guarantees the chosen villain is the unique remaining `Dark Protégé` villain for `2A` without a custom game property | **Selected:** `DELETE_CARD` on unchosen villains and unchosen linked cards |

## 5. Open Questions & Risks
- **Open Questions:** None blocking; ready for Stage 2 (`spec.md`).
- **Risk (`cargo test` in sandbox):** Standard sandbox hits read-only `~/.cargo/registry/src/`; mitigate by running `cargo test` with `BypassSandbox: true`.
- **Risk (`SET_VILLAIN_HEALTH` global change):** Reading `$CARD.currentFace` affects all scenarios; mitigate by verifying existing multi-stage villains enter `sharedVillain` on Side `"A"` so `currentFace` matches `sides.A`.
- **Risk (DragnLang interpolation):** Nested dotted paths inside `{{...}}` crash Elixir `String.starts_with?/2` (`AGENTS.md`); mitigate by binding flat scalar variables before interpolating.
