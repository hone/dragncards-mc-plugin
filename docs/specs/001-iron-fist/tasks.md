# Tasks: Iron Fist Hero Pack (`001-iron-fist`)

## Checklist

- [x] **Task 1: Update Hero-Only Hand-Size Regex & Unit Tests**
  - **Files:** `src/rules.rs`
  - **Done when:** `cargo test rules` and `cargo test --test iron_fist_contract inv1_unconditional_hero_only_hand_size_parsing` pass.

- [x] **Task 2: Guard Empty Source Deck in `DISCARD_UNTIL`**
  - **Files:** `json/functions.json`
  - **Done when:** `python3 -m json.tool json/functions.json > /dev/null` and `cargo test --test iron_fist_contract inv2_discard_until_guards_empty_source_deck` pass.

- [x] **Task 3: Add *Deep Breathing* (`64002`) `Shift+A` Ability**
  - **Files:** `json/automation.json`
  - **Done when:** `python3 -m json.tool json/automation.json > /dev/null` and `cargo test --test iron_fist_contract inv3_deep_breathing_shift_a_ability` pass.

- [x] **Task 4: Regenerate Offline Artifacts & Run Full Check Suite**
  - **Files:** `marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`
  - **Done when:** `cargo run -- database --offline`, `cargo run -- decks --offline`, `cargo test`, `json/*.json` validation, `gwen verify-skills`, and `gwen dashboard` all pass cleanly.
