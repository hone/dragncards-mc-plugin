---
status: done
updated: 2026-12-16
---

# RFC: Automated New-Pack Ingestion Audit & Intake Skill (`004-new-pack-audit`)

## 1. Problem Statement
When new official Marvel Champions packs arrive in Cerebro and MarvelCDB, subtle ingestion gaps currently have to be caught by manual inspection across thousands of JSON lines. During the *Iron Fist*, *Elektra*, and *Shadowland* intake alone, manual review was required to catch:

- **Unparsed modifier text:** *Helpful Bystander* (`64013`, `"Your hero gets +1 hand size."`) silently returned `None` from `rules.rs` because the phrasing lacked `"while in hero form"`.
- **Lettered-ID / dual-art / `CardBack` traps:** *Elektra's Sai* (`63012A` / `63012B` sharing one `CerebroCard` with two `UniqueArt` printings) collided on UUID and misclassified as `CardBack::MultiSided` unless added to `database.rs` allowlists (same historical trap as *Suggestion* `61033` and *Firecracker* `47007`).
- **Missing MarvelCDB mappings:** Lettered pack positions (like `12A`/`12B`) silently logged `Missing from marvelcdb` and fell back to `quantity: 1` instead of surfacing a hard discrepancy.
- **New Cerebro schema enums & unmapped sets:** `Dark Protégé` (`Special Set`) broke `sets.json` deserialization, and new `Supplementary` / `Special` sets (`Ninja`) or `Linked (...)` cards (*Double-Cross* treacheries `63035`–`63037`, *Dark Protégé* `65018`–`65027`) require explicit handling in `decks.rs` / `automation.json`.
- **Ad-hoc Stage 1 card review:** Reviewing every card in a newly-released pack for setup triggers and ergonomic `Shift+A` automations currently relies on one-off scripts and cross-session memory rather than a repeatable pack-intake workflow.

Without automated checks and a structured card-dump intake flow, every future pack risks shipping silent omissions, broken deck imports, or missed automation opportunities.

## 2. Goals & Non-Goals
### Goals
- **Pure, zero-hardcoding audit & pack-inspection engine (`src/audit.rs`) + external overrides (`fixtures/audit_overrides.toml`):**
  - Keep `src/audit.rs` free of hardcoded card IDs and set UUIDs so adding a new pack never requires editing Rust allowlists.
  - Cover four descriptive, exhaustive checks:
    1. **`modifier-coverage`:** Flag official cards with identity hand-size or identity hit-point modifier phrasing whose corresponding `DragnCard` modifier fields parse to `None`, unless suppressed in `fixtures/audit_overrides.toml` (e.g., non-modifier mentions like *Split Personality* `01025`, temporary *Assess the Situation* `12033`, or dynamic *Iron Man* `01029A`).
    2. **`lettered-id-card-back`:** Flag duplicate `database_id`s across distinct printings or single-sided card types (`CardType::is_single_sided`) resolving to `CardBack::MultiSided` unless they are legitimate double-sided `A`/`B` pairs.
    3. **`marvelcdb-parity`:** For any official pack with at least 1 card in `fixtures/marvelcdb.json`, flag printings whose derived `marvelcdb::card_id` is absent from MarvelCDB.
    4. **`linked-or-special-set`:** Automatically cross-check against `json/preBuiltDecks.json` (`PreBuiltDeckIndex`) — flagging `Supplementary` / `Special` sets with no populated `"{name} ({type})"` deck and `Linked (...)` cards whose compiled `database_id` is absent from `preBuiltDecks.json` (unless explicitly overridden in `fixtures/audit_overrides.toml`).
- **Single Rust CLI subcommand (`dragncards-mc audit`):**
  - `dragncards-mc audit [--offline] [--pack <query>] [--cards] [--strict]`
  - `--pack <query>` resolves by pack number (`63`), case-insensitive name substring (`elektra`), or pack UUID, returning a clear error on zero or ambiguous matches.
  - `--cards` dumps every card in the matched pack(s) grouped by pack and set, showing IDs, printings (`UniqueArt`/lettered positions), type, rules text, compiled `DragnCard` properties (`database_id`, `card_back`, modifiers, `uses`, `toughness`, `permanent`, `starting`, `victory`), MarvelCDB match status, and inline audit flags.
  - Exits `0` by default (soft interactive report so `make cerebro` for an unimplemented pack like *Elektra* does not break workflows); `--strict` exits non-zero when any un-overridden finding is present.
