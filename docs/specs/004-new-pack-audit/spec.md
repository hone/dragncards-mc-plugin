# System Specification: Automated New-Pack Ingestion Audit & Intake Skill (`004-new-pack-audit`)

## 1. File Path Manifest
### Create
- `src/audit.rs` (zero-hardcoding pure audit engine, `AuditOverrides`, `PreBuiltDeckIndex`, pack query resolver, and `--cards` formatting)
- `src/cli/audit.rs` (`clap::Args` CLI shell for `dragncards-mc audit`)
- `fixtures/audit_overrides.toml` (external reviewed `[[override]]` suppressions with `check`, `subject`, `reason`)
- `.agents/skills/pack-intake/SKILL.md` (repo-local Antigravity skill for Stage 1 card-by-card pack RFC triage)
- `tests/new_pack_audit_contract.rs` (contract tests covering `INV-1` through `INV-8`)

### Modify
- `src/lib.rs` (export `pub mod audit;`)
- `src/cli.rs` (register `pub mod audit;` and `DragncardsMcCli::Audit(audit::AuditArgs)`)
- `src/main.rs` (dispatch `DragncardsMcCli::Audit(args)` to `cli::audit::execute(args).await`)
- `src/cerebro.rs` (add `#[derive(Clone, Debug)]` to `Pack` and `PackType`)
- `src/marvelcdb.rs` (add `#[derive(Clone, Debug)]` to `Card` and `TypeCode`)
- `src/rules.rs` (add `CardType::is_single_sided` and `fmt::Display for CardType`)
- `src/dragncards/database.rs` (implement `fmt::Display` for `CardBack`)
- `docs/ARCHITECTURE.md` (document `src/audit.rs`, `src/cli/audit.rs`, `fixtures/audit_overrides.toml`, and `.agents/skills/pack-intake/SKILL.md`)

## 2. Public Contract & Internal Design

### Public Interfaces (Contract)
- **Seam & Dependency Discipline:** Zero new external dependencies (`Cargo.toml` unchanged; uses existing `serde`, `serde_json`, `toml`, `regex`, `uuid`). Follows Functional Core / Imperative Shell: `src/audit.rs` performs zero I/O and operates purely over borrowed slices plus parsed `AuditOverrides` and `PreBuiltDeckIndex` inputs, while `src/cli/audit.rs` handles async/filesystem loading, stdout output, and exit status.

#### A. Pure Audit & Pack Inspection Contract (`src/audit.rs`)
```rust
use crate::{
    cerebro::{Card as CerebroCard, Pack, Set, SetType},
    dragncards::database::CardBack,
    marvelcdb,
    rules::CardType,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fmt,
};
use uuid::Uuid;

/// Deterministic ingestion audit checks evaluated over official Cerebro, MarvelCDB, and compiled plugin data.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum AuditRule {
    /// Identity hand-size or hit-point modifier text that parsed to `None`.
    ModifierCoverage,
    /// Duplicate `database_id` across distinct printings or unpaired single-sided `MultiSided` cards.
    #[serde(rename = "lettered-id-card-back")]
    LetteredIdAndCardBack,
    /// Missing MarvelCDB parity entry for a pack already present in MarvelCDB.
    MarvelcdbParity,
    /// Unbuilt `Supplementary` / `Special` sets or `Linked (...)` cards absent from `preBuiltDecks.json`.
    LinkedOrSpecialSet,
}

impl fmt::Display for AuditRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A single reviewed suppression entry loaded from `fixtures/audit_overrides.toml`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct AuditOverride {
    /// Check whose finding should be suppressed.
    pub check: AuditRule,
    /// Card `Id`, printing `ArtificialId`, or set `Uuid` matching the finding's subject.
    pub subject: String,
    /// Human explanation justifying why this finding is not affected or intentionally skipped.
    pub reason: String,
}

/// Collection of reviewed audit overrides parsed from TOML.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct AuditOverrides {
    /// Configured `[[override]]` entries.
    #[serde(default, rename = "override")]
    pub overrides: Vec<AuditOverride>,
}

impl AuditOverrides {
    /// Parses overrides from a TOML document (empty document yields zero overrides).
    pub fn from_toml(input: &str) -> Result<Self, AuditError> {
        todo!()
    }

    /// Returns `true` if `check` has a configured override for `subject`.
    pub fn is_overridden(&self, check: AuditRule, subject: &str) -> bool {
        todo!()
    }
}

/// Index of generated pre-built decks and compiled card `databaseId`s derived from `json/preBuiltDecks.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreBuiltDeckIndex {
    /// Number of cards inside each deck key in `preBuiltDecks`.
    pub deck_card_counts: HashMap<String, usize>,
    /// Set of all card `databaseId` UUIDs appearing in any pre-built deck.
    pub card_database_ids: HashSet<Uuid>,
}

