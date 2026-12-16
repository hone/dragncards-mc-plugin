use dragncards_mc::{
    audit::{
        resolve_packs, run_audit, AuditError, AuditOptions, AuditOverride, AuditOverrides,
        AuditReport, AuditRule, MatchedPack, PackCardSummary, PreBuiltDeckIndex,
    },
    cerebro::{self, Card as CerebroCard, Pack, PackNumber, PackType, Printing, Set, SetType},
    dragncards::database::{uuid, CardBack},
    marvelcdb::{self, Card as MarvelcdbCard, TypeCode},
    rules::{CardType, Classification},
};
use std::fs;
use uuid::Uuid;

fn test_uuid(seed: &str) -> Uuid {
    Uuid::new_v5(&Uuid::NAMESPACE_OID, seed.as_bytes())
}

fn make_pack(number: &str, name: &str) -> Pack {
    Pack {
        deleted: false,
        id: test_uuid(&format!("pack-{number}-{name}")),
        official: true,
        author_id: None,
        name: name.to_string(),
        r#type: PackType::HeroPack,
        emoji: None,
        incomplete: false,
        number: number.to_string(),
    }
}

fn make_set(id: Uuid, name: &str, set_type: SetType, pack_id: Uuid) -> Set {
    Set {
        id,
        official: true,
        name: name.to_string(),
        r#type: set_type,
        modulars: None,
        pack_id,
        requires: None,
        recommends: None,
    }
}

fn make_printing(
    artificial_id: &str,
    pack_id: Uuid,
    pack_number: &str,
    set_id: Option<Uuid>,
    unique_art: bool,
) -> Printing {
    Printing {
        artificial_id: artificial_id.to_string(),
        pack_id,
        pack_number: PackNumber(pack_number.to_string()),
        set_id,
        set_number: None,
        unique_art,
    }
}

fn make_card(
    id: &str,
    name: &str,
    card_type: CardType,
    classification: Classification,
    rules: Option<&str>,
    printings: Vec<Printing>,
) -> CerebroCard {
    CerebroCard {
        id: id.to_string(),
        deleted: false,
        official: true,
        classification,
        incomplete: false,
        name: name.to_string(),
        subname: None,
        rules: rules.map(ToString::to_string),
        r#type: card_type,
        printings,
        stage: None,
        traits: None,
        hand: None,
        health: None,
        starting_threat: None,
        acceleration: None,
        attack: None,
        defense: None,
        recover: None,
        scheme: None,
        thwart: None,
        boost: None,
    }
}

fn make_mcdb_card(code: &str, name: &str) -> MarvelcdbCard {
    MarvelcdbCard {
        name: name.to_string(),
        type_code: TypeCode::Ally,
        pack_code: "test".to_string(),
        code: code.to_string(),
        position: 1,
        quantity: 1,
        deck_limit: Some(1),
    }
}

