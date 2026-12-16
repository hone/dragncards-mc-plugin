use crate::{
    cerebro::{Card as CerebroCard, Pack, Printing, Set, SetType},
    dragncards::database::{Card as DragnCard, CardBack},
    marvelcdb,
};
use lazy_static::lazy_static;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
};
use uuid::Uuid;

lazy_static! {
    static ref HAND_SIZE_MENTION_RE: Regex = Regex::new(r"(?i)hand\s+size").unwrap();
    static ref IDENTITY_HP_MENTION_RE: Regex = Regex::new(
        r"(?i)(?:you\s+get|your\s+(?:identity|hero|alter-ego)\s+gets?|attached\s+identity\s+gets?)\s+[^.\n]*?[+-]\d+\s+hit\s+points?"
    )
    .unwrap();
}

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
        match self {
            AuditRule::ModifierCoverage => f.write_str("modifier-coverage"),
            AuditRule::LetteredIdAndCardBack => f.write_str("lettered-id-card-back"),
            AuditRule::MarvelcdbParity => f.write_str("marvelcdb-parity"),
            AuditRule::LinkedOrSpecialSet => f.write_str("linked-or-special-set"),
        }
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
        toml::from_str(input).map_err(|err| AuditError::InvalidOverrides(err.to_string()))
    }

    /// Returns `true` if `check` has a configured override for `subject`.
    pub fn is_overridden(&self, check: AuditRule, subject: &str) -> bool {
        self.overrides
            .iter()
            .any(|entry| entry.check == check && entry.subject == subject)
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
        let root: Value = serde_json::from_str(input)
            .map_err(|err| AuditError::InvalidPreBuiltDecks(err.to_string()))?;
        let decks = root
            .get("preBuiltDecks")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                AuditError::InvalidPreBuiltDecks(
                    "missing top-level 'preBuiltDecks' object".to_string(),
                )
            })?;

        let mut deck_card_counts = HashMap::with_capacity(decks.len());
        let mut card_database_ids = HashSet::new();

        for (deck_name, deck_value) in decks {
            let cards = deck_value
                .get("cards")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    AuditError::InvalidPreBuiltDecks(format!(
                        "deck '{deck_name}' missing 'cards' array"
                    ))
                })?;
            deck_card_counts.insert(deck_name.clone(), cards.len());

            for (idx, card) in cards.iter().enumerate() {
                let id_str = card
                    .get("databaseId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        AuditError::InvalidPreBuiltDecks(format!(
                            "deck '{deck_name}' card[{idx}] missing string 'databaseId'"
                        ))
                    })?;
                let uuid = Uuid::parse_str(id_str).map_err(|err| {
                    AuditError::InvalidPreBuiltDecks(format!(
                        "deck '{deck_name}' card[{idx}] has invalid 'databaseId' '{id_str}': {err}"
                    ))
                })?;
                card_database_ids.insert(uuid);
            }
        }

        Ok(Self {
            deck_card_counts,
            card_database_ids,
        })
    }

    /// Returns `true` when `preBuiltDecks.json` contains a non-empty deck named `"{set_name} ({set_type})"`.
    pub fn has_non_empty_set_deck(&self, set_name: &str, set_type: &SetType) -> bool {
        let key = format!("{set_name} ({set_type})");
        self.deck_card_counts.get(&key).copied().unwrap_or(0) > 0
    }

    /// Returns `true` when any pre-built deck includes a card with `database_id`.
    pub fn contains_card(&self, database_id: Uuid) -> bool {
        self.card_database_ids.contains(&database_id)
    }
}

/// A single actionable audit discrepancy surfaced for an official card, printing, or set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditFinding {
    /// Check that triggered the finding.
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
    /// Deterministically sorted audit findings across all active checks.
    pub findings: Vec<AuditFinding>,
    /// Compiled card/printing summaries when `AuditOptions::include_cards` is enabled (empty otherwise).
    pub cards: Vec<PackCardSummary>,
}

