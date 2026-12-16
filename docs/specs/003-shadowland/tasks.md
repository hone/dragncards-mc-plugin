# Tasks: Shadowland Scenario Pack (`003-shadowland`)

## Checklist

- [x] **Task 1: Implement `SetType::Special` & Required-Villain `LOAD_MODE` in Rust**
  - **Files:** `src/cerebro.rs`, `src/cli/decks.rs`
  - **Done when:** `cargo test cerebro` passes.

- [x] **Task 2: Add `onDiscardActionList` Card Property & Update `json/functions.json`**
  - **Files:** `json/cardProperties.json`, `json/functions.json`
  - **Done when:** `python3 -m json.tool` passes on both files and `cargo test inv4_set_villain_health_reads_current_face` passes.

- [x] **Task 3: Add *Dark Protégé* Prompt & Shadowland Action Lists**
  - **Files:** `json/prompts.json`, `json/actionLists.json`
  - **Done when:** `python3 -m json.tool` passes on both files and `cargo test inv6_dark_protege_linked_matrix_prompt_and_deletion` passes.

- [x] **Task 4: Add Shadowland Card Automation & Expert Single-Sided Villain Guard**
  - **Files:** `json/automation.json`
  - **Done when:** `python3 -m json.tool json/automation.json` passes and `inv5_expert_stage_a_flip_guards_for_double_sided_villains` + `inv7_generic_on_discard_action_list_and_shadows_in_the_night_flip` pass.

- [x] **Task 5: Create the Three Shadowland `fixtures/post_load_action_list/` Hooks**
  - **Files:** `fixtures/post_load_action_list/5192debf-5c1a-4c4a-b40a-219333fb1747.json`, `fixtures/post_load_action_list/e9e0bd46-428d-4599-835e-2e3b148df684.json`, `fixtures/post_load_action_list/39366d43-85ca-4209-af92-b2d308fba546.json`
  - **Done when:** `python3 -m json.tool` passes on all 3 files and `inv8_shadow_labyrinth_trap_deck_on_card_enter_and_shuffle_top_n` + `inv9_heart_of_shadow_creeping_corruption_setup` pass.

- [x] **Task 6: Announcements, Scenario Tracker, Offline Artifact Regeneration, & Full Check Suite**
  - **Files:** `json/announcements.json`, `docs/SCENARIO_TRACKER.md`, `marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`
  - **Done when:** `cargo run -- database --offline`, `cargo run -- decks --offline`, `cargo test`, `python3 -m json.tool`, and `gwen verify-skills AGENTS.md docs/` all pass cleanly.
