# Architecture: DragnCards Marvel Champions Plugin

## 1. Purpose & Scope
This project is a plugin for the DragnCards virtual tabletop platform enabling *Marvel Champions*. A Rust CLI (`dragncards-mc`) compiles raw card and deck metadata into TSV and JSON data artifacts consumed by the DragnCards engine; the Rust code does not execute during live gameplay.

## 2. Repository Layout
```text
dragncards-mc-plugin/
├── .agents/skills/pack-intake/      # Repo-local skill for Stage 1 pack card triage (`SKILL.md`)
├── AGENTS.md                        # Repo-level agent rules and invariants
├── Cargo.toml                       # Rust binary crate (`dragncards-mc`)
├── Makefile                         # Fixture refresh (`cerebro`, `marvelcdb`) and `lint`
├── .github/workflows/               # CI (`test.yml`) and tagged release (`release.yml`)
├── docs/
│   ├── ARCHITECTURE.md              # This system map & key constraints
│   ├── SCENARIO_TRACKER.md          # Wave-by-wave scenario setup automation checklist
│   └── specs/                       # Spec-driven feature & small specs
├── src/
│   ├── lib.rs                       # Library root exposing crate modules to `main.rs` and `tests/`
│   ├── main.rs                      # Thin tokio entrypoint dispatching `clap` subcommands
│   ├── audit.rs                     # Pure pack-ingestion checks, TOML override & preBuiltDecks index, pack resolver, and card dumps
│   ├── cli.rs                       # `DragncardsMcCli` (`database`, `decks`, `audit`)
│   ├── cli/                         # Subcommand handlers (`common.rs`, `database.rs`, `decks.rs`, `audit.rs`)
│   ├── cerebro.rs                   # Cerebro API client & offline fixture loader (`SetType::Special`, etc.)
│   ├── marvelcdb.rs                 # MarvelCDB encounter card data loader
│   ├── rules.rs                     # Card text regex/keyword parsers (`ScalingNumber`, `Icon`, modifiers)
│   ├── dragncards/                  # Output models & deck builders (`database.rs`, `decks.rs`, leaders)
│   └── local/                       # Local TSV card and TOML deck ingestion
├── tests/                           # Integration & spec contract tests (`common/mod.rs`, `elektra_contract.rs`, `iron_fist_contract.rs`, `new_pack_audit_contract.rs`, `shadowland_contract.rs`)
├── json/                            # DragnCards plugin definition, automation, and generated deck menus
├── fixtures/
│   ├── audit_overrides.toml         # Reviewed suppressions (`check`, `subject`, `reason`) for `dragncards-mc audit`
│   ├── cerebro/                     # Offline Cerebro API snapshots (`cards.json`, `packs.json`, `sets.json`)
│   ├── local/                       # Sample/local custom card & deck fixtures
│   ├── post_load_action_list/       # Per-set `postLoadActionList` JSON hooks keyed by Cerebro set UUID
│   └── *.json                       # Core hero & leader pre-built deck fixtures
└── tokens/                          # Token image assets
```

## 3. Rust CLI & Data Pipeline (`src/`)
- **`dragncards-mc database` ([database.rs](../src/cli/database.rs)):** Loads official cards via [common.rs](../src/cli/common.rs) from the Cerebro API (or `--offline` snapshots in `fixtures/cerebro/`) merged with optional `--local` TSV files (`src/local/`), transforms each card into `dragncards::database::Card`, optionally downloads card images, and writes `marvelcdb.tsv`.
- **`dragncards-mc decks` ([decks.rs](../src/cli/decks.rs)):** Builds `json/preBuiltDecks.json` and `json/deckMenu.json` (both gitignored) for scenarios, modular sets, special sets (`SetType::Special`, built for `requires` bundles and omitted from `deckMenu.json`), campaign sets, core-set hero decks, Civil War / Synthezoid Smackdown Leader decks, Daredevil's Sense Deck and Elektra's Ninja Deck (`playerNDeck2`), and out-of-play bundles (*Specialized Training*, *New Recruits*, *Double-Cross*), merging per-scenario setup hooks from `fixtures/post_load_action_list/<set-uuid>.json` and inspecting `set.requires` when deciding `["LOAD_MODE"]`.
- **`dragncards-mc audit` ([cli/audit.rs](../src/cli/audit.rs), [audit.rs](../src/audit.rs)):** Evaluates four deterministic ingestion checks over Cerebro + MarvelCDB + compiled `DragnCard` outputs + `json/preBuiltDecks.json` — `modifier-coverage` (identity hand-size/HP modifier coverage), `lettered-id-card-back` (lettered-ID `database_id` collisions & unpaired single-sided `CardBack::MultiSided`), `marvelcdb-parity`, and `linked-or-special-set` (deriving handled `Supplementary`/`Special` sets and `Linked (...)` cards directly from `json/preBuiltDecks.json`) — with reviewed exclusions stored externally in [audit_overrides.toml](../fixtures/audit_overrides.toml). Used by the repo-local [pack-intake skill](../.agents/skills/pack-intake/SKILL.md) during Stage 1 pack RFC triage.
- **Rules & Keyword Extraction ([rules.rs](../src/rules.rs)):** Parses scaling values (`ScalingNumber`), encounter icons (`Icon`), keywords (`Permanent.`, `Starting.`, `Toughness`), fixed counter uses (`Uses (...)` and `"enters play with N ... counters"` excluding `{i}` scaling), identity HP modifiers, and hero/alter-ego/global hand-size modifiers.

## 4. DragnCards Plugin Definition (`json/`)
- **Core Game Definition:** `json/gameDefinition.json`, `json/groups.json`, `json/layouts.json`, `json/cardProperties.json` (including `onDiscardActionList` for generic in-play `DISCARD_CARD` hooks), `json/faceProperties.json`, `json/cardTypes.json`, `json/tokens.json`, `json/phases.json`, `json/steps.json`, and `json/hotkeys.json` define tabletop zones, card schemas, phases, and controls.
- **Automation & Scripting Layer:**
  - `json/functions.json`: Pure and coordinating DragnLang functions (e.g., `LOAD_MODE_CARDS`, `LOAD_MODE`, `DISCARD_UNTIL` with empty-source-deck guard, `SHUFFLE_TOP_N_CARDS`, `SET_VILLAIN_HEALTH` reading `$CARD.currentFace`, `TOGGLE_PLAYER_DECK_2`). Snapshotted into game state at room creation.
  - `json/actionLists.json`: Named action lists looked up live from `gameDef` at runtime (including reusable `discardOrShuffleIntoDeck`, `elektraNinjaDiscardPrompt`, and `doubleCrossShuffleTreacheries`).
  - `json/prompts.json`: Interactive player choice dialogs (e.g., scenario modular selection prompts, `discardVictoryChoice`, `elektraNinjaDiscardChoice`, `discardOrShuffleIntoDeckChoice`).
  - `json/automation.json`: Card-specific abilities (`Shift+A`), deck-load triggers (`starting`, `Sense Deck`, Elektra `Ninja Deck` + seat ownership, `Double-Cross` bundle, *Elektra's Sai* dual-art swap), and generic hand-size/HP state triggers.

## 5. CI & Release Flow
- **Tests ([test.yml](../.github/workflows/test.yml)):** Runs `cargo test` on pushes and pull requests to `main`.
- **Releases ([release.yml](../.github/workflows/release.yml)):** On `v*` tags, builds the release binary, runs `cargo run --release database` and `cargo run --release decks`, and packages `*.tsv` and `json/` into a GitHub Release tarball.
