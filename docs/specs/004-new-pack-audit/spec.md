# System Specification: Automated New-Pack Ingestion Audit & Intake Skill (`004-new-pack-audit`)

## 1. File Path Manifest
### Create
- `src/audit.rs` (pure audit engine, pack query resolver, documented allowlists, and `--cards` report formatting)
- `src/cli/audit.rs` (`clap::Args` CLI shell for `dragncards-mc audit`)
- `.agents/skills/pack-intake/SKILL.md` (repo-local Antigravity skill for Stage 1 card-by-card pack RFC triage)
- `tests/new_pack_audit_contract.rs` (Stage 3 contract tests covering `INV-1` through `INV-8`; locked read-only during Stage 4)

### Modify
- `src/lib.rs` (export `pub mod audit;`)
- `src/cli.rs` (register `pub mod audit;` and `DragncardsMcCli::Audit(audit::AuditArgs)`)
- `src/main.rs` (dispatch `DragncardsMcCli::Audit(args)` to `cli::audit::execute(args).await`)
- `src/cerebro.rs` (add `#[derive(Clone, Debug)]` to `Pack` and `PackType`)
- `src/marvelcdb.rs` (add `#[derive(Clone, Debug)]` to `Card` and `TypeCode`)
- `src/rules.rs` (add `CardType::is_single_sided` and `fmt::Display for CardType`)
- `src/dragncards/database.rs` (implement `fmt::Display` for `CardBack`)
- `src/cli/decks.rs` (expose shared `pub(crate)` set UUID and linked card ID constants)
- `docs/ARCHITECTURE.md` (update repository layout & CLI pipeline summary at Stage 4 completion)

## 2. Public Contract & Internal Design

### Public Interfaces (Contract)
- **Seam & Dependency Discipline:** Zero new external dependencies (`Cargo.toml` unchanged). Follows Functional Core / Imperative Shell: `src/audit.rs` accepts borrowed slices (`&[Pack]`, `&[Set]`, `&[CerebroCard]`, `&[marvelcdb::Card]`) directly with zero I/O and no redundant repository or loader trait seam (Deletion Test passed: `src/audit.rs` hides all 4 audit rules, compiled `DragnCard` inspection, documented allowlists, pack resolution, and `--cards` formatting behind two pure entrypoints). `src/cli/audit.rs` serves as the thin async CLI shell handling fixture/API loading, stdout printing, and `--strict` exit status.

