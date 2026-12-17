# Implementation Tasks: Elektra Hero Pack (`002-elektra`)

> Contract tests in `tests/elektra_contract.rs` and `tests/new_pack_audit_contract.rs` are locked read-only during Stage 4.

- [x] **Task 1: Fixed enters-play counter parsing (`src/rules.rs`)**
  - Extend `CardRules::uses()` to match fixed `"enters play with N ... counter(s)"` while excluding `{i}` scaling expressions, and add unit tests.
  - Verify: `rustfmt --edition 2021 --config skip_children=true src/rules.rs && cargo test --lib rules::tests`
- [x] **Task 2: *Elektra's Sai* dual-art pipeline (`src/dragncards/database.rs`, `src/marvelcdb.rs`)**
  - Add `ELEKTRAS_SAI_ID_BASE = "63012"` in `database.rs`, map Pack `63` `12A`/`12B` to `"63012"` in `marvelcdb.rs`, and add unit tests.
  - Verify: `rustfmt --edition 2021 --config skip_children=true src/dragncards/database.rs src/marvelcdb.rs && cargo test --lib`
- [x] **Task 3: Ninja Deck, *Double-Cross* bundle, dual-art hero qty & artifacts (`src/cli/decks.rs`)**
  - Route `NINJA_DECK_SET_ID` to `playerNDeck2`, build `"Double-Cross [treachery bundle]"`, handle shared `marvelcdb_id` printings in `process_hero_deck`, regenerate TSV/JSONs, and verify `audit --strict`.
  - Verify: `rustfmt --edition 2021 --config skip_children=true src/cli/decks.rs && cargo run -- database --offline && cargo run -- decks --offline && cargo run -- audit --offline --pack elektra --strict && cargo test --test elektra_contract inv1 && cargo test --test elektra_contract inv2 && cargo test --test elektra_contract inv3 && cargo test --test new_pack_audit_contract`
- [x] **Task 4: Action Lists & Prompts (`json/actionLists.json`, `json/prompts.json`)**
  - Add `elektraNinjaDiscardPrompt` / `elektraNinjaDiscardChoice`, reusable `discardOrShuffleIntoDeck` / `discardOrShuffleIntoDeckChoice`, and `doubleCrossShuffleTreacheries` + `discardVictoryChoice` trigger.
  - Verify: `python3 -m json.tool json/actionLists.json > /dev/null && python3 -m json.tool json/prompts.json > /dev/null`
- [x] **Task 5: Automation & Card Abilities (`json/automation.json`) + Full Check Gate**
  - Wire Elektra Ninja deck/UI/seat/`menuOptions`, Hand nemesis minions `onDiscardActionList`, *Double-Cross* bundle auto-load, *Elektra's Sai* duplicate-art swap, and all 6 `Shift+A` abilities; run full verification suite.
  - Verify: `cargo test && cargo run -- audit --offline --pack elektra --strict`
