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
- **Pure audit & pack-inspection engine (`src/audit.rs`):** Cover four deterministic rules with concise, documented Rust allowlists:
  1. **Rule A — Modifier coverage:** Flag official cards with identity hand-size or identity hit-point modifier phrasing whose corresponding `DragnCard` modifier fields parse to `None`, unless allowlisted (e.g., dynamic cards like *Iron Man* `01029A` or non-modifier mentions like *Split Personality* `01025`).
  2. **Rule B — Lettered-ID, `database_id` uniqueness, & `CardBack` sanity:** Flag duplicate `database_id`s across distinct single-sided `ArtificialId` printings, or single-sided card types (`Ally`, `Event`, `Upgrade`, `Support`, `PlayerSideScheme`, `Resource`, `Treachery`, `Attachment`, `Minion`, `Obligation`, `SideScheme`) resolving to `CardBack::MultiSided` unless they are legitimate double-sided `A`/`B` pairs or allowlisted.
  3. **Rule C — MarvelCDB parity:** For any official pack with at least 1 card in `fixtures/marvelcdb.json`, flag printings whose derived `marvelcdb::card_id` is absent from MarvelCDB.
  4. **Rule D — `Linked (...)` cards & `Supplementary` / `Special` sets:** Flag `Linked (` rules text and `Supplementary` / `Special` sets not registered in a known-handled list.
- **Single Rust CLI subcommand (`dragncards-mc audit`):**
  - `dragncards-mc audit [--offline] [--pack <query>] [--cards] [--strict]`
  - `--pack <query>` resolves by pack number (`63`), case-insensitive name substring (`elektra`), or pack UUID, returning a clear error on zero or ambiguous matches.
  - `--cards` dumps every card in the matched pack(s) with IDs, printings (`UniqueArt`/lettered positions), set, type, rules text, compiled `DragnCard` properties (`database_id`, `card_back`, modifiers, `uses`, `toughness`, `permanent`, `starting`, `victory`), MarvelCDB match status, and inline audit flags.
  - Exits `0` by default (soft interactive report so `make cerebro` for an unimplemented pack like *Elektra* does not break workflows); `--strict` exits non-zero when any un-allowlisted finding is present.
- **Repo-local Antigravity skill (`.agents/skills/pack-intake/SKILL.md`):**
  - Auto-triggers when onboarding a new Marvel Champions pack or drafting Stage 1 (`rfc.md`) for a pack spec.
  - Invokes `cargo run -- audit --offline --pack <query> --cards` (no separate Python script or standalone binary needed).
  - Guides the 4-bucket card-by-card automation triage table (*Pipeline / Data Must-Haves*, *Setup & Lifecycle Triggers*, *Ergonomic `Shift+A` Candidates*, *Reviewed — Leave Manual*) referencing existing DragnLang primitives (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`, etc.), capturing accepted items in *Goals* and declined items in *Non-Goals*.

### Non-Goals
- Auto-generating DragnLang JSON (`automation.json`, `prompts.json`) or modifying card rules automatically.
- Implementing *Elektra* (`002-elektra`) inside this spec (*Elektra* remains an unimplemented real-world smoke-test target demonstrating expected findings for `63012A`/`63012B`, `Ninja`, and *Double-Cross*).
- Gating `cargo test` on newly-ingested, unimplemented official packs (use `--strict` on demand; `cargo test` validates audit rules via synthetic fixtures and structural tests).
- Requiring 100% automation of every card ability in Marvel Champions.

## 3. Proposal
1. **Pure Audit, Query, & Card-Dump Engine (`src/audit.rs`):**
   - Implement pure audit functions inspecting loaded Cerebro packs/sets/cards, MarvelCDB cards, compiled `DragnCard` outputs (`DragnCard::from_cerebro_card`), and documented Rust allowlists with inline comments explaining intentional exclusions.
   - Implement pack resolution (`--pack <query>` by pack number, case-insensitive name substring, or UUID, failing clearly on 0 or >1 matches) and structured `--cards` formatting showing raw Cerebro metadata alongside compiled `DragnCard` properties and inline rule findings.
2. **CLI Integration (`src/cli/audit.rs`, `src/cli.rs`, `src/main.rs`):**
   - Add `DragncardsMcCli::Audit(audit::AuditArgs)` supporting `--offline`, `--pack <query>`, `--cards`, and `--strict`.
   - Reuse the real `DragnCard::from_cerebro_card` pipeline so the audit and `--cards` dump have zero schema drift from `database` and `decks` generation.
   - Exit `0` by default for interactive inspection, and exit non-zero under `--strict` whenever any un-allowlisted finding remains.
3. **Repo-Local Skill (`.agents/skills/pack-intake/SKILL.md`):**
   - Provide a concise `SKILL.md` with progressive disclosure that invokes `cargo run -- audit --offline --pack <query> --cards` during Stage 1 of any pack RFC.
   - Walk through the 4-bucket triage table (*Pipeline / Data Must-Haves*, *Setup & Lifecycle Triggers*, *Ergonomic `Shift+A` Candidates*, *Reviewed — Leave Manual*) against existing DragnLang primitives (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`, etc.) and record accepted vs. declined choices in `rfc.md` *Goals* and *Non-Goals*.