#### A. Pure Audit & Pack Inspection Contract (`src/audit.rs`)
```rust
use crate::{
    cerebro::{Card as CerebroCard, Pack, Set},
    dragncards::database::CardBack,
    marvelcdb,
};
use std::fmt;
use uuid::Uuid;

/// Deterministic ingestion audit rules evaluated over official Cerebro and MarvelCDB data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditRule {
    /// Rule A: Identity hand-size or hit-point modifier text that parsed to `None`.
    ModifierCoverage,
    /// Rule B: Duplicate `database_id` across distinct printings or unpaired single-sided `MultiSided` cards.
    LetteredIdAndCardBack,
    /// Rule C: Missing MarvelCDB parity entry for a pack already present in MarvelCDB.
    MarvelcdbParity,
    /// Rule D: Unhandled `Linked (...)` card rules or `Supplementary` / `Special` sets.
    LinkedOrSpecialSet,
}

impl fmt::Display for AuditRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A single actionable audit discrepancy surfaced for an official card, printing, or set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditFinding {
    /// Rule that triggered the finding.
    pub rule: AuditRule,
    /// Pack number (e.g., `"63"`) owning the subject.
    pub pack_number: String,
    /// Pack display name (e.g., `"Elektra"`).
    pub pack_name: String,
    /// Subject identifier (e.g., printing `ArtificialId`, card `Id`, or set `Uuid`).
    pub subject_id: String,
    /// Subject display name (card or set name).
    pub subject_name: String,
    /// Concise human-readable explanation of the discrepancy.
    pub message: String,
}

/// Metadata identifying a pack matched by `--pack` or included in a full-corpus audit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchedPack {
    /// Cerebro pack UUID.
    pub id: Uuid,
    /// Cerebro pack number string (e.g., `"63"`).
    pub number: String,
    /// Cerebro pack name.
    pub name: String,
}

/// Compiled card/printing view combining Cerebro metadata, `DragnCard` outputs, MarvelCDB status, and inline findings.
#[derive(Clone, Debug, PartialEq)]
pub struct PackCardSummary {
    /// Pack number containing this printing.
    pub pack_number: String,
    /// Pack name containing this printing.
    pub pack_name: String,
    /// Base Cerebro card ID (`Card::id`).
    pub cerebro_id: String,
    /// Printing artificial ID (`Printing::artificial_id`).
    pub artificial_id: String,
    /// Compiled DragnCards UUID (`DragnCard::database_id`).
    pub database_id: Uuid,
    /// Derived MarvelCDB lookup ID (`DragnCard::marvelcdb_id`).
    pub marvelcdb_id: String,
    /// Whether `marvelcdb_id` exists in the provided MarvelCDB corpus.
    pub marvelcdb_present: bool,
    /// Card name.
    pub name: String,
    /// Optional card subname / alter-ego subtitle.
    pub subname: Option<String>,
    /// Card type display name.
    pub card_type: String,
    /// Optional Cerebro set name.
    pub set_name: Option<String>,
    /// Optional Cerebro set type display name.
    pub set_type: Option<String>,
    /// Compiled DragnCards back classification.
    pub card_back: CardBack,
    /// Whether this printing uses unique artwork (`Printing::unique_art`).
    pub unique_art: bool,
    /// Raw Cerebro card rules text, if any.
    pub rules: Option<String>,
    /// Parsed printed identity hand size.
    pub hand_size: Option<u32>,
    /// Parsed hero-form hand size modifier.
    pub hero_hand_size_modifier: Option<i32>,
    /// Parsed alter-ego-form hand size modifier.
    pub alter_ego_hand_size_modifier: Option<i32>,
    /// Parsed global hand size modifier.
    pub global_hand_size_modifier: Option<i32>,
    /// Parsed identity hit points modifier.
    pub identity_hit_points_modifier: Option<i32>,
    /// Parsed `Uses (N ...)` count.
    pub uses: Option<usize>,
    /// Parsed `Toughness.` keyword flag.
    pub toughness: bool,
    /// Parsed `Permanent.` keyword flag.
    pub permanent: bool,
    /// Parsed `Starting.` keyword flag.
    pub starting: bool,
    /// Parsed `Victory N.` value.
    pub victory: Option<i64>,
    /// Findings specifically attached to this card or printing.
    pub findings: Vec<AuditFinding>,
}

/// Complete deterministic output of an ingestion audit run.
#[derive(Clone, Debug, PartialEq)]
pub struct AuditReport {
    /// Official packs audited (all official packs or the matched `--pack` subset).
    pub matched_packs: Vec<MatchedPack>,
    /// Deterministically sorted audit findings across all active rules.
    pub findings: Vec<AuditFinding>,
    /// Compiled card/printing summaries when `AuditOptions::include_cards` is enabled (empty otherwise).
    pub cards: Vec<PackCardSummary>,
}

impl AuditReport {
    /// Returns `true` when zero un-allowlisted findings were reported.
    pub fn is_clean(&self) -> bool {
        todo!()
    }

    /// Formats a deterministic plain-text report summarizing findings and, when `include_cards` is `true`, each printing's compiled properties.
    pub fn format_text(&self, include_cards: bool) -> String {
        todo!()
    }
}

/// Configuration controlling scope and detail level for `run_audit`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditOptions {
    /// Optional pack selector (UUID, pack number, or case-insensitive name/substring).
    pub pack_query: Option<String>,
    /// When `true`, populates `AuditReport::cards` with per-printing `PackCardSummary` records.
    pub include_cards: bool,
}

/// Errors returned while resolving `--pack` queries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditError {
    /// No official non-deleted pack matched the supplied query.
    PackNotFound(String),
    /// Multiple official non-deleted packs matched an ambiguous substring query.
    AmbiguousPack {
        /// Original user query.
        query: String,
        /// Candidate packs formatted for error reporting.
        matches: Vec<String>,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for AuditError {}

/// Resolves an official non-deleted pack query by exact UUID, pack number, exact case-insensitive name, or unique case-insensitive substring.
pub fn resolve_packs<'a>(packs: &'a [Pack], query: &str) -> Result<Vec<&'a Pack>, AuditError> {
    todo!()
}

/// Runs deterministic ingestion audit rules (A–D) over the provided Cerebro and MarvelCDB slices.
pub fn run_audit(
    packs: &[Pack],
    sets: &[Set],
    cards: &[CerebroCard],
    marvelcdb_cards: &[marvelcdb::Card],
    options: &AuditOptions,
) -> Result<AuditReport, AuditError> {
    todo!()
}
```