impl AuditReport {
    /// Returns `true` when zero un-overridden findings were reported.
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    /// Formats a deterministic plain-text report summarizing findings and, when `include_cards` is `true`, each printing's compiled properties.
    pub fn format_text(&self, include_cards: bool) -> String {
        let mut out = String::new();
        out.push_str("=== New-Pack Ingestion Audit ===\n");
        if self.matched_packs.len() == 1 {
            let p = &self.matched_packs[0];
            out.push_str(&format!("Pack: #{} {} ({})\n", p.number, p.name, p.id));
        } else {
            out.push_str(&format!("Packs audited: {}\n", self.matched_packs.len()));
        }

        if self.findings.is_empty() {
            out.push_str("Status: CLEAN (0 findings)\n");
        } else {
            out.push_str(&format!("Findings: {}\n", self.findings.len()));
            let mut counts: BTreeMap<AuditRule, usize> = BTreeMap::new();
            for finding in &self.findings {
                *counts.entry(finding.rule).or_default() += 1;
            }
            let summary: Vec<String> = counts
                .iter()
                .map(|(rule, count)| format!("{rule}: {count}"))
                .collect();
            out.push_str(&format!("By check: {}\n", summary.join(" | ")));
            for finding in &self.findings {
                out.push_str(&format!(
                    "- [{}] Pack #{} ({}) | {} ({}): {}\n",
                    finding.rule,
                    finding.pack_number,
                    finding.pack_name,
                    finding.subject_id,
                    finding.subject_name,
                    finding.message
                ));
            }
        }

        if include_cards {
            self.format_cards_section(&mut out);
        }

        out
    }

    fn format_cards_section(&self, out: &mut String) {
        out.push_str("\n=== Cards ===\n");
        let mut grouped: BTreeMap<(&str, &str, String), Vec<&PackCardSummary>> = BTreeMap::new();
        for card in &self.cards {
            grouped
                .entry((
                    card.pack_number.as_str(),
                    card.pack_name.as_str(),
                    format_set_label(card),
                ))
                .or_default()
                .push(card);
        }

        for ((pack_number, pack_name, set_label), cards) in grouped {
            out.push_str(&format!(
                "--- Pack #{pack_number} {pack_name} | Set: {set_label} ---\n"
            ));
            for card in cards {
                format_card_entry(card, out);
            }
        }
    }
}

fn format_card_entry(card: &PackCardSummary, out: &mut String) {
    out.push_str(&format!("- {} — {}", card.artificial_id, card.name));
    if let Some(subname) = &card.subname {
        out.push_str(&format!(" ({subname})"));
    }
    if card.cerebro_id != card.artificial_id {
        out.push_str(&format!(" [cerebro: {}]", card.cerebro_id));
    }
    out.push('\n');

    let mcdb_status = if card.marvelcdb_present {
        "ok"
    } else {
        "MISSING"
    };
    out.push_str(&format!(
        "  type={} | back={} | uniqueArt={} | dbId={} | mcdb={} ({})\n",
        card.card_type,
        card.card_back,
        card.unique_art,
        card.database_id,
        card.marvelcdb_id,
        mcdb_status
    ));

    let props = format_compiled_props(card);
    if !props.is_empty() {
        out.push_str(&format!("  props: {}\n", props.join(", ")));
    }
    if let Some(rules) = &card.rules {
        let single_line = rules.replace('\n', " | ");
        out.push_str(&format!("  rules: {single_line}\n"));
    }
    for finding in &card.findings {
        out.push_str(&format!("  FLAG [{}]: {}\n", finding.rule, finding.message));
    }
}

/// Configuration controlling scope, overrides, pre-built deck index, and card-dump output for `run_audit`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditOptions {
    /// Optional pack selector (UUID, pack number, or case-insensitive name/substring).
    pub pack_query: Option<String>,
    /// When `true`, populates `AuditReport::cards` with per-printing `PackCardSummary` records.
    pub include_cards: bool,
    /// Reviewed override entries suppressing confirmed false positives or intentional exclusions.
    pub overrides: AuditOverrides,
    /// Pre-built deck index derived from `json/preBuiltDecks.json` for `linked-or-special-set` checks.
    pub pre_built_decks: PreBuiltDeckIndex,
}

