# System Specification: Iron Fist Hero Pack (`001-iron-fist`)

## 1. File Path Manifest
### Create
- `tests/iron_fist_contract.rs` (Stage 3 contract tests; locked read-only during Stage 4)

### Modify
- `src/rules.rs` (`CardRules::hero_hand_size_modifier` & `CardRules::alter_ego_hand_size_modifier` sharing sentence/line-start anchored `HERO_HAND_SIZE_RE`)
- `json/functions.json` (`DISCARD_UNTIL` empty-source-deck guard)
- `json/automation.json` (`automation.cards.cdb31659-197e-5cad-8d5d-5e6ba5368ad1.ability.A` for *Deep Breathing* `64002`)
- `marvelcdb.tsv` (regenerated via `cargo run -- database --offline`)
- `json/preBuiltDecks.json` (regenerated via `cargo run -- decks --offline`)
- `json/deckMenu.json` (regenerated via `cargo run -- decks --offline`)

## 2. Public Contract & Internal Design

### Public Interfaces (Contract)
- **Seam & Dependency Discipline:** Zero new external dependencies. Uses existing public seams exposed via `src/lib.rs` (`dragncards_mc::rules::CardRules` and `dragncards_mc::dragncards::database::uuid`) alongside the DragnLang contracts in `json/functions.json` and `json/automation.json` (Deletion Test passed: no gratuitous wrapper traits or adapter modules introduced).

#### A. Rust Hand-Size Rules Contract (`src/rules.rs`)
```rust
pub trait CardRules {
    /// Returns the static hero-form-only (or unconditional non-identity) hand size modifier.
    /// Matches `"while in hero form"` clauses as well as sentence/line-start `"Your hero gets +N hand size."`,
    /// while rejecting mid-sentence conditional clauses such as `"While ..., your hero gets -1 hand size"`.
    fn hero_hand_size_modifier(&self) -> Option<i32> {
        todo!()
    }

    /// Returns the static alter-ego-form-only (or unconditional non-identity) hand size modifier.
    /// Excludes hero-form-only clauses, including sentence/line-start `"Your hero gets +N hand size."`.
    fn alter_ego_hand_size_modifier(&self) -> Option<i32> {
        todo!()
    }
}
```

#### B. DragnLang `DISCARD_UNTIL` Function (`json/functions.json`)
- **`DISCARD_UNTIL($SOURCE_GROUP_ID, $DEST_GROUP_ID, $COND, {$CONTROLLER: null})`**
  - Binds a flat variable `["VAR", "$SOURCE_GROUP", "$GAME.groupById.$SOURCE_GROUP_ID"]`.
  - Checks `["GREATER_THAN", ["LENGTH", "$GAME.groupById.$SOURCE_GROUP_ID.stackIds"], 0]`.
  - When the source group is empty (`0` cards), logs `"{{$SOURCE_GROUP.label}} is empty."` and returns without touching `parentCardIds.[0]` or calling `DISCARD_CARD`.
  - When non-empty, executes the existing `WHILE` discard loop (`stackIds > 1 && !ACTION_LIST($COND)`) and final `COND` (`MOVE_CARD` into `$DEST_GROUP_ID` at `-1` if `ACTION_LIST($COND)`, otherwise `DISCARD_CARD($CARD_ITEM_ID, $CONTROLLER)`).

#### C. Card Ability Hook (`json/automation.json`)
- **`automation.cards.cdb31659-197e-5cad-8d5d-5e6ba5368ad1.ability.A`** (*Deep Breathing*, `64002`, `uuid("64002")`):
  - Logs `"{{$ALIAS_N}} used Deep Breathing: discarding from deck until an Iron Fist card is added to hand."`
  - Invokes:
    ```json
    [
      "DISCARD_UNTIL",
      "{{$PLAYER_N}}Deck",
      "{{$PLAYER_N}}Hand",
      [
        "POINTER",
        [
          "EQUAL",
          "$CARD_ITEM.sides.A.set",
          "Iron Fist"
        ]
      ],
      "$ALIAS_N"
    ]
    ```

