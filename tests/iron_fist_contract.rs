mod common;

use common::{
    assert_no_nested_dotted_interpolation, collect_deck_list_ids, read_json,
    value_contains_exact_json, value_contains_str,
};
use dragncards_mc::dragncards::database::uuid;
use dragncards_mc::rules::{Acceleration, CardRules, CardType, ScalingNumber};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;

struct MockCard {
    id: Option<String>,
    rules: Option<String>,
    card_type: CardType,
}

impl MockCard {
    fn new(card_type: CardType, rules: &str) -> Self {
        Self {
            id: None,
            rules: Some(rules.to_string()),
            card_type,
        }
    }
}

impl CardRules for MockCard {
    fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    fn r#type(&self) -> CardType {
        self.card_type.clone()
    }

    fn rules_text(&self) -> Option<&str> {
        self.rules.as_deref()
    }

    fn health(&self) -> Option<ScalingNumber> {
        None
    }

    fn starting_threat(&self) -> Option<ScalingNumber> {
        None
    }

    fn acceleration(&self) -> Option<Acceleration> {
        None
    }

    fn stage(&self) -> Option<&str> {
        None
    }
}

// Checks INV-1: Sentence/line-start "Your hero gets +N hand size." parses into hero_hand_size_modifier only, rejects conditional mid-sentence clauses, and preserves existing hand-size behavior.
#[test]
fn inv1_unconditional_hero_only_hand_size_parsing() {
    let helpful_bystander = MockCard::new(
        CardType::Ally,
        "Vulnerable. Max 1 per deck.\nYour hero gets +1 hand size.\nForced Interrupt: When an enemy attacks you, it attacks Helpful Bystander instead. This attack gains overkill.",
    );
    assert_eq!(helpful_bystander.hero_hand_size_modifier(), Some(1));
    assert_eq!(helpful_bystander.alter_ego_hand_size_modifier(), None);
    assert_eq!(helpful_bystander.global_hand_size_modifier(), None);

    let after_period = MockCard::new(
        CardType::Upgrade,
        "Max 1 per deck. Your hero gets +2 hand size.",
    );
    assert_eq!(after_period.hero_hand_size_modifier(), Some(2));
    assert_eq!(after_period.alter_ego_hand_size_modifier(), None);

    let start_of_string = MockCard::new(CardType::Ally, "Your hero gets +1 hand size.");
    assert_eq!(start_of_string.hero_hand_size_modifier(), Some(1));
    assert_eq!(start_of_string.alter_ego_hand_size_modifier(), None);

    let negative_sentence_start =
        MockCard::new(CardType::Obligation, "Setup.\nYour hero gets -1 hand size.");
    assert_eq!(negative_sentence_start.hero_hand_size_modifier(), Some(-1));
    assert_eq!(negative_sentence_start.alter_ego_hand_size_modifier(), None);

    let conditional_mid_sentence = MockCard::new(
        CardType::Upgrade,
        "Play under any player's control. Max 1 per player.\nWhile your hero's remaining hit points are less than half your hero's starting hit points, your hero gets -1 hand size and +2 ATK.",
    );
    assert_eq!(conditional_mid_sentence.hero_hand_size_modifier(), None);
    assert_eq!(
        conditional_mid_sentence.alter_ego_hand_size_modifier(),
        None
    );

    let sorcerer_supreme = MockCard::new(
        CardType::Upgrade,
        "Play only if you have the Mystic trait. You get +1 hand size while in hero form.",
    );
    assert_eq!(sorcerer_supreme.hero_hand_size_modifier(), Some(1));
    assert_eq!(sorcerer_supreme.alter_ego_hand_size_modifier(), None);

    let asgard = MockCard::new(CardType::Support, "You get +1 hand size.");
    assert_eq!(asgard.hero_hand_size_modifier(), Some(1));
    assert_eq!(asgard.alter_ego_hand_size_modifier(), Some(1));

    let symbiote_suit = MockCard::new(
        CardType::Upgrade,
        "Your identity gets +1 to each of its basic powers, +1 hand size, and +10 hit points.",
    );
    assert_eq!(symbiote_suit.hero_hand_size_modifier(), Some(1));
    assert_eq!(symbiote_suit.alter_ego_hand_size_modifier(), Some(1));

    let martial_law = MockCard::new(CardType::Obligation, "Your hand size is reduced by 1.");
    assert_eq!(martial_law.hero_hand_size_modifier(), Some(-1));
    assert_eq!(martial_law.alter_ego_hand_size_modifier(), Some(-1));

    let live_dangerously = MockCard::new(
        CardType::PlayerSideScheme,
        "Each identity gets +2 hand size.",
    );
    assert_eq!(live_dangerously.global_hand_size_modifier(), Some(2));
    assert_eq!(live_dangerously.hero_hand_size_modifier(), None);
    assert_eq!(live_dangerously.alter_ego_hand_size_modifier(), None);

    let star_lords_helmet = MockCard::new(
        CardType::Upgrade,
        "While you are in hero form, you get +1 hand size for each facedown encounter card in front of you (to a maximum of +3 hand size).",
    );
    assert_eq!(star_lords_helmet.hero_hand_size_modifier(), None);
    assert_eq!(star_lords_helmet.alter_ego_hand_size_modifier(), None);
}