// Checks INV-1: modifier-coverage exhaustively flags unparsed identity hand-size or hit-point modifiers without overrides, and suppresses only entries listed in AuditOverrides.
#[test]
fn inv1_modifier_coverage_and_toml_overrides() {
    let pack = make_pack("99", "Test Pack");
    let set_id = test_uuid("set-99");
    let set = make_set(set_id, "Test Hero", SetType::Hero, pack.id);

    let cards = vec![
        make_card(
            "99001",
            "Parsed Ally",
            CardType::Ally,
            Classification::Protection,
            Some("Your hero gets +1 hand size."),
            vec![make_printing("99001", pack.id, "01", Some(set_id), false)],
        ),
        make_card(
            "99002",
            "Unparsed Hand Size Upgrade",
            CardType::Upgrade,
            Classification::Hero,
            Some("Your hero gains +2 hand size."),
            vec![make_printing("99002", pack.id, "02", Some(set_id), false)],
        ),
        make_card(
            "99003",
            "Unparsed Identity HP Ally",
            CardType::Ally,
            Classification::Protection,
            Some("You get +2 hit points."),
            vec![make_printing("99003", pack.id, "03", Some(set_id), false)],
        ),
        make_card(
            "01025",
            "Split Personality",
            CardType::Event,
            Classification::Hero,
            Some("Flip your identity card. Draw cards up to your new hand size."),
            vec![make_printing("01025", pack.id, "04", Some(set_id), false)],
        ),
        make_card(
            "01029A",
            "Iron Man",
            CardType::Hero,
            Classification::Hero,
            Some("You get +1 hand size for each Tech upgrade you control (to a maximum hand size of 7)."),
            vec![make_printing("01029A", pack.id, "05", Some(set_id), false)],
        ),
    ];

    // Without overrides, 01025 and 01029A are flagged exhaustively alongside 99002 and 99003.
    let raw_report = run_audit(
        std::slice::from_ref(&pack),
        std::slice::from_ref(&set),
        &cards,
        &[],
        &AuditOptions::default(),
    )
    .expect("audit without overrides should succeed");
    let raw_subjects: Vec<&str> = raw_report
        .findings
        .iter()
        .filter(|f| f.rule == AuditRule::ModifierCoverage)
        .map(|f| f.subject_id.as_str())
        .collect();
    assert!(raw_subjects.contains(&"01025"));
    assert!(raw_subjects.contains(&"01029A"));
    assert!(raw_subjects.contains(&"99002"));
    assert!(raw_subjects.contains(&"99003"));
    assert!(!raw_subjects.contains(&"99001"));

    // With TOML overrides, 01025 and 01029A are suppressed while genuine gaps remain flagged.
    let overrides = AuditOverrides::from_toml(
        r#"
        [[override]]
        check = "modifier-coverage"
        subject = "01025"
        reason = "Draws to printed hand size."

        [[override]]
        check = "modifier-coverage"
        subject = "01029A"
        reason = "Dynamic Tech scaling."
        "#,
    )
    .expect("valid overrides TOML");

    let filtered_report = run_audit(
        &[pack],
        &[set],
        &cards,
        &[],
        &AuditOptions {
            overrides,
            ..AuditOptions::default()
        },
    )
    .expect("audit with overrides should succeed");

    let mod_findings: Vec<&str> = filtered_report
        .findings
        .iter()
        .filter(|f| f.rule == AuditRule::ModifierCoverage)
        .map(|f| f.subject_id.as_str())
        .collect();

    assert!(mod_findings.contains(&"99002"));
    assert!(mod_findings.contains(&"99003"));
    assert!(!mod_findings.contains(&"99001"));
    assert!(!mod_findings.contains(&"01025"));
    assert!(!mod_findings.contains(&"01029A"));
}

// Checks INV-2: lettered-id-card-back catches same-card duplicate database_id printings, >2-card collisions, and unpaired single-sided MultiSided cards without flagging true A/B pairs or allowlisted multi-art cards.
#[test]
fn inv2_lettered_id_collisions_and_unpaired_multisided() {
    let pack = make_pack("99", "Lettered Pack");
    let set_id = test_uuid("set-99-b");
    let set = make_set(set_id, "Lettered Set", SetType::Hero, pack.id);

    let cards = vec![
        make_card(
            "99012A",
            "Dual Art Weapon",
            CardType::Upgrade,
            Classification::Hero,
            None,
            vec![
                make_printing("99012A", pack.id, "12A", Some(set_id), true),
                make_printing("99012B", pack.id, "12B", Some(set_id), true),
            ],
        ),
        make_card(
            "99020A",
            "Triplet Card",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("99020A", pack.id, "20A", Some(set_id), false)],
        ),
        make_card(
            "99020B",
            "Triplet Card",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("99020B", pack.id, "20B", Some(set_id), false)],
        ),
        make_card(
            "99020C",
            "Triplet Card",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("99020C", pack.id, "20C", Some(set_id), false)],
        ),
        make_card(
            "99030A",
            "Basic Form Upgrade",
            CardType::Upgrade,
            Classification::Basic,
            None,
            vec![make_printing("99030A", pack.id, "30A", Some(set_id), false)],
        ),
        make_card(
            "99030B",
            "Improved Form Upgrade",
            CardType::Upgrade,
            Classification::Basic,
            None,
            vec![make_printing("99030B", pack.id, "30B", Some(set_id), false)],
        ),
        make_card(
            "47007A",
            "Firecracker",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("47007A", pack.id, "07A", Some(set_id), false)],
        ),
        make_card(
            "47007B",
            "Firecracker",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("47007B", pack.id, "07B", Some(set_id), false)],
        ),
        make_card(
            "47007C",
            "Firecracker",
            CardType::Event,
            Classification::Hero,
            None,
            vec![make_printing("47007C", pack.id, "07C", Some(set_id), false)],
        ),
    ];

    let report = run_audit(&[pack], &[set], &cards, &[], &AuditOptions::default())
        .expect("audit should succeed");

    let subjects: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| f.rule == AuditRule::LetteredIdAndCardBack)
        .map(|f| f.subject_id.as_str())
        .collect();

    assert!(subjects.iter().any(|id| *id == "99012A" || *id == "99012B"));
    assert!(subjects
        .iter()
        .any(|id| *id == "99020A" || *id == "99020B" || *id == "99020C"));
    assert!(!subjects.contains(&"99030A"));
    assert!(!subjects.contains(&"99030B"));
    assert!(!subjects.contains(&"47007A"));
    assert!(!subjects.contains(&"47007B"));
    assert!(!subjects.contains(&"47007C"));
}