#### B. CLI Subcommand Contract (`src/cli/audit.rs`, `src/cli.rs`, `src/main.rs`)
```rust
#[derive(clap::Args)]
pub struct AuditArgs {
    /// Read from committed offline fixtures instead of live Cerebro/MarvelCDB APIs.
    #[arg(long, default_value_t = false)]
    pub offline: bool,
    /// Scope the audit (and optional --cards dump) to a single pack by number, name substring, or UUID.
    #[arg(long)]
    pub pack: Option<String>,
    /// Print every card/printing in the matched pack(s) with compiled DragnCard fields and inline findings.
    #[arg(long, default_value_t = false)]
    pub cards: bool,
    /// Exit non-zero if any un-allowlisted audit finding is present.
    #[arg(long, default_value_t = false)]
    pub strict: bool,
}

/// Executes the `dragncards-mc audit` subcommand.
pub async fn execute(args: AuditArgs) {
    todo!()
}
```
- `src/cli.rs` adds `pub mod audit;` and `DragncardsMcCli::Audit(audit::AuditArgs)`.
- `src/main.rs` dispatches `DragncardsMcCli::Audit(args) => cli::audit::execute(args).await`.

#### C. Ergonomic Test Derives & Shared Domain Helpers (`src/cerebro.rs`, `src/marvelcdb.rs`, `src/rules.rs`, `src/dragncards/database.rs`, `src/cli/decks.rs`)
- Add `#[derive(Clone, Debug)]` to `cerebro::Pack`, `cerebro::PackType`, `marvelcdb::Card`, and `marvelcdb::TypeCode`.
- Add `CardType::is_single_sided(&self) -> bool` (exhaustive `match` covering all 14 single-sided card types: `Ally`, `Attachment`, `Event`, `EvidenceMeans`, `EvidenceMotive`, `EvidenceOpportunity`, `Minion`, `Obligation`, `PlayerSideScheme`, `Resource`, `SideScheme`, `Support`, `Treachery`, `Upgrade`) and `impl fmt::Display for CardType` in `src/rules.rs`.
- Implement `fmt::Display` for `CardBack` in `src/dragncards/database.rs` (`multi_sided`, `encounter`, `player`, `villain`).
- Expose existing set UUID and linked card ID constants in `src/cli/decks.rs` as `pub(crate)` for reuse in `src/audit.rs`.

#### D. Repo-Local Skill Contract (`.agents/skills/pack-intake/SKILL.md`)
- Valid YAML frontmatter containing `name: pack-intake` and a non-empty `description` triggering on new Marvel Champions pack onboarding or Stage 1 (`rfc.md`) drafting for a pack spec.
- Directs the agent to execute `cargo run -- audit --offline --pack <query> --cards` (or `--offline` across all packs) as the source of truth.
- Defines the 4-bucket card-by-card automation triage table (*Pipeline / Data Must-Haves*, *Setup & Lifecycle Triggers*, *Ergonomic `Shift+A` Candidates*, *Reviewed — Leave Manual*).
- References the repo's existing DragnLang primitives (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`) and instructs recording accepted items under *Goals* and declined items under *Non-Goals* in `rfc.md`.