// Checks INV-2: DISCARD_UNTIL guards empty source decks via $SOURCE_GROUP before accessing parentCardIds.[0] or calling DISCARD_CARD, while preserving non-empty discard/move semantics.
#[test]
fn inv2_discard_until_guards_empty_source_deck() {
    let functions = read_json("json/functions.json");
    let discard_until = &functions["functions"]["DISCARD_UNTIL"]["code"];

    assert!(
        value_contains_exact_json(
            discard_until,
            &json!(["VAR", "$SOURCE_GROUP", "$GAME.groupById.$SOURCE_GROUP_ID"])
        ),
        "DISCARD_UNTIL must bind flat $SOURCE_GROUP variable"
    );
    assert!(
        value_contains_exact_json(
            discard_until,
            &json!([
                "GREATER_THAN",
                ["LENGTH", "$GAME.groupById.$SOURCE_GROUP_ID.stackIds"],
                0
            ])
        ),
        "DISCARD_UNTIL must guard LENGTH(stackIds) > 0 before discarding"
    );
    assert!(
        value_contains_str(discard_until, "{{$SOURCE_GROUP.label}} is empty."),
        "DISCARD_UNTIL must log empty source group label"
    );
    assert!(
        value_contains_exact_json(
            discard_until,
            &json!([
                "GREATER_THAN",
                ["LENGTH", "$GAME.groupById.$SOURCE_GROUP_ID.stackIds"],
                1
            ])
        ),
        "DISCARD_UNTIL must preserve WHILE stackIds > 1 loop"
    );
    assert!(
        value_contains_exact_json(
            discard_until,
            &json!(["MOVE_CARD", "$CARD_ITEM_ID", "$DEST_GROUP_ID", -1])
        ),
        "DISCARD_UNTIL must preserve MOVE_CARD on matched final card"
    );
    assert!(
        value_contains_exact_json(
            discard_until,
            &json!(["DISCARD_CARD", "$CARD_ITEM_ID", "$CONTROLLER"])
        ),
        "DISCARD_UNTIL must preserve DISCARD_CARD on unmatched card"
    );
}

// Checks INV-3: Deep Breathing (64002) registers Shift+A ability.A calling DISCARD_UNTIL for Iron Fist set cards.
#[test]
fn inv3_deep_breathing_shift_a_ability() {
    let expected_uuid = "cdb31659-197e-5cad-8d5d-5e6ba5368ad1";
    assert_eq!(uuid("64002").to_string(), expected_uuid);

    let automation = read_json("json/automation.json");
    let ability = automation["automation"]["cards"][expected_uuid]["ability"]["A"]
        .as_array()
        .expect("Deep Breathing ability.A must be an array");

    let has_log = ability.iter().any(|step| {
        step.as_array()
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            == Some("LOG")
            && value_contains_str(step, "Deep Breathing")
    });
    assert!(has_log, "Deep Breathing ability.A must log its activation");

    let expected_discard_until = json!([
        "DISCARD_UNTIL",
        "{{$PLAYER_N}}Deck",
        "{{$PLAYER_N}}Hand",
        ["POINTER", ["EQUAL", "$CARD_ITEM.sides.A.set", "Iron Fist"]],
        "$ALIAS_N"
    ]);
    assert!(
        ability.contains(&expected_discard_until),
        "Deep Breathing ability.A must invoke DISCARD_UNTIL for Iron Fist set cards"
    );
}