// Checks INV-3: marvelcdb-parity flags missing marvelcdb_id entries only for official packs that already have at least one card in marvelcdb_cards.
#[test]
fn inv3_marvelcdb_parity() {
    let pack_indexed = make_pack("99", "Indexed Pack");
    let pack_unindexed = make_pack("98", "Unindexed Pack");
    let set_99 = test_uuid("set-99-c");
    let set_98 = test_uuid("set-98-c");

    let sets = vec![
        make_set(set_99, "Indexed Set", SetType::Hero, pack_indexed.id),
        make_set(set_98, "Unindexed Set", SetType::Hero, pack_unindexed.id),
    ];

    let cards = vec![
        make_card(
            "99001",
            "Present Card",
            CardType::Ally,
            Classification::Basic,
            None,
            vec![make_printing(
                "99001",
                pack_indexed.id,
                "01",
                Some(set_99),
                false,
            )],
        ),
        make_card(
            "99002",
            "Missing Card",
            CardType::Event,
            Classification::Basic,
            None,
            vec![make_printing(
                "99002",
                pack_indexed.id,
                "02",
                Some(set_99),
                false,
            )],
        ),
        make_card(
            "98001",
            "Future Pack Card",
            CardType::Ally,
            Classification::Basic,
            None,
            vec![make_printing(
                "98001",
                pack_unindexed.id,
                "01",
                Some(set_98),
                false,
            )],
        ),
    ];

    let mcdb = vec![make_mcdb_card("99001", "Present Card")];

    let report = run_audit(
        &[pack_indexed, pack_unindexed],
        &sets,
        &cards,
        &mcdb,
        &AuditOptions::default(),
    )
    .expect("audit should succeed");

    let subjects: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| f.rule == AuditRule::MarvelcdbParity)
        .map(|f| f.subject_id.as_str())
        .collect();

    assert_eq!(subjects, vec!["99002"]);
}

