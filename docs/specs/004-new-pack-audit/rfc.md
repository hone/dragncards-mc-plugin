---
status: idea
updated: 2026-12-15
---

# RFC: Automated New-Pack Ingestion Audit (`004-new-pack-audit`)

## 1. Problem Statement
When new official Marvel Champions packs arrive in Cerebro and MarvelCDB, subtle ingestion gaps currently have to be caught by manual inspection across thousands of JSON lines. During the *Iron Fist*, *Elektra*, and *Shadowland* intake alone, manual review was required to catch:

- **Unparsed modifier text:** *Helpful Bystander* (`64013`, `"Your hero gets +1 hand size."`) silently returned `None` from `rules.rs` because the phrasing lacked `"while in hero form"`.
- **Lettered-ID / dual-art / `CardBack` traps:** *Elektra's Sai* (`63012A` / `63012B` sharing one `CerebroCard` with two `UniqueArt` printings) collided on UUID and misclassified as `CardBack::MultiSided` unless added to `database.rs` allowlists (same historical trap as *Suggestion* `61033` and *Firecracker* `47007`).
- **Missing MarvelCDB mappings:** Lettered pack positions (like `12A`/`12B`) silently logged `Missing from marvelcdb` and fell back to `quantity: 1` instead of surfacing a hard discrepancy.
- **New Cerebro schema enums & unmapped sets:** `Dark Protégé` (`Special Set`) broke `sets.json` deserialization, and new `Supplementary` / `Special` sets (`Ninja`) or `Linked (...)` cards (*Double-Cross* treacheries `63035`–`63037`, *Dark Protégé* `65018`–`65027`) require explicit handling in `decks.rs` / `automation.json`.

Without automated checks, every future pack risks shipping silent omissions or broken deck imports.

## 2. Goals & Non-Goals
### Goals
- Provide a deterministic audit check over refreshed `fixtures/cerebro/*` and `fixtures/marvelcdb.json` that surfaces candidate gaps for new packs automatically.
- Cover the high-signal failure classes observed in practice:
  1. **Unparsed modifier text:** Official cards whose `Rules` mention `"hand size"` or `"hit points"` (or other parsed TSV properties) yet parse to `None` and are not in a documented exception allowlist (e.g., dynamic cards like *Iron Man* `01029A` or non-modifier mentions like *Split Personality* `01025`).
  2. **Non-numeric ID / multi-printing collisions:** Printings with lettered `Id` or `ArtificialId` that collide on `database_id` or resolve to `CardBack::MultiSided` despite being single-sided `Ally`/`Event`/`Upgrade`/`Treachery`/`Support` cards.
  3. **MarvelCDB mapping gaps:** Official hero/player pack cards whose derived `marvelcdb_id` is absent from `fixtures/marvelcdb.json` when other cards from that pack exist in MarvelCDB.
  4. **Unhandled `Linked (...)` cards & `Supplementary` / `Special` sets:** Cards with `Linked (` rules text or `Supplementary`/`Special` sets that lack explicit handling or an acknowledged allowlist entry.
- Keep the exception allowlist explicit, reviewable, and co-located with the audit rules so intentional exclusions are self-documenting.

### Non-Goals
- Auto-generating DragnLang JSON (`automation.json`, `prompts.json`) or guessing game rules from raw card text.
- Requiring 100% automation of every card ability in Marvel Champions (this audit targets data-pipeline completeness and known automation hooks, not arbitrary card-effect scripting).

## 3. Proposal
1. **Audit Module + CLI / Test Entrypoint:**
   - Extract pure audit functions in `src/` (e.g., `src/audit.rs` or `dragncards-mc audit`) that inspect the loaded Cerebro cards/sets/packs, MarvelCDB data, generated `DragnCard` outputs, and allowlist tables.
   - Maintain explicit allowlist slices/maps with brief one-line reasons (e.g., `"01025": "draws to printed hand size, not a modifier"`, `"01029A": "dynamic Tech count, handled by gameRules"`).
2. **Core Audit Rules:**
   - **Rule A — Modifier coverage:** Flag any official card matching `hand size` / `hit points` regexes whose corresponding TSV modifier field is `None` unless allowlisted.
   - **Rule B — Lettered-ID & `database_id` uniqueness:** Flag any two distinct `ArtificialId`s / `CardBack::Player` / `CardBack::Encounter` cards producing the same `database_id`, or any single-sided card type (`Upgrade`, `Event`, `Ally`, `Support`, `Treachery`, `Attachment`, `Minion`, `Side Scheme`) whose `card_back` resolved to `CardBack::MultiSided`.
   - **Rule C — MarvelCDB parity:** For any official pack that has at least 1 matching card in `fixtures/marvelcdb.json`, flag cards in that pack whose derived `marvelcdb::card_id` is missing from MarvelCDB.
   - **Rule D — `Linked (...)` & special sets:** Flag `Supplementary` / `Special` sets and `Linked (...)` cards not registered in a known-handled or intentionally-deferred set.
3. **Workflow Integration:**
   - Expose findings as both a `dragncards-mc audit --offline` CLI report (usable right after `make cerebro && make marvelcdb`) and/or a `cargo test` invariant once existing packs' allowlists are baselined.

### Verification Strategy
- **Synthetic & fixture regression tests:** Unit-test each audit rule with synthetic cards mirroring *Helpful Bystander* (`64013`), *Elektra's Sai* (`63012A`/`63012B`), a missing MarvelCDB mapping, and an unhandled `Linked (...)` card, asserting the audit catches each one.
- **Full-corpus baseline run:** Run the audit against the complete official `fixtures/cerebro/` + `fixtures/marvelcdb.json` snapshot and confirm zero unexplained violations once known historical exceptions are allowlisted.

## 4. Explored Alternatives & Trade-offs
| Alternative | Trade-offs | Decision |
| :--- | :--- | :--- |
| Fail `cargo test` immediately on any new Cerebro card vs standalone `dragncards-mc audit` subcommand | Failing `cargo test` guarantees nothing slips past CI, but breaks tests the moment `make cerebro` runs before allowlists are updated | **Open Question** (likely split hard invariants like duplicate `database_id` in `cargo test`, and soft new-pack checklists in `dragncards-mc audit`) |
| Hardcode card IDs in Rust vs external TOML/JSON allowlist | Rust constants are checked at compile time and grep-friendly alongside `database.rs` | **Proposed:** Keep allowlists in Rust with inline comments, revisit if list grows large |

## 5. Open Questions & Risks
- **Open Question:** Should all 4 audit rules gate `cargo test` (requiring allowlist updates alongside `make cerebro`), or should `cargo test` enforce structural invariants (Rule B) while `dragncards-mc audit` prints an interactive checklist for Rules A, C, and D?
- **Risk:** Overly broad text heuristics (e.g., `"hand size"`) can produce false positives on cards that merely reference hand size in an event effect (*Split Personality*, *Ticket to the Multiverse*); mitigate with tighter phrase patterns plus a concise documented allowlist.