impl PreBuiltDeckIndex {
    /// Builds a `PreBuiltDeckIndex` from the contents of `json/preBuiltDecks.json`.
    pub fn from_pre_built_decks_json(input: &str) -> Result<Self, AuditError> {
        todo!()
    }

    /// Returns `true` when `preBuiltDecks.json` contains a non-empty deck named `"{set_name} ({set_type})"`.
    pub fn has_non_empty_set_deck(&self, set_name: &str, set_type: &SetType) -> bool {
        todo!()
    }

    /// Returns `true` when any pre-built deck includes a card with `database_id`.
    pub fn contains_card(&self, database_id: Uuid) -> bool {
        todo!()
    }
}

/// A single actionable audit discrepancy surfaced for an official card, printing, or set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditFinding {
    pub rule: AuditRule,
    pub pack_number: String,
    pub pack_name: String,
    pub subject_id: String,
    pub subject_name: String,
    pub message: String,
}

/// Metadata identifying a pack matched by `--pack` or included in a full-corpus audit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchedPack {
    pub id: Uuid,
    pub number: String,
    pub name: String,
}

/// Compiled card/printing view combining Cerebro metadata, `DragnCard` outputs, MarvelCDB status, and inline findings.
#[derive(Clone, Debug, PartialEq)]
pub struct PackCardSummary {
    pub pack_number: String,
    pub pack_name: String,
    pub cerebro_id: String,
    pub artificial_id: String,
    pub database_id: Uuid,
    pub marvelcdb_id: String,
    pub marvelcdb_present: bool,
    pub name: String,
    pub subname: Option<String>,
    pub card_type: CardType,
    pub set_name: Option<String>,
    pub set_type: Option<SetType>,
    pub card_back: CardBack,
    pub unique_art: bool,
    pub rules: Option<String>,
    pub hand_size: Option<u32>,
    pub hero_hand_size_modifier: Option<i32>,
    pub alter_ego_hand_size_modifier: Option<i32>,
    pub global_hand_size_modifier: Option<i32>,
    pub identity_hit_points_modifier: Option<i32>,
    pub uses: Option<usize>,
    pub toughness: bool,
    pub permanent: bool,
    pub starting: bool,
    pub victory: Option<i64>,
    pub findings: Vec<AuditFinding>,
}

/// Complete deterministic output of an ingestion audit run.
#[derive(Clone, Debug, PartialEq)]
pub struct AuditReport {
    pub matched_packs: Vec<MatchedPack>,
    pub findings: Vec<AuditFinding>,
    pub cards: Vec<PackCardSummary>,
}

impl AuditReport {
    pub fn is_clean(&self) -> bool {
        todo!()
    }

    pub fn format_text(&self, include_cards: bool) -> String {
        todo!()
    }
}

/// Configuration controlling scope, overrides, pre-built deck index, and card-dump output for `run_audit`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditOptions {
    pub pack_query: Option<String>,
    pub include_cards: bool,
    pub overrides: AuditOverrides,
    pub pre_built_decks: PreBuiltDeckIndex,
}

/// Errors returned while resolving `--pack` queries or parsing audit inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditError {
    PackNotFound(String),
    AmbiguousPack {
        query: String,
        matches: Vec<String>,
    },
    InvalidOverrides(String),
    InvalidPreBuiltDecks(String),
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for AuditError {}

pub fn resolve_packs<'a>(packs: &'a [Pack], query: &str) -> Result<Vec<&'a Pack>, AuditError> {
    todo!()
}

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
- `AuditArgs` (`--offline`, `--pack`, `--cards`, `--strict`) + `pub async fn execute(args: AuditArgs)` loading `fixtures/audit_overrides.toml`, `json/preBuiltDecks.json` (with actionable guidance if absent), and Cerebro + MarvelCDB data.
- `src/cli.rs` registers `DragncardsMcCli::Audit(audit::AuditArgs)`, dispatched in `src/main.rs`.