/// Errors returned while resolving `--pack` queries or parsing audit inputs.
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
    /// Failed to parse the audit overrides TOML input.
    InvalidOverrides(String),
    /// Failed to parse the `preBuiltDecks.json` index input.
    InvalidPreBuiltDecks(String),
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuditError::PackNotFound(query) => {
                write!(f, "no official pack matched query '{query}'")
            }
            AuditError::AmbiguousPack { query, matches } => write!(
                f,
                "ambiguous pack query '{query}' matched multiple packs: {}",
                matches.join(", ")
            ),
            AuditError::InvalidOverrides(detail) => {
                write!(f, "invalid audit overrides TOML: {detail}")
            }
            AuditError::InvalidPreBuiltDecks(detail) => {
                write!(f, "invalid preBuiltDecks JSON: {detail}")
            }
        }
    }
}

impl std::error::Error for AuditError {}

/// Resolves an official non-deleted pack query by exact UUID, pack number, exact case-insensitive name, or unique case-insensitive substring.
pub fn resolve_packs<'a>(packs: &'a [Pack], query: &str) -> Result<Vec<&'a Pack>, AuditError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(AuditError::PackNotFound(query.to_string()));
    }

    let official: Vec<&Pack> = packs.iter().filter(|p| p.official && !p.deleted).collect();

    if let Ok(target_uuid) = Uuid::parse_str(trimmed) {
        if let Some(res) = try_tier(&official, query, |p| p.id == target_uuid) {
            return res;
        }
    }

    let query_num = trimmed.parse::<u32>().ok();
    if let Some(res) = try_tier(&official, query, |p| {
        p.number.eq_ignore_ascii_case(trimmed)
            || query_num.is_some_and(|qn| p.number.parse::<u32>().ok() == Some(qn))
    }) {
        return res;
    }

    if let Some(res) = try_tier(&official, query, |p| p.name.eq_ignore_ascii_case(trimmed)) {
        return res;
    }

    let needle = trimmed.to_lowercase();
    if let Some(res) = try_tier(&official, query, |p| {
        p.name.to_lowercase().contains(&needle)
    }) {
        return res;
    }

    Err(AuditError::PackNotFound(query.to_string()))
}

fn try_tier<'a>(
    official: &[&'a Pack],
    query: &str,
    pred: impl Fn(&Pack) -> bool,
) -> Option<Result<Vec<&'a Pack>, AuditError>> {
    let mut matches: Vec<&'a Pack> = official.iter().copied().filter(|p| pred(p)).collect();
    if matches.is_empty() {
        return None;
    }
    matches.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.name.cmp(&b.name)));
    if matches.len() == 1 {
        Some(Ok(matches))
    } else {
        let labels = matches
            .iter()
            .map(|p| format!("#{} {}", p.number, p.name))
            .collect();
        Some(Err(AuditError::AmbiguousPack {
            query: query.to_string(),
            matches: labels,
        }))
    }
}

struct CompiledPrinting<'a> {
    pack: &'a Pack,
    card: &'a CerebroCard,
    printing: Printing,
    dragn: DragnCard,
    set: Option<&'a Set>,
}

impl<'a> CompiledPrinting<'a> {
    fn finding(&self, rule: AuditRule, message: impl Into<String>) -> AuditFinding {
        AuditFinding {
            rule,
            pack_number: self.pack.number.clone(),
            pack_name: self.pack.name.clone(),
            subject_id: self.printing.artificial_id.clone(),
            subject_name: self.card.name.clone(),
            message: message.into(),
        }
    }

    fn is_overridden(&self, overrides: &AuditOverrides, rule: AuditRule) -> bool {
        overrides.is_overridden(rule, &self.printing.artificial_id)
            || overrides.is_overridden(rule, &self.card.id)
    }
}