// Checks INV-4: linked-or-special-set derives handled sets/cards directly from PreBuiltDeckIndex (preBuiltDecks.json) and flags empty/missing sets and unbuilt Linked (...) cards.
#[test]
fn inv4_linked_cards_and_special_sets_from_pre_built_decks() {
    let pack = make_pack("99", "Special Set Pack");
    let unbuilt_supp_id = test_uuid("unbuilt-supp");
    let empty_special_id = test_uuid("empty-special");
    let populated_supp_id = test_uuid("populated-supp");
    let normal_set_id = test_uuid("normal-set");

    let sets = vec![
        make_set(
            unbuilt_supp_id,
            "Missing Deck",
            SetType::Supplementary,
            pack.id,
        ),
        make_set(empty_special_id, "Empty Special", SetType::Special, pack.id),
        make_set(
            populated_supp_id,
            "Sense Deck",
            SetType::Supplementary,
            pack.id,
        ),
        make_set(normal_set_id, "Normal Set", SetType::Hero, pack.id),
    ];

    let cards = vec![
        make_card(
            "99040",
            "Missing Linked Trap",
            CardType::Treachery,
            Classification::Basic,
            Some("Linked (Master Card)."),
            vec![make_printing(
                "99040",
                pack.id,
                "40",
                Some(normal_set_id),
                false,
            )],
        ),
        make_card(
            "43034",
            "Combat Specialist",
            CardType::Upgrade,
            Classification::Aggression,
            Some("Linked (Specialized Training)."),
            vec![make_printing(
                "43034",
                pack.id,
                "34",
                Some(normal_set_id),
                false,
            )],
        ),
    ];

    let built_card_uuid = uuid("43034");
    let sense_card_uuid = uuid("60038");
    let pre_built_decks = PreBuiltDeckIndex::from_pre_built_decks_json(&format!(
        r#"{{
            "preBuiltDecks": {{
                "Sense Deck (Supplementary)": {{ "cards": [{{ "databaseId": "{sense_card_uuid}" }}] }},
                "Empty Special (Special)": {{ "cards": [] }},
                "Specialized Training [specialist bundle]": {{ "cards": [{{ "databaseId": "{built_card_uuid}" }}] }}
            }}
        }}"#
    ))
    .expect("valid preBuiltDecks JSON");

    let report = run_audit(
        &[pack],
        &sets,
        &cards,
        &[],
        &AuditOptions {
            pre_built_decks,
            ..AuditOptions::default()
        },
    )
    .expect("audit should succeed");

    let flagged_names: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| f.rule == AuditRule::LinkedOrSpecialSet)
        .map(|f| f.subject_name.as_str())
        .collect();

    assert!(flagged_names.contains(&"Missing Deck"));
    assert!(flagged_names.contains(&"Empty Special"));
    assert!(flagged_names.contains(&"Missing Linked Trap"));
    assert!(!flagged_names.contains(&"Sense Deck"));
    assert!(!flagged_names.contains(&"Combat Specialist"));
}

// Checks INV-5: resolve_packs resolves UUID, pack number, exact name, and unique substring with errors on missing/ambiguous queries, and include_cards populates deterministic PackCardSummary dumps.
#[test]
fn inv5_pack_query_resolution_and_cards_dump() {
    let core = make_pack("01", "Core Set");
    let cap = make_pack("05", "Captain America");
    let cap_marvel = make_pack("06", "Captain Marvel");
    let elektra = make_pack("63", "Elektra");
    let packs = vec![
        core.clone(),
        cap.clone(),
        cap_marvel.clone(),
        elektra.clone(),
    ];

    assert_eq!(
        resolve_packs(&packs, &elektra.id.to_string()).unwrap()[0].id,
        elektra.id
    );
    assert_eq!(resolve_packs(&packs, "63").unwrap()[0].id, elektra.id);
    assert_eq!(resolve_packs(&packs, "1").unwrap()[0].id, core.id);
    assert_eq!(resolve_packs(&packs, "elektra").unwrap()[0].id, elektra.id);
    assert_eq!(resolve_packs(&packs, "lek").unwrap()[0].id, elektra.id);

    assert!(matches!(
        resolve_packs(&packs, "does-not-exist"),
        Err(AuditError::PackNotFound(_))
    ));
    assert!(matches!(
        resolve_packs(&packs, "captain"),
        Err(AuditError::AmbiguousPack { .. })
    ));

    let set_id = test_uuid("set-elektra-test");
    let sets = vec![make_set(set_id, "Elektra", SetType::Hero, elektra.id)];
    let cards = vec![make_card(
        "63099",
        "Sample Card",
        CardType::Upgrade,
        Classification::Hero,
        Some("Toughness. Permanent. Starting. Uses (2 chi counters). Victory 1.\nYour hero gets +1 hand size."),
        vec![make_printing("63099", elektra.id, "99", Some(set_id), false)],
    )];
    let mcdb = vec![make_mcdb_card("63099", "Sample Card")];

    let report = run_audit(
        &packs,
        &sets,
        &cards,
        &mcdb,
        &AuditOptions {
            pack_query: Some("63".to_string()),
            include_cards: true,
            ..AuditOptions::default()
        },
    )
    .expect("audit with include_cards should succeed");

    assert_eq!(report.matched_packs.len(), 1);
    assert_eq!(report.cards.len(), 1);
    let summary = &report.cards[0];
    assert_eq!(summary.cerebro_id, "63099");
    assert_eq!(summary.artificial_id, "63099");
    assert_eq!(summary.database_id, uuid("63099"));
    assert_eq!(summary.card_back, CardBack::Player);
    assert_eq!(summary.hero_hand_size_modifier, Some(1));
    assert_eq!(summary.uses, Some(2));
    assert!(summary.toughness);
    assert!(summary.permanent);
    assert!(summary.starting);
    assert_eq!(summary.victory, Some(1));
    assert!(summary.marvelcdb_present);

    let text = report.format_text(true);
    assert!(text.contains("Sample Card"));
    assert!(text.contains("63099"));
    assert!(text.contains("Elektra"));
}