### Internal Module Design (Non-Contract Blueprint)
- **`src/rules.rs`:**
  - Deduplicate `HERO_HAND_SIZE_RE` into a single private module-level `lazy_static!` shared by `hero_hand_size_modifier` and `alter_ego_hand_size_modifier` so both methods can never drift.
  - Extend `HERO_HAND_SIZE_RE` with a third branch `(?:^|[\n.]\s*)your\s+hero\s+gets\s+([+-]\d+)\s+hand\s+size` (case-insensitive) and extract capture group 1, 2, or 3 in `hero_hand_size_modifier`, while `alter_ego_hand_size_modifier` returns `None` whenever `HERO_HAND_SIZE_RE.is_match(rules)` is true.
- **Derived Artifacts (`marvelcdb.tsv`, `json/preBuiltDecks.json`, `json/deckMenu.json`):**
  - Regenerated deterministically via `cargo run -- database --offline` and `cargo run -- decks --offline` from `fixtures/cerebro/`, `fixtures/marvelcdb.json`, and updated `src/rules.rs`.

## 3. Invariants & Safety Constraints
- **INV-1 (Unconditional hero-only hand-size parsing):** `CardRules::hero_hand_size_modifier` returns `Some(N)` and `CardRules::alter_ego_hand_size_modifier` returns `None` for sentence/line-start `"Your hero gets +N hand size."` (at start of string, after `\n`, or after `.`, including *Helpful Bystander* `64013`), returns `(None, None)` for conditional mid-sentence clauses like `"While ..., your hero gets -1 hand size"`, and preserves all existing hero/alter-ego/general/global hand-size rules.
- **INV-2 (`DISCARD_UNTIL` empty-deck safety):** `DISCARD_UNTIL` in `json/functions.json` checks `LENGTH($GAME.groupById.$SOURCE_GROUP_ID.stackIds) > 0` before touching `parentCardIds.[0]` or calling `DISCARD_CARD`, logs `"{{$SOURCE_GROUP.label}} is empty."` via a flat `$SOURCE_GROUP` variable when empty, and preserves non-empty discard/move semantics.
- **INV-3 (*Deep Breathing* `Shift+A` ability):** `json/automation.json` defines `automation.cards.cdb31659-197e-5cad-8d5d-5e6ba5368ad1.ability.A` (matching `uuid("64002")`), logging ability use and calling `DISCARD_UNTIL` from `{{$PLAYER_N}}Deck` to `{{$PLAYER_N}}Hand` with `["POINTER", ["EQUAL", "$CARD_ITEM.sides.A.set", "Iron Fist"]]` and `"$ALIAS_N"`.
- **INV-4 (Offline Iron Fist artifacts):** Regenerated `marvelcdb.tsv` records *Helpful Bystander* (`64013`, `d562a241-4c4c-5f76-96b0-773089fa009b`) with `heroHandSizeModifier = 1` and blank `alterEgoHandSizeModifier`/`globalHandSizeModifier`, plus *Deep Breathing* (`64002`, `cdb31659-197e-5cad-8d5d-5e6ba5368ad1`) with `set = Iron Fist`; `json/preBuiltDecks.json` contains `Iron Fist (Hero)`, `Iron Fist (Hero) [marvelcdb bundle]`, and `Iron Fist Nemesis (Nemesis)`, and `json/deckMenu.json` exposes the Iron Fist hero and nemesis entries.
- **INV-5 (JSON & DragnLang safety):** `json/functions.json` and `json/automation.json` parse cleanly (`python3 -m json.tool`) and contain zero nested dotted variable paths inside `{{...}}` interpolations.

## 4. Verification Targets
- **Contract Test Target:** `tests/iron_fist_contract.rs` (against `src/lib.rs`) covering `INV-1` through `INV-5`.
- **Verification Commands:**
  - `cargo test` (run with `BypassSandbox: true` if `~/.cargo/registry/src/` is read-only in sandbox)
  - `cargo run -- database --offline && cargo run -- decks --offline`
  - `python3 -m json.tool` across modified `json/*.json`
  - `/var/home/hone/Projects/agents/dev-skills/plugins/gwen/bin/gwen verify-skills AGENTS.md docs/`