### Verification Strategy
- **Synthetic contract & unit tests (`cargo test`):** Assert Rules A–D catch synthetic defects (mirroring *Helpful Bystander* `64013`, *Elektra's Sai* `63012A`/`63012B`, missing MarvelCDB ID, unhandled `Linked (` / `Supplementary` set), allowlist entries suppress cleanly, `--pack` matching handles number/name/UUID/ambiguous/missing queries, and `--cards` formats compiled `DragnCard` properties.
- **Real-corpus smoke check:** Run `cargo run -- audit --offline --pack 63 --cards` (*Elektra*) and `cargo run -- audit --offline --pack 64 --cards` (*Iron Fist*) to verify *Elektra* surfaces its known pending gaps (`63012A`/`B`, `Ninja`, *Double-Cross*) while *Iron Fist* audits clean.
- **Skill verification:** Confirm `.agents/skills/pack-intake/SKILL.md` YAML frontmatter and CLI invocation match the implemented `dragncards-mc audit` subcommand.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Single `audit` subcommand (`--pack`, `--cards`, `--strict`) vs. separate `audit` + `pack` subcommands | A single subcommand avoids splitting pack loading and keeps one flag surface for both CI checks and interactive pack dumps | **Selected:** Single `audit` subcommand |
| Rust subcommand on `dragncards-mc` vs. standalone Python script / separate Rust binary | A standalone script drifts from `rules.rs` and `database.rs`; putting it in `dragncards-mc` runs the real `DragnCard::from_cerebro_card` pipeline directly | **Selected:** Subcommand on `dragncards-mc` |
| Soft CLI report + `--strict` exit code vs. hard `cargo test` full-corpus gate | Hard full-corpus gating breaks `cargo test` the moment `make cerebro` pulls a new unimplemented pack (such as *Elektra*) | **Selected:** Soft CLI report + `--strict`; `cargo test` validates audit rules on synthetic fixtures |
| Repo-local `.agents/skills/pack-intake/SKILL.md` vs. baking pack checklist into `AGENTS.md` | Keeps `AGENTS.md` lean and uses Antigravity progressive disclosure so pack checklists only load during pack onboarding | **Selected:** Repo-local skill |
| Rust allowlists with inline comments vs. external TOML/JSON allowlist | Rust constants are compile-time checked and grep-friendly alongside `database.rs` | **Selected:** Rust constants with inline comments |

## 5. Open Questions & Risks
- **Open Questions:** None blocking; Stage 1 approved and ready for Stage 2 (`spec.md`).
- **Risk — Rule A false positives on non-modifier text:** Broad phrase matches (e.g., `"hand size"` or `"hit points"`) can match event effects or minion attachments; **mitigated** by narrowing regexes to identity-targeted modifier phrasing plus a documented Rust allowlist for intentional exceptions (*Iron Man* `01029A`, *Split Personality* `01025`, etc.).
- **Risk — Rule B false positives on legitimate double-sided cards:** Double-sided `Upgrade`, `Support`, `Attachment`, or `SideScheme` cards (e.g., *Basic/Improved* campaign upgrades `04159A`/`04159B`) legitimately use `CardBack::MultiSided`; **mitigated** by distinguishing a single `CerebroCard` with multiple `UniqueArt` printings or unpaired lettered IDs from legitimate two-card `A`/`B` double-sided pairs.