// Checks INV-6: All public audit types are Send + Sync and run_audit is deterministic and pure across repeated calls.
#[test]
fn inv6_send_sync_and_deterministic_purity() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AuditRule>();
    assert_send_sync::<AuditOverride>();
    assert_send_sync::<AuditOverrides>();
    assert_send_sync::<PreBuiltDeckIndex>();
    assert_send_sync::<dragncards_mc::audit::AuditFinding>();
    assert_send_sync::<MatchedPack>();
    assert_send_sync::<PackCardSummary>();
    assert_send_sync::<AuditReport>();
    assert_send_sync::<AuditOptions>();
    assert_send_sync::<AuditError>();

    let pack = make_pack("99", "Deterministic Pack");
    let set_id = test_uuid("set-det");
    let sets = vec![make_set(set_id, "Det Set", SetType::Hero, pack.id)];
    let cards = vec![
        make_card(
            "99002",
            "Beta Card",
            CardType::Upgrade,
            Classification::Hero,
            Some("Your hero gains +1 hand size."),
            vec![make_printing("99002", pack.id, "02", Some(set_id), false)],
        ),
        make_card(
            "99001",
            "Alpha Card",
            CardType::Ally,
            Classification::Basic,
            Some("Your hero gets +1 hand size."),
            vec![make_printing("99001", pack.id, "01", Some(set_id), false)],
        ),
    ];
    let opts = AuditOptions {
        pack_query: Some("99".to_string()),
        include_cards: true,
        ..AuditOptions::default()
    };

    let first = run_audit(std::slice::from_ref(&pack), &sets, &cards, &[], &opts).unwrap();
    let second = run_audit(&[pack], &sets, &cards, &[], &opts).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.format_text(true), second.format_text(true));
}

