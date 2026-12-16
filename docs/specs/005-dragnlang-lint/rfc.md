---
status: idea
updated: 2026-12-15
---

# RFC: DragnLang Static Linter (`005-dragnlang-lint`)

## 1. Problem Statement
Plugin automation across `json/*.json` and `fixtures/post_load_action_list/*.json` is authored in DragnLang JSON S-expressions, yet currently has no static validator beyond JSON syntax (`make lint` / `python3 -m json.tool`). As a result, real bugs have historically slipped through until live playtesting:
- Calling invented or misspelled DragnLang built-ins (e.g., assuming engine functions that do not exist in `dragncards/backend/`).
- Passing wrong argument shapes to built-ins (such as passing multiple scalars to `MIN` instead of a single `["LIST", ...]`).
- Referencing undefined `ACTION_LIST`, `PROMPT`, or card UUID targets across `json/automation.json`, `json/prompts.json`, `json/actionLists.json`, `json/functions.json`, and `fixtures/post_load_action_list/*.json`.
- Writing nested dotted object paths inside `{{...}}` interpolations (e.g., `{{$GAME.playerInfo.$GAME.firstPlayer.alias}}` during *MojoMania*), which crashes Elixir `String.starts_with?/2` at runtime.

## 2. Goals & Non-Goals
### Goals
- Add a deterministic DragnLang static validator (wired into `cargo test`, and optionally exposed as a CLI check) covering:
  1. **Function existence:** Every `["FUNC", ...]` call resolves to either a custom entry in `json/functions.json` or a known DragnCards engine built-in (validated against `dragncards/backend/lib/dragncards_game/evaluate/functions/*.ex` when present, plus a checked-in built-in manifest for CI where `dragncards/` is untracked).
  2. **Cross-references:** Every `ACTION_LIST` string literal exists in `json/actionLists.json`, every `PROMPT` string literal exists in `json/prompts.json`, and every card UUID referenced in `json/automation.json`, `json/actionLists.json`, `json/functions.json`, `json/prompts.json`, and `fixtures/post_load_action_list/*.json` exists in `marvelcdb.tsv`.
  3. **Known arity/shape traps & interpolation safety:** Check known arity rules (e.g., `MIN`/`MAX` take 1 list argument) and reject nested dotted object paths inside `{{...}}` across all plugin JSON files.
- Keep existing `json/` files green with zero false positives.

### Non-Goals
- Implementing a full DragnLang interpreter or Elixir evaluator inside Rust.
- Cerebro/MarvelCDB pack ingestion diffing (covered separately by `004-new-pack-audit`).

## 3. Proposal
1. **Engine Built-In Manifest & Sync Test:** Check in a curated manifest (or derive from `dragncards/backend/lib/dragncards_game/evaluate/functions/*.ex` when the local checkout exists) listing valid DragnCards engine function names and arity bounds.
2. **AST Walker over Plugin JSONs:** Walk every DragnLang expression list in `json/functions.json`, `json/actionLists.json`, `json/prompts.json`, `json/automation.json`, `json/pluginMenu.json`, `json/cardMenu.json`, `json/hotkeys.json`, `json/touchBar.json`, and `fixtures/post_load_action_list/*.json` to validate function names, static `ACTION_LIST`/`PROMPT` IDs, card UUIDs, and `{{...}}` interpolation safety.

### Verification Strategy
- **Rust unit & integration tests (`cargo test`):** Verify valid existing plugin scripts pass cleanly and synthetic invalid fixtures (unknown function name, bad `MIN` arity, missing `ACTION_LIST`/`PROMPT`, nested `{{...}}` dotted path) fail with clear diagnostics.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Rely on local `dragncards/` Elixir tests only | `dragncards/` is untracked and absent in GitHub Actions CI (`test.yml`) | **Selected:** Rust static validator in `cargo test` + checked-in built-in manifest synced with `dragncards/` locally |
| Combine into `004-new-pack-audit` | Pack ingestion auditing vs DragnLang script linting inspect different inputs and failure modes | **Selected:** Separate `005-dragnlang-lint` spec |

## 5. Open Questions & Risks
- **Open Question:** Should `dragncards-mc` also expose a `lint` subcommand alongside running in `cargo test`?
- **Risk:** DragnLang data lists (e.g., `["LIST", ...]`) vs action call lists inside `["SET", path, literal]` must be distinguished cleanly so literal JSON arrays aren't misparsed as function calls; mitigate by walking only known code positions (or requiring `LIST` constructor / uppercase function head heuristics).
