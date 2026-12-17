# Project: DragnCards Marvel Champions Plugin

## Overview
This repository builds the *Marvel Champions* plugin for DragnCards:
- A Rust CLI toolchain (`src/`) that ingests card/set metadata (Cerebro, MarvelCDB, and local TSV/TOML overrides) and generates `marvelcdb.tsv`, `json/preBuiltDecks.json`, and `json/deckMenu.json`.
- DragnCards plugin definitions (`json/`) and per-scenario setup hooks (`fixtures/post_load_action_list/`).

## Workflow & Navigation
* **Spec-Driven Development:** Feature, pipeline, and scenario automation work follows the `spec-driven` workflow under `docs/specs/`. Check live spec status with `gwen dashboard docs/specs`.
* **Architecture:** Refer to [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) for the crate layout, data pipeline, and plugin definition map.
* **Scenario Tracker:** Refer to [docs/SCENARIO_TRACKER.md](./docs/SCENARIO_TRACKER.md) for the wave-by-wave scenario setup automation checklist and UUIDs.

## Checks & Verification (Polyglot)
* **Rust (`src/`):** Run `cargo test` (matches [test.yml](./.github/workflows/test.yml)). Contract tests in `tests/` are immutable during Stage 4 implementation.
* **DragnCards JSON & Fixtures (`json/`, `fixtures/post_load_action_list/`):**
  - Validate JSON syntax via `make lint` ([Makefile](./Makefile)).
  - Regenerate derived artifacts (`cargo run -- decks --offline` for `json/preBuiltDecks.json` and `json/deckMenu.json`; `cargo run -- database --offline` for `marvelcdb.tsv`).
  - Verify cross-references between `fixtures/post_load_action_list/`, `json/prompts.json`, `json/actionLists.json`, `json/functions.json`, and `json/automation.json`.

## DragnCards & DragnLang Invariants
* **No nested dotted paths in `{{...}}`:** Never nest a dotted expression inside another dotted variable path (e.g. `{{$GAME.playerInfo.$GAME.firstPlayer.alias}}` splits on `.` and crashes Elixir `String.starts_with?/2`). Always bind a flat scalar variable first (`["VAR", "$FP", "$GAME.firstPlayer"]`), then interpolate `{{$GAME.playerInfo.$FP.alias}}`.
* **Wrap literal arrays in `["LIST", ...]`:** DragnLang executes any non-empty JSON array whose first element is not a list as a function call (e.g., passing `[{...}]` to `SET` crashes trying to call the map as a function). Wrap literal arrays in `["LIST", ...]`.
* **Check optional variables with `DEFINED` and clear with `null`:** `EQUAL` raises on undefined `$VAR`s, and `DEFINED` treats only `null` as undefined (`false` is still defined). Guard optional flags with `["DEFINED", "$FLAG"]` and clear them with `["DEFINE", "$FLAG", null]`.
* **Quote `"/"`-prefixed string literals with `["POINTER", ...]`:** `Evaluate` splits any evaluated string starting with `"/"` into a path array (e.g., `"/official/63012B.jpg"` becomes `["official", "63012B.jpg"]`, crashing frontend `.startsWith()`). Wrap non-path strings starting with `"/"` in `["POINTER", "/..."]`.
* **Never iterate nested lists in `FOR_EACH_VAL`:** `FOR_EACH_VAL` re-evaluates each element via `VAR`, so iterating a list of lists executes each inner list as a function call. Use `FOR_EACH_KEY_VAL` over a plain JSON object (or iterate maps/strings) instead.
* **`functions` vs. `actionLists`:** `json/functions.json` is snapshotted into game state at room creation, whereas `json/actionLists.json` is looked up live from `gameDef`.
* **Shared modular sets:** Keep shared modular sets (e.g., MojoMania genre sets) free of scenario-specific `postLoadActionList` rules.
* **Engine verification:** When present, inspect the local untracked `dragncards/` checkout to verify DragnCards engine behavior instead of guessing.

## Environment
* **devbox:** Assume the session runs inside `devbox` with project toolchains on `PATH`. If an expected binary is missing (`command not found`), stop and ask whether the session is running inside `devbox`.
* **GPG Signing:** If a GPG signing error occurs on commit, run `gpgconf --kill all` to restart GPG agents.