- **Repo-local Antigravity skill (`.agents/skills/pack-intake/SKILL.md`):**
  - Auto-triggers when onboarding a new Marvel Champions pack or drafting Stage 1 (`rfc.md`) for a pack spec.
  - Invokes `cargo run -- audit --offline --pack <query> --cards`, guides agent triage of findings into *Goals* vs. `fixtures/audit_overrides.toml`, and builds the 4-bucket card-by-card automation triage table (*Pipeline / Data Must-Haves*, *Setup & Lifecycle Triggers*, *Ergonomic `Shift+A` Candidates*, *Reviewed — Leave Manual*) referencing existing DragnLang primitives (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`, etc.).

### Non-Goals
- Auto-generating DragnLang JSON (`automation.json`, `prompts.json`) or modifying card rules automatically.
- Implementing *Elektra* (`002-elektra`) inside this spec (*Elektra* remains an unimplemented real-world smoke-test target demonstrating expected findings for `63012A`/`63012B`, `Ninja`, and *Double-Cross*).
- Gating `cargo test` on newly-ingested, unimplemented official packs (use `--strict` on demand; `cargo test` validates audit rules via synthetic fixtures and structural tests).
- Requiring 100% automation of every card ability in Marvel Champions.

## 3. Proposal
1. **Pure Audit, Query, & Index Engine (`src/audit.rs`) + TOML Overrides (`fixtures/audit_overrides.toml`):**
   - Implement pure audit functions inspecting loaded Cerebro packs/sets/cards, MarvelCDB cards, compiled `DragnCard` outputs (`DragnCard::from_cerebro_card`), `AuditOverrides::from_toml`, and `PreBuiltDeckIndex::from_pre_built_decks_json`.
   - Implement pack resolution (`--pack <query>` by UUID, pack number, exact name, or unique case-insensitive substring) and grouped `--cards` formatting.
2. **CLI Integration (`src/cli/audit.rs`, `src/cli.rs`, `src/main.rs`):**
   - Add `DragncardsMcCli::Audit(audit::AuditArgs)` supporting `--offline`, `--pack <query>`, `--cards`, and `--strict`.
   - Load `fixtures/audit_overrides.toml` and `json/preBuiltDecks.json` alongside Cerebro + MarvelCDB data, giving zero schema drift from `database` and `decks` generation and failing cleanly with actionable guidance if `json/preBuiltDecks.json` has not been generated yet.
3. **Repo-Local Skill (`.agents/skills/pack-intake/SKILL.md`):**
   - Provide a concise `SKILL.md` with progressive disclosure that invokes `cargo run -- audit --offline --pack <query> --cards` during Stage 1 of any pack RFC, triages false positives into `fixtures/audit_overrides.toml`, and produces the 4-bucket triage table.

### Verification Strategy
- **Synthetic contract & unit tests (`cargo test`):** Assert all 4 checks catch synthetic defects, `AuditOverrides::from_toml` suppresses only overridden entries, `PreBuiltDeckIndex::from_pre_built_decks_json` automatically clears populated set decks and built linked cards, `--pack` matching handles UUID/number/name/ambiguous/missing queries, and `--cards` formats compiled `DragnCard` properties.
- **Real-corpus smoke check:** Run `cargo run -- audit --offline --pack 64 --cards --strict` (*Iron Fist* clean) and `cargo run -- audit --offline --pack 63 --cards` (*Elektra* surfaces `63012A`/`B`, `Ninja`, *Double-Cross*).
- **Skill verification:** Confirm `.agents/skills/pack-intake/SKILL.md` YAML frontmatter, descriptive check names, `fixtures/audit_overrides.toml` guidance, and CLI invocation match the implementation.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Hardcoded Rust allowlist constants in `src/audit.rs` vs. `PreBuiltDeckIndex` (`json/preBuiltDecks.json`) + `fixtures/audit_overrides.toml` | Hardcoded Rust IDs force manual edits to `audit.rs` on every new pack; deriving `linked-or-special-set` from `preBuiltDecks.json` + externalizing reviewed exceptions to TOML keeps `audit.rs` zero-hardcoding | **Selected:** `PreBuiltDeckIndex` + `fixtures/audit_overrides.toml` |
| Single `audit` subcommand (`--pack`, `--cards`, `--strict`) vs. separate `audit` + `pack` subcommands | A single subcommand avoids splitting pack loading and keeps one flag surface for both CI checks and interactive pack dumps | **Selected:** Single `audit` subcommand |
| Soft CLI report + `--strict` exit code vs. hard `cargo test` full-corpus gate | Hard full-corpus gating breaks `cargo test` the moment `make cerebro` pulls a new unimplemented pack (such as *Elektra*) | **Selected:** Soft CLI report + `--strict`; `cargo test` validates audit rules on synthetic fixtures |
| Repo-local `.agents/skills/pack-intake/SKILL.md` vs. baking pack checklist into `AGENTS.md` | Keeps `AGENTS.md` lean and uses Antigravity progressive disclosure so pack checklists only load during pack onboarding | **Selected:** Repo-local skill |

## 5. Open Questions & Risks
- **Open Questions:** None blocking.
- **Risk — Exhaustive `modifier-coverage` text matching:** Broad phrase matching (`"hand size"`, identity `"hit point"`) can match non-modifier cards; **mitigated** by agent review during Stage 1 pack intake and explicit `[[override]]` entries with `reason` in `fixtures/audit_overrides.toml`.
- **Risk — Stale or missing `json/preBuiltDecks.json`:** Because `json/preBuiltDecks.json` is gitignored, `cli/audit.rs` checks for it explicitly and instructs running `cargo run -- decks --offline` first if missing.