/// Runs deterministic ingestion audit checks over the provided Cerebro, MarvelCDB, override, and pre-built deck inputs.
pub fn run_audit(
    packs: &[Pack],
    sets: &[Set],
    cards: &[CerebroCard],
    marvelcdb_cards: &[marvelcdb::Card],
    options: &AuditOptions,
) -> Result<AuditReport, AuditError> {
    let mut target_packs: Vec<&Pack> = match &options.pack_query {
        Some(query) => resolve_packs(packs, query)?,
        None => packs.iter().filter(|p| p.official && !p.deleted).collect(),
    };
    target_packs.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.name.cmp(&b.name)));

    let target_pack_map: HashMap<Uuid, &Pack> = target_packs.iter().map(|&p| (p.id, p)).collect();
    let all_pack_map: HashMap<Uuid, Pack> = packs.iter().map(|p| (p.id, p.clone())).collect();
    let all_set_map: HashMap<Uuid, Set> = sets.iter().map(|s| (s.id, s.clone())).collect();

    let official_cards: Vec<&CerebroCard> =
        cards.iter().filter(|c| c.official && !c.deleted).collect();
    let lettered_bases = collect_lettered_bases(&official_cards);

    let mut compiled: Vec<CompiledPrinting<'_>> = Vec::new();
    for &card in &official_cards {
        let scoped_printings: Vec<Printing> = card
            .printings
            .iter()
            .filter(|pr| target_pack_map.contains_key(&pr.pack_id))
            .cloned()
            .collect();
        if scoped_printings.is_empty() {
            continue;
        }

        let mut scoped_card = card.clone();
        scoped_card.printings = scoped_printings;
        for (dragn, _, printing) in
            DragnCard::from_cerebro_card(&scoped_card, &all_pack_map, &all_set_map)
        {
            let pack = target_pack_map[&printing.pack_id];
            let set = printing.set_id.and_then(|sid| all_set_map.get(&sid));
            compiled.push(CompiledPrinting {
                pack,
                card,
                printing,
                dragn,
                set,
            });
        }
    }

    let mcdb_codes: HashSet<&str> = marvelcdb_cards.iter().map(|c| c.code.as_str()).collect();
    let mut findings = Vec::new();

    check_modifier_coverage(&compiled, &options.overrides, &mut findings);
    check_lettered_id_and_card_back(
        &compiled,
        &lettered_bases,
        &options.overrides,
        &mut findings,
    );
    check_marvelcdb_parity(&compiled, &mcdb_codes, &options.overrides, &mut findings);
    check_linked_and_special_sets(
        sets,
        &target_pack_map,
        &compiled,
        &options.pre_built_decks,
        &options.overrides,
        &mut findings,
    );

    findings.sort_by(|a, b| {
        a.pack_number
            .cmp(&b.pack_number)
            .then_with(|| a.subject_id.cmp(&b.subject_id))
            .then_with(|| a.rule.cmp(&b.rule))
            .then_with(|| a.message.cmp(&b.message))
    });
    findings.dedup();

    let matched_packs = target_packs
        .iter()
        .map(|p| MatchedPack {
            id: p.id,
            number: p.number.clone(),
            name: p.name.clone(),
        })
        .collect();

    let cards_summary = if options.include_cards {
        build_card_summaries(&compiled, &mcdb_codes, &findings)
    } else {
        Vec::new()
    };

    Ok(AuditReport {
        matched_packs,
        findings,
        cards: cards_summary,
    })
}

fn split_lettered_id(id: &str) -> Option<(&str, char)> {
    let last = id.chars().next_back()?;
    if !last.is_ascii_alphabetic() {
        return None;
    }
    let prefix = &id[..id.len() - last.len_utf8()];
    if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some((prefix, last.to_ascii_uppercase()))
    } else {
        None
    }
}

fn collect_lettered_bases<'a>(cards: &[&'a CerebroCard]) -> HashMap<&'a str, HashSet<char>> {
    let mut bases: HashMap<&'a str, HashSet<char>> = HashMap::new();
    for card in cards {
        if let Some((prefix, suffix)) = split_lettered_id(&card.id) {
            bases.entry(prefix).or_default().insert(suffix);
        }
    }
    bases
}

fn is_true_ab_pair(card_id: &str, lettered_bases: &HashMap<&str, HashSet<char>>) -> bool {
    if let Some((prefix, _)) = split_lettered_id(card_id) {
        if let Some(suffixes) = lettered_bases.get(prefix) {
            return suffixes.len() == 2 && suffixes.contains(&'A') && suffixes.contains(&'B');
        }
    }
    false
}