#### C. Ergonomic Derives & Shared Domain Helpers (`src/cerebro.rs`, `src/marvelcdb.rs`, `src/rules.rs`, `src/dragncards/database.rs`)
- `#[derive(Clone, Debug)]` on `cerebro::Pack`, `cerebro::PackType`, `marvelcdb::Card`, and `marvelcdb::TypeCode`.
- `CardType::is_single_sided(&self) -> bool` (exhaustive `match` covering all 14 single-sided types including `EvidenceMeans`/`Motive`/`Opportunity`) and `impl fmt::Display for CardType` in `src/rules.rs`.
- `impl fmt::Display for CardBack` in `src/dragncards/database.rs`.

#### D. Repo-Local Skill & Overrides (`fixtures/audit_overrides.toml`, `.agents/skills/pack-intake/SKILL.md`)
- `fixtures/audit_overrides.toml` holds reviewed `[[override]]` entries (`check`, `subject`, `reason`).
- `.agents/skills/pack-intake/SKILL.md` references `cargo run -- audit --offline --pack <query> --cards`, `fixtures/audit_overrides.toml`, the four descriptive check names, the 4-bucket triage table, and DragnLang primitives.

### Internal Module Design (Non-Contract Blueprint)
- **`src/audit.rs`:**
  - Zero hardcoded card or set IDs in Rust.
  - Evaluates `modifier-coverage`, `lettered-id-card-back`, `marvelcdb-parity`, and `linked-or-special-set` (against `PreBuiltDeckIndex`), skipping any subject matched in `AuditOverrides`.
  - Formats `By check:` summary counts and pack/set grouped `--cards` output deterministically.

## 3. Invariants & Safety Constraints
- **INV-1 (`modifier-coverage` & external TOML overrides):** Exhaustively flags unparsed identity hand-size/HP modifiers unless suppressed in `AuditOverrides`; parsed modifiers (e.g., *Helpful Bystander* `64013`) pass cleanly without overrides.
- **INV-2 (`lettered-id-card-back`):** Catches same-card duplicate `database_id` printings, >2 single-sided `database_id` collisions, and unpaired single-sided `CardBack::MultiSided` cards while allowing true `A`/`B` pairs and `database.rs`-allowlisted cards.
- **INV-3 (`marvelcdb-parity`):** Flags missing `marvelcdb_id` entries only in official packs that already have ≥1 card in `marvelcdb_cards`.
- **INV-4 (`linked-or-special-set` via `PreBuiltDeckIndex`):** Derives handled `Supplementary`/`Special` sets and `Linked (...)` cards automatically from `json/preBuiltDecks.json` (passing when non-empty deck / card UUID exists, flagging when empty or missing unless overridden).
- **INV-5 (Pack query resolution & `--cards` dump):** `resolve_packs` checks UUID → pack number → exact name → unique case-insensitive substring; `--cards` populates deterministic grouped `PackCardSummary` output.
- **INV-6 (`Send + Sync` & purity):** All exported `src/audit.rs` types implement `Send + Sync`, and `run_audit` performs zero I/O with deterministic output.
- **INV-7 (Offline corpus smoke baseline):** With `fixtures/audit_overrides.toml` and generated `json/preBuiltDecks.json`, pack `64` (*Iron Fist*) is clean (`0` findings) while pack `63` (*Elektra*) surfaces `63012A`/`63012B`, `Ninja`, and `63035`–`63037`.
- **INV-8 (`pack-intake` skill contract):** `.agents/skills/pack-intake/SKILL.md` defines valid frontmatter, CLI invocation, `fixtures/audit_overrides.toml`, all four descriptive check names, 4-bucket triage table, and DragnLang primitives.

## 4. Verification Targets
- **Contract Test Target:** `tests/new_pack_audit_contract.rs` covering `INV-1` through `INV-8`.
- **Verification Commands:**
  - `rustfmt --edition 2021 --config skip_children=true --check ...`
  - `cargo clippy --all-targets`
  - `cargo test`
  - `cargo run -- audit --offline --pack 64 --cards --strict` / `--pack 63 --cards`
  - `/var/home/hone/Projects/agents/dev-skills/plugins/gwen/bin/gwen verify-skills AGENTS.md docs/`