### Internal Module Design (Non-Contract Blueprint)
- **`src/audit.rs`:**
  - **Scope Filtering:** Audits only `official && !deleted` packs and cards (`!deleted` and `official` sets), matching `database` and `decks` ingestion behavior.
  - **Rule A (Identity Modifier Coverage):** Compiles identity-targeted modifier regexes (`hand size` phrases and `you get [+-]\d+ hit point` / `your (?:hero|alter-ego|identity) gets [+-]\d+ hit point` phrases). When a card matches while its compiled `hero_hand_size_modifier`, `alter_ego_hand_size_modifier`, `global_hand_size_modifier` (for hand size) or `identity_hit_points_modifier` (for HP) is `None`, checks a documented Rust allowlist (`MODIFIER_ALLOWLIST`) with one-line reasons (e.g., `"01025"` *Split Personality*, `"01029A"` *Iron Man* dynamic Tech, non-identity/ally HP cards) before emitting `AuditRule::ModifierCoverage`.
  - **Rule B (Lettered-ID, `database_id` Uniqueness, & `CardBack` Sanity):** Evaluates compiled `DragnCard` outputs to detect three distinct structural traps without false-positiving on legitimate double-sided `A`/`B` pairs (such as `04159A`/`04159B`):
    1. Multiple printings of the *same* `CerebroCard` sharing an identical `database_id` (e.g., *Elektra's Sai* `63012A`/`63012B` before `database.rs` allowlisting).
    2. More than two distinct `CerebroCard`s colliding on the same `database_id` (catching unhandled 3+ variant lettered sets like `A`/`B`/`C`).
    3. Any single-sided card type (`CardType::is_single_sided`, covering `Ally`, `Attachment`, `Event`, `EvidenceMeans`/`Motive`/`Opportunity`, `Minion`, `Obligation`, `PlayerSideScheme`, `Resource`, `SideScheme`, `Support`, `Treachery`, `Upgrade`) resolving to `CardBack::MultiSided` when it is **not** part of a two-card `A`/`B` pair on the same numeric base ID.
  - **Rule C (MarvelCDB Parity):** Builds a `HashSet<&str>` of `marvelcdb::Card::code` and a per-pack presence check (`pack_has_marvelcdb`). Only packs with at least one matching card in `marvelcdb_cards` (avoiding false positives for unreleased/unindexed packs) have missing `marvelcdb_id` printings flagged.
  - **Rule D (`Linked (...)` & `Supplementary` / `Special` Sets):** Flags cards containing `"Linked ("` in `rules` whose `cerebro_id` is not in `HANDLED_LINKED_CARD_IDS`, and flags `SetType::Supplementary` or `SetType::Special` sets in the audited scope whose `Uuid` is not in `HANDLED_SPECIAL_SET_IDS`.
  - **Deterministic Ordering & Formatting:** Sorts `matched_packs` by `(number, name)`, `findings` by `(pack_number, subject_id, rule, message)`, and `cards` by `(pack_number, artificial_id, name)`. `format_text(include_cards)` renders a clean header, per-rule finding summary, and (when `include_cards` is true) grouped pack/set card entries with rules text, compiled `DragnCard` properties, MarvelCDB status, and inline findings.
- **`src/cli/audit.rs`:**
  - Concurrently fetches Cerebro packs, sets, cards, and MarvelCDB cards via `tokio::join!` using `Some(args.offline)`.
  - Invokes `audit::run_audit(&packs, &sets, &cards, &marvelcdb_cards, &AuditOptions { pack_query: args.pack, include_cards: args.cards })`.
  - Prints errors to stderr and calls `std::process::exit(1)` on `AuditError`, or prints `report.format_text(args.cards)` to stdout and exits `1` when `args.strict && !report.is_clean()`.
- **`docs/ARCHITECTURE.md`:**
  - Updated at Stage 4 completion to describe `src/audit.rs`, `src/cli/audit.rs`, `dragncards-mc audit`, and `.agents/skills/pack-intake/SKILL.md`.

## 3. Invariants & Safety Constraints
- **INV-1 (Rule A — Identity modifier coverage & allowlist):** Official cards with identity hand-size or hit-point modifier phrasing whose parsed `DragnCard` modifier fields are `None` emit `AuditRule::ModifierCoverage` unless listed in the documented Rust allowlist; cards whose modifiers parse (e.g., *Helpful Bystander* `64013`) and allowlisted exceptions (*Iron Man* `01029A`, *Split Personality* `01025`) pass cleanly.
- **INV-2 (Rule B — Lettered-ID collisions & unpaired `MultiSided`):** Distinct printings of the same `CerebroCard` sharing a `database_id` (mirroring *Elektra's Sai* `63012A`/`63012B`), >2-card `database_id` collisions, and unpaired single-sided `CardBack::MultiSided` cards emit `AuditRule::LetteredIdAndCardBack`; legitimate two-card `A`/`B` pairs (`04159A`/`04159B`) and `database.rs`-allowlisted multi-art cards do not false-positive.
- **INV-3 (Rule C — MarvelCDB parity):** Official packs with ≥1 card present in `marvelcdb_cards` emit `AuditRule::MarvelcdbParity` for any printing whose `marvelcdb_id` is absent from `marvelcdb_cards`; packs with zero cards in `marvelcdb_cards` are skipped without false positives.
- **INV-4 (Rule D — `Linked (...)` & `Supplementary`/`Special` sets):** Unhandled `"Linked ("` cards and unhandled `SetType::Supplementary` / `SetType::Special` sets in the audited scope emit `AuditRule::LinkedOrSpecialSet`; registered handled cards/sets pass cleanly.
- **INV-5 (Pack query resolution & `--cards` dump determinism):** `resolve_packs` resolves exact UUID → pack number → exact case-insensitive name → unique case-insensitive substring, returning `AuditError::PackNotFound` on 0 matches and `AuditError::AmbiguousPack` on >1 matches; `run_audit` with `include_cards: true` emits deterministic sorted `PackCardSummary` records containing compiled `DragnCard` fields, MarvelCDB status, and inline findings, and `format_text(true)` surfaces them cleanly.
- **INV-6 (Thread-safety & purity):** All exported types in `src/audit.rs` (`AuditRule`, `AuditFinding`, `MatchedPack`, `PackCardSummary`, `AuditReport`, `AuditOptions`, `AuditError`) implement `Send + Sync` (verified at compile time), and `run_audit` performs no filesystem/network I/O and yields identical output across repeated invocations.
- **INV-7 (Offline corpus smoke baseline):** Against committed `fixtures/cerebro/*` and `fixtures/marvelcdb.json`, `run_audit` scoped to pack `64` (*Iron Fist*) returns `is_clean() == true` (`0` findings), while `run_audit` scoped to pack `63` (*Elektra*) surfaces the expected pending gaps (`63012A`/`63012B` Rules B & C, `Ninja` Rule D, and `63035`–`63037` Rule D).
- **INV-8 (Repo-local `pack-intake` skill contract):** `.agents/skills/pack-intake/SKILL.md` exists with valid YAML frontmatter (`name: pack-intake` and non-empty `description`), instructs running `cargo run -- audit --offline --pack <query> --cards`, defines the 4-bucket triage table, and references reusable DragnLang primitives (`DISCARD_UNTIL`, `SHUFFLE_TOP_N_CARDS`, `onDiscardActionList`, `TOGGLE_PLAYER_DECK_2`).

## 4. Verification Targets
- **Contract Test Target:** `tests/new_pack_audit_contract.rs` (against `dragncards_mc::audit` + offline fixtures + `.agents/skills/pack-intake/SKILL.md`) covering `INV-1` through `INV-8` (including compile-time `assert_send_sync` for `INV-6`).
- **Verification Commands:**
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test` (use `BypassSandbox: true` if `~/.cargo/registry/src/` is read-only in sandbox)
  - `cargo run -- audit --offline --pack 64 --cards` (verifies *Iron Fist* clean)
  - `cargo run -- audit --offline --pack 63 --cards` (verifies *Elektra* surfaces pending gaps)
  - `/var/home/hone/Projects/agents/dev-skills/plugins/gwen/bin/gwen verify-skills AGENTS.md docs/`