fn check_modifier_coverage(
    compiled: &[CompiledPrinting<'_>],
    overrides: &AuditOverrides,
    findings: &mut Vec<AuditFinding>,
) {
    for item in compiled {
        if item.is_overridden(overrides, AuditRule::ModifierCoverage) {
            continue;
        }
        let Some(rules) = item.card.rules.as_deref() else {
            continue;
        };

        if HAND_SIZE_MENTION_RE.is_match(rules)
            && item.dragn.hero_hand_size_modifier.is_none()
            && item.dragn.alter_ego_hand_size_modifier.is_none()
            && item.dragn.global_hand_size_modifier.is_none()
        {
            findings.push(item.finding(
                AuditRule::ModifierCoverage,
                "rules mention 'hand size' but all hand-size modifiers parsed to None",
            ));
        }

        if IDENTITY_HP_MENTION_RE.is_match(rules)
            && item.dragn.identity_hit_points_modifier.is_none()
        {
            findings.push(item.finding(
                AuditRule::ModifierCoverage,
                "rules mention identity hit points modifier but identityHitPointsModifier parsed to None",
            ));
        }
    }
}

fn check_lettered_id_and_card_back(
    compiled: &[CompiledPrinting<'_>],
    lettered_bases: &HashMap<&str, HashSet<char>>,
    overrides: &AuditOverrides,
    findings: &mut Vec<AuditFinding>,
) {
    let mut same_card_db_groups: HashMap<(Uuid, &str, Uuid), Vec<&CompiledPrinting<'_>>> =
        HashMap::new();
    let mut db_id_card_groups: HashMap<Uuid, Vec<&CompiledPrinting<'_>>> = HashMap::new();

    for item in compiled {
        if item.is_overridden(overrides, AuditRule::LetteredIdAndCardBack) {
            continue;
        }
        same_card_db_groups
            .entry((item.pack.id, item.card.id.as_str(), item.dragn.database_id))
            .or_default()
            .push(item);
        if item.card.r#type.is_single_sided() {
            db_id_card_groups
                .entry(item.dragn.database_id)
                .or_default()
                .push(item);
        }

        if item.card.r#type.is_single_sided()
            && item.dragn.card_back == CardBack::MultiSided
            && !is_true_ab_pair(&item.card.id, lettered_bases)
        {
            findings.push(item.finding(
                AuditRule::LetteredIdAndCardBack,
                format!(
                    "single-sided {} card '{}' resolved to CardBack::MultiSided (unpaired lettered ID {})",
                    item.card.r#type,
                    item.card.name,
                    item.card.id
                ),
            ));
        }
    }

    for items in same_card_db_groups.values() {
        let distinct_artificial: HashSet<&str> = items
            .iter()
            .map(|i| i.printing.artificial_id.as_str())
            .collect();
        if distinct_artificial.len() > 1 {
            for item in items {
                findings.push(item.finding(
                    AuditRule::LetteredIdAndCardBack,
                    format!(
                        "multiple printings of '{}' share database_id {} (add ID base to database.rs allowlist)",
                        item.card.id, item.dragn.database_id
                    ),
                ));
            }
        }
    }

    for items in db_id_card_groups.values() {
        let distinct_card_ids: HashSet<&str> = items.iter().map(|i| i.card.id.as_str()).collect();
        if distinct_card_ids.len() > 2 {
            for item in items {
                findings.push(item.finding(
                    AuditRule::LetteredIdAndCardBack,
                    format!(
                        "{} distinct cards collide on database_id {} (add ID base to database.rs allowlist)",
                        distinct_card_ids.len(),
                        item.dragn.database_id
                    ),
                ));
            }
        }
    }
}

fn check_marvelcdb_parity(
    compiled: &[CompiledPrinting<'_>],
    mcdb_codes: &HashSet<&str>,
    overrides: &AuditOverrides,
    findings: &mut Vec<AuditFinding>,
) {
    let mut by_pack: HashMap<Uuid, Vec<&CompiledPrinting<'_>>> = HashMap::new();
    for item in compiled {
        by_pack.entry(item.pack.id).or_default().push(item);
    }

    for items in by_pack.values() {
        let pack_has_mcdb = items
            .iter()
            .any(|item| mcdb_codes.contains(item.dragn.marvelcdb_id.as_str()));
        if !pack_has_mcdb {
            continue;
        }

        for item in items {
            if item.is_overridden(overrides, AuditRule::MarvelcdbParity) {
                continue;
            }
            if !mcdb_codes.contains(item.dragn.marvelcdb_id.as_str()) {
                findings.push(item.finding(
                    AuditRule::MarvelcdbParity,
                    format!(
                        "derived marvelcdb_id '{}' missing from MarvelCDB",
                        item.dragn.marvelcdb_id
                    ),
                ));
            }
        }
    }
}

fn check_linked_and_special_sets(
    sets: &[Set],
    target_pack_map: &HashMap<Uuid, &Pack>,
    compiled: &[CompiledPrinting<'_>],
    pre_built_decks: &PreBuiltDeckIndex,
    overrides: &AuditOverrides,
    findings: &mut Vec<AuditFinding>,
) {
    for set in sets {
        if !set.official || !matches!(set.r#type, SetType::Supplementary | SetType::Special) {
            continue;
        }
        let Some(&pack) = target_pack_map.get(&set.pack_id) else {
            continue;
        };
        let set_id_str = set.id.to_string();
        if overrides.is_overridden(AuditRule::LinkedOrSpecialSet, &set_id_str) {
            continue;
        }
        if !pre_built_decks.has_non_empty_set_deck(&set.name, &set.r#type) {
            findings.push(AuditFinding {
                rule: AuditRule::LinkedOrSpecialSet,
                pack_number: pack.number.clone(),
                pack_name: pack.name.clone(),
                subject_id: set_id_str,
                subject_name: set.name.clone(),
                message: format!(
                    "{} set '{}' has no populated '{} ({})' deck in preBuiltDecks.json",
                    set.r#type, set.name, set.name, set.r#type
                ),
            });
        }
    }

    for item in compiled {
        if item.is_overridden(overrides, AuditRule::LinkedOrSpecialSet) {
            continue;
        }
        let Some(rules) = item.card.rules.as_deref() else {
            continue;
        };
        if rules.contains("Linked (") && !pre_built_decks.contains_card(item.dragn.database_id) {
            findings.push(item.finding(
                AuditRule::LinkedOrSpecialSet,
                format!(
                    "Linked (...) card '{}' ({}) is not included in any deck in preBuiltDecks.json",
                    item.card.name, item.dragn.database_id
                ),
            ));
        }
    }
}

fn build_card_summaries(
    compiled: &[CompiledPrinting<'_>],
    mcdb_codes: &HashSet<&str>,
    findings: &[AuditFinding],
) -> Vec<PackCardSummary> {
    let mut summaries: Vec<PackCardSummary> = compiled
        .iter()
        .map(|item| {
            let card_findings = findings
                .iter()
                .filter(|f| {
                    f.pack_number == item.pack.number && f.subject_id == item.printing.artificial_id
                })
                .cloned()
                .collect();

            PackCardSummary {
                pack_number: item.pack.number.clone(),
                pack_name: item.pack.name.clone(),
                cerebro_id: item.card.id.clone(),
                artificial_id: item.printing.artificial_id.clone(),
                database_id: item.dragn.database_id,
                marvelcdb_id: item.dragn.marvelcdb_id.clone(),
                marvelcdb_present: mcdb_codes.contains(item.dragn.marvelcdb_id.as_str()),
                name: item.card.name.clone(),
                subname: item.card.subname.clone(),
                card_type: item.card.r#type.to_string(),
                set_name: item.set.map(|s| s.name.clone()),
                set_type: item.set.map(|s| s.r#type.to_string()),
                card_back: item.dragn.card_back.clone(),
                unique_art: item.printing.unique_art,
                rules: item.card.rules.clone(),
                hand_size: item.dragn.hand_size,
                hero_hand_size_modifier: item.dragn.hero_hand_size_modifier,
                alter_ego_hand_size_modifier: item.dragn.alter_ego_hand_size_modifier,
                global_hand_size_modifier: item.dragn.global_hand_size_modifier,
                identity_hit_points_modifier: item.dragn.identity_hit_points_modifier,
                uses: item.dragn.uses,
                toughness: item.dragn.toughness,
                permanent: item.dragn.permanent,
                starting: item.dragn.starting,
                victory: item.dragn.victory,
                findings: card_findings,
            }
        })
        .collect();

    summaries.sort_by(|a, b| {
        a.pack_number
            .cmp(&b.pack_number)
            .then_with(|| a.artificial_id.cmp(&b.artificial_id))
            .then_with(|| a.name.cmp(&b.name))
    });
    summaries
}

fn format_set_label(card: &PackCardSummary) -> String {
    match (&card.set_name, &card.set_type) {
        (Some(name), Some(kind)) => format!("{name} ({kind})"),
        (Some(name), None) => name.clone(),
        _ => String::from("None"),
    }
}

fn format_compiled_props(card: &PackCardSummary) -> Vec<String> {
    let mut props = Vec::new();
    if let Some(hs) = card.hand_size {
        props.push(format!("handSize={hs}"));
    }
    if let Some(h) = card.hero_hand_size_modifier {
        props.push(format!("heroHandSizeMod={h:+}"));
    }
    if let Some(ae) = card.alter_ego_hand_size_modifier {
        props.push(format!("alterEgoHandSizeMod={ae:+}"));
    }
    if let Some(g) = card.global_hand_size_modifier {
        props.push(format!("globalHandSizeMod={g:+}"));
    }
    if let Some(hp) = card.identity_hit_points_modifier {
        props.push(format!("identityHpMod={hp:+}"));
    }
    if let Some(uses) = card.uses {
        props.push(format!("uses={uses}"));
    }
    if card.toughness {
        props.push("toughness".to_string());
    }
    if card.permanent {
        props.push("permanent".to_string());
    }
    if card.starting {
        props.push("starting".to_string());
    }
    if let Some(v) = card.victory {
        props.push(format!("victory={v}"));
    }
    props
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cerebro::PackType;

    fn sample_pack(number: &str, name: &str) -> Pack {
        Pack {
            deleted: false,
            id: Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("{number}-{name}").as_bytes()),
            official: true,
            author_id: None,
            name: name.to_string(),
            r#type: PackType::HeroPack,
            emoji: None,
            incomplete: false,
            number: number.to_string(),
        }
    }

    #[test]
    fn test_display_implementations() {
        assert_eq!(AuditRule::ModifierCoverage.to_string(), "modifier-coverage");
        assert_eq!(
            AuditRule::LetteredIdAndCardBack.to_string(),
            "lettered-id-card-back"
        );
        assert_eq!(AuditRule::MarvelcdbParity.to_string(), "marvelcdb-parity");
        assert_eq!(
            AuditRule::LinkedOrSpecialSet.to_string(),
            "linked-or-special-set"
        );

        assert_eq!(
            AuditError::PackNotFound("xyz".to_string()).to_string(),
            "no official pack matched query 'xyz'"
        );
        assert_eq!(
            AuditError::AmbiguousPack {
                query: "cap".to_string(),
                matches: vec![
                    "#05 Captain America".to_string(),
                    "#06 Captain Marvel".to_string()
                ],
            }
            .to_string(),
            "ambiguous pack query 'cap' matched multiple packs: #05 Captain America, #06 Captain Marvel"
        );
    }

    #[test]
    fn test_overrides_toml_and_pre_built_deck_index() {
        let overrides = AuditOverrides::from_toml(
            r#"
            [[override]]
            check = "modifier-coverage"
            subject = "12033"
            reason = "Temporary until end of phase."
            "#,
        )
        .unwrap();
        assert!(overrides.is_overridden(AuditRule::ModifierCoverage, "12033"));
        assert!(!overrides.is_overridden(AuditRule::MarvelcdbParity, "12033"));

        let card_uuid = Uuid::new_v5(&Uuid::NAMESPACE_OID, b"43034");
        let index = PreBuiltDeckIndex::from_pre_built_decks_json(&format!(
            r#"{{
                "preBuiltDecks": {{
                    "Sense Deck (Supplementary)": {{ "cards": [{{ "databaseId": "{card_uuid}" }}] }},
                    "Ninja (Supplementary)": {{ "cards": [] }}
                }}
            }}"#
        ))
        .unwrap();
        assert!(index.has_non_empty_set_deck("Sense Deck", &SetType::Supplementary));
        assert!(!index.has_non_empty_set_deck("Ninja", &SetType::Supplementary));
        assert!(index.contains_card(card_uuid));
    }

    #[test]
    fn test_resolve_packs_numeric_normalization() {
        let packs = vec![
            sample_pack("01", "Core Set"),
            sample_pack("10", "Ms. Marvel"),
        ];
        assert_eq!(resolve_packs(&packs, "1").unwrap()[0].number, "01");
        assert_eq!(resolve_packs(&packs, "01").unwrap()[0].number, "01");
        assert_eq!(resolve_packs(&packs, " 10 ").unwrap()[0].number, "10");
    }

    #[test]
    fn test_format_text_respects_include_cards_and_by_check_counts() {
        let report = AuditReport {
            matched_packs: vec![MatchedPack {
                id: Uuid::nil(),
                number: "64".to_string(),
                name: "Iron Fist".to_string(),
            }],
            findings: vec![
                AuditFinding {
                    rule: AuditRule::MarvelcdbParity,
                    pack_number: "64".to_string(),
                    pack_name: "Iron Fist".to_string(),
                    subject_id: "64013".to_string(),
                    subject_name: "Helpful Bystander".to_string(),
                    message: "missing".to_string(),
                },
                AuditFinding {
                    rule: AuditRule::LinkedOrSpecialSet,
                    pack_number: "64".to_string(),
                    pack_name: "Iron Fist".to_string(),
                    subject_id: "64099".to_string(),
                    subject_name: "Sample".to_string(),
                    message: "unbuilt".to_string(),
                },
            ],
            cards: vec![PackCardSummary {
                pack_number: "64".to_string(),
                pack_name: "Iron Fist".to_string(),
                cerebro_id: "64013".to_string(),
                artificial_id: "64013".to_string(),
                database_id: Uuid::nil(),
                marvelcdb_id: "64013".to_string(),
                marvelcdb_present: true,
                name: "Helpful Bystander".to_string(),
                subname: None,
                card_type: "Ally".to_string(),
                set_name: Some("Protection".to_string()),
                set_type: None,
                card_back: CardBack::Player,
                unique_art: true,
                rules: Some("Your hero gets +1 hand size.".to_string()),
                hand_size: None,
                hero_hand_size_modifier: Some(1),
                alter_ego_hand_size_modifier: None,
                global_hand_size_modifier: None,
                identity_hit_points_modifier: None,
                uses: None,
                toughness: false,
                permanent: false,
                starting: false,
                victory: None,
                findings: vec![],
            }],
        };

        let summary_only = report.format_text(false);
        assert!(summary_only.contains("By check: marvelcdb-parity: 1 | linked-or-special-set: 1"));
        assert!(!summary_only.contains("=== Cards ==="));

        let with_cards = report.format_text(true);
        assert!(with_cards.contains("=== Cards ==="));
        assert!(with_cards.contains("--- Pack #64 Iron Fist | Set: Protection ---"));
        assert!(with_cards.contains("Helpful Bystander"));
        assert!(with_cards.contains("heroHandSizeMod=+1"));
    }

    #[test]
    fn test_overrides_toml_round_trips_all_display_names_and_validates_deck_ids() {
        for rule in [
            AuditRule::ModifierCoverage,
            AuditRule::LetteredIdAndCardBack,
            AuditRule::MarvelcdbParity,
            AuditRule::LinkedOrSpecialSet,
        ] {
            let toml = format!(
                r#"
                [[override]]
                check = "{rule}"
                subject = "subject-1"
                reason = "Reviewed."
                "#
            );
            let parsed = AuditOverrides::from_toml(&toml).expect("Display name must parse");
            assert!(parsed.is_overridden(rule, "subject-1"));
        }

        assert!(matches!(
            PreBuiltDeckIndex::from_pre_built_decks_json(
                r#"{"preBuiltDecks":{"Bad":{"cards":[{}]}}}"#
            ),
            Err(AuditError::InvalidPreBuiltDecks(_))
        ));
        assert!(matches!(
            PreBuiltDeckIndex::from_pre_built_decks_json(
                r#"{"preBuiltDecks":{"Bad":{"cards":[{"databaseId":"not-a-uuid"}]}}}"#
            ),
            Err(AuditError::InvalidPreBuiltDecks(_))
        ));
    }
}