// Checks INV-7: Offline corpus audit reports pack 64 (Iron Fist) clean and surfaces expected pending gaps on pack 63 (Elektra) using committed overrides and generated preBuiltDecks.json.
#[test]
fn inv7_offline_corpus_iron_fist_clean_and_elektra_gaps() {
    let packs = tokio_test::block_on(cerebro::get_packs(Some(true))).unwrap();
    let sets = tokio_test::block_on(cerebro::get_sets(Some(true))).unwrap();
    let cards = tokio_test::block_on(cerebro::get_cards(Some(true))).unwrap();
    let mcdb = tokio_test::block_on(marvelcdb::get_cards(Some(true))).unwrap();
    let overrides = AuditOverrides::from_toml(
        &fs::read_to_string("fixtures/audit_overrides.toml")
            .expect("fixtures/audit_overrides.toml must exist"),
    )
    .expect("fixtures/audit_overrides.toml must parse");
    let pre_built_decks = PreBuiltDeckIndex::from_pre_built_decks_json(
        &fs::read_to_string("json/preBuiltDecks.json").expect("json/preBuiltDecks.json must exist"),
    )
    .expect("json/preBuiltDecks.json must parse");

    let iron_fist = run_audit(
        &packs,
        &sets,
        &cards,
        &mcdb,
        &AuditOptions {
            pack_query: Some("64".to_string()),
            include_cards: true,
            overrides: overrides.clone(),
            pre_built_decks: pre_built_decks.clone(),
        },
    )
    .expect("Iron Fist audit should succeed");

    assert!(
        iron_fist.is_clean(),
        "expected Iron Fist (pack 64) to be clean, got: {:?}",
        iron_fist.findings
    );
    assert!(iron_fist.cards.len() >= 30);
    let bystander = iron_fist
        .cards
        .iter()
        .find(|c| c.artificial_id == "64013")
        .expect("Helpful Bystander (64013) must be present in pack 64");
    assert_eq!(bystander.hero_hand_size_modifier, Some(1));

    let elektra = run_audit(
        &packs,
        &sets,
        &cards,
        &mcdb,
        &AuditOptions {
            pack_query: Some("63".to_string()),
            include_cards: true,
            overrides,
            pre_built_decks,
        },
    )
    .expect("Elektra audit should succeed");

    assert!(
        !elektra.is_clean(),
        "expected Elektra (pack 63) to surface pending gaps"
    );
    assert!(elektra.findings.iter().any(|f| {
        f.rule == AuditRule::LetteredIdAndCardBack
            && (f.subject_id == "63012A" || f.subject_id == "63012B")
    }));
    assert!(elektra.findings.iter().any(|f| {
        f.rule == AuditRule::MarvelcdbParity
            && (f.subject_id == "63012A" || f.subject_id == "63012B")
    }));
    assert!(elektra
        .findings
        .iter()
        .any(|f| f.rule == AuditRule::LinkedOrSpecialSet && f.subject_name == "Ninja"));
    for linked_id in ["63035", "63036", "63037"] {
        assert!(
            elektra
                .findings
                .iter()
                .any(|f| f.rule == AuditRule::LinkedOrSpecialSet && f.subject_id == linked_id),
            "expected linked-or-special-set finding for Double-Cross linked card {linked_id}"
        );
    }
}

// Checks INV-8: Repo-local .agents/skills/pack-intake/SKILL.md defines valid YAML frontmatter, audit CLI command, overrides file, descriptive check names, 4-bucket triage table, and DragnLang primitives.
#[test]
fn inv8_pack_intake_skill_contract() {
    let content = fs::read_to_string(".agents/skills/pack-intake/SKILL.md")
        .expect(".agents/skills/pack-intake/SKILL.md must exist");

    assert!(content.starts_with("---\n"));
    let rest = &content[4..];
    let fm_end = rest
        .find("\n---")
        .expect("SKILL.md must close YAML frontmatter with ---");
    let frontmatter = &rest[..fm_end];

    assert!(frontmatter.contains("name: pack-intake"));
    assert!(frontmatter.contains("description:"));

    assert!(content.contains("cargo run -- audit --offline --pack"));
    assert!(content.contains("fixtures/audit_overrides.toml"));
    for check_name in [
        "modifier-coverage",
        "lettered-id-card-back",
        "marvelcdb-parity",
        "linked-or-special-set",
    ] {
        assert!(
            content.contains(check_name),
            "SKILL.md missing descriptive check name: {check_name}"
        );
    }
    for bucket in [
        "Pipeline / Data Must-Haves",
        "Setup & Lifecycle Triggers",
        "Ergonomic",
        "Leave Manual",
    ] {
        assert!(
            content.contains(bucket),
            "SKILL.md missing triage bucket: {bucket}"
        );
    }
    for primitive in [
        "DISCARD_UNTIL",
        "SHUFFLE_TOP_N_CARDS",
        "onDiscardActionList",
        "TOGGLE_PLAYER_DECK_2",
    ] {
        assert!(
            content.contains(primitive),
            "SKILL.md missing DragnLang primitive reference: {primitive}"
        );
    }
}