// Checks INV-4: Regenerated marvelcdb.tsv, preBuiltDecks.json, and deckMenu.json reflect Helpful Bystander (64013) and Deep Breathing (64002) Iron Fist data.
#[test]
fn inv4_offline_iron_fist_artifacts() {
    assert_eq!(
        uuid("64013").to_string(),
        "d562a241-4c4c-5f76-96b0-773089fa009b"
    );

    let tsv = fs::read_to_string("marvelcdb.tsv").expect("failed to read marvelcdb.tsv");
    let mut lines = tsv.lines();
    let header_line = lines.next().expect("marvelcdb.tsv missing header line");
    let headers: HashMap<&str, usize> = header_line
        .split('\t')
        .enumerate()
        .map(|(i, col)| (col, i))
        .collect();

    let col = |row: &[&str], name: &str| -> String {
        let idx = *headers
            .get(name)
            .unwrap_or_else(|| panic!("missing TSV column {name}"));
        row.get(idx).copied().unwrap_or("").to_string()
    };

    let mut found_bystander = false;
    let mut found_deep_breathing = false;
    for line in lines {
        let row: Vec<&str> = line.split('\t').collect();
        let mc_id = col(&row, "marvelcdbId");
        if mc_id == "64013" {
            found_bystander = true;
            assert_eq!(
                col(&row, "databaseId"),
                "d562a241-4c4c-5f76-96b0-773089fa009b"
            );
            assert_eq!(col(&row, "name"), "Helpful Bystander");
            assert_eq!(col(&row, "heroHandSizeModifier"), "1");
            assert_eq!(col(&row, "alterEgoHandSizeModifier"), "");
            assert_eq!(col(&row, "globalHandSizeModifier"), "");
        } else if mc_id == "64002" {
            found_deep_breathing = true;
            assert_eq!(
                col(&row, "databaseId"),
                "cdb31659-197e-5cad-8d5d-5e6ba5368ad1"
            );
            assert_eq!(col(&row, "name"), "Deep Breathing");
            assert_eq!(col(&row, "set"), "Iron Fist");
        }
    }
    assert!(found_bystander, "64013 missing from marvelcdb.tsv");
    assert!(found_deep_breathing, "64002 missing from marvelcdb.tsv");

    let pre_built = read_json("json/preBuiltDecks.json");
    let decks = pre_built["preBuiltDecks"]
        .as_object()
        .expect("preBuiltDecks must be an object");
    for required in [
        "Iron Fist (Hero)",
        "Iron Fist (Hero) [marvelcdb bundle]",
        "Iron Fist Nemesis (Nemesis)",
    ] {
        assert!(
            decks.contains_key(required),
            "{required} missing from json/preBuiltDecks.json"
        );
    }

    let deck_menu = read_json("json/deckMenu.json");
    let mut menu_ids = Vec::new();
    collect_deck_list_ids(&deck_menu["deckMenu"], &mut menu_ids);
    assert!(
        menu_ids.iter().any(|id| id == "Iron Fist (Hero)"),
        "Iron Fist (Hero) missing from json/deckMenu.json"
    );
    assert!(
        menu_ids
            .iter()
            .any(|id| id == "Iron Fist Nemesis (Nemesis)"),
        "Iron Fist Nemesis (Nemesis) missing from json/deckMenu.json"
    );
}

// Checks INV-5: json/functions.json and json/automation.json parse cleanly and contain no nested dotted variable paths in {{...}} interpolations.
#[test]
fn inv5_json_and_dragnlang_safety() {
    let functions = read_json("json/functions.json");
    let automation = read_json("json/automation.json");
    assert_no_nested_dotted_interpolation(&functions, "json/functions.json");
    assert_no_nested_dotted_interpolation(&automation, "json/automation.json");
}
