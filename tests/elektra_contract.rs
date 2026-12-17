mod common;

use common::{
    assert_no_nested_dotted_interpolation, collect_deck_list_ids, read_json,
    value_contains_exact_json, value_contains_str,
};
use dragncards_mc::audit::{run_audit, AuditOptions, AuditOverrides, PreBuiltDeckIndex};
use dragncards_mc::cerebro::{self, Pack, Set};
use dragncards_mc::dragncards::database::{uuid, Card as DragnCard, CardBack};
use dragncards_mc::marvelcdb;
use dragncards_mc::rules::{Acceleration, CardRules, CardType, ScalingNumber};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use uuid::Uuid;

struct MockCard {
    rules: Option<String>,
    card_type: CardType,
}

impl MockCard {
    fn new(card_type: CardType, rules: &str) -> Self {
        Self {
            rules: Some(rules.to_string()),
            card_type,
        }
    }
}

impl CardRules for MockCard {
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

fn load_tsv_rows() -> (HashMap<String, usize>, Vec<Vec<String>>) {
    let tsv = fs::read_to_string("marvelcdb.tsv").expect("failed to read marvelcdb.tsv");
    let mut lines = tsv.lines();
    let header_line = lines.next().expect("marvelcdb.tsv missing header line");
    let headers: HashMap<String, usize> = header_line
        .split('\t')
        .enumerate()
        .map(|(i, col)| (col.to_string(), i))
        .collect();
    let rows = lines
        .map(|line| line.split('\t').map(ToString::to_string).collect())
        .collect();
    (headers, rows)
}

fn tsv_col<'a>(headers: &HashMap<String, usize>, row: &'a [String], name: &str) -> &'a str {
    let idx = *headers
        .get(name)
        .unwrap_or_else(|| panic!("missing TSV column {name}"));
    row.get(idx).map(String::as_str).unwrap_or("")
}

// Checks INV-1: Fixed "enters play with N ... counter(s)" clauses parse into uses() (Shang-Chi 63015 = 10) while excluding {i} scaling expressions and preserving Uses (N ... counters).
#[test]
fn inv1_fixed_enters_play_counter_parsing() {
    let shang_chi = MockCard::new(
        CardType::Ally,
        "Shang-Chi enters play with 10 ring counters on him.\nAction: Remove 1 ring counter from here → deal 1 damage to an enemy. (Limit twice per round.)",
    );
    assert_eq!(shang_chi.uses(), Some(10));

    let hawkeye = MockCard::new(
        CardType::Ally,
        "Hawkeye enters play with 4 arrow counters on him.",
    );
    assert_eq!(hawkeye.uses(), Some(4));

    let battery_pack = MockCard::new(
        CardType::Upgrade,
        "Enters play with 2 charge counters on it.",
    );
    assert_eq!(battery_pack.uses(), Some(2));

    let stilt_man = MockCard::new(CardType::Minion, "Enters play with 2 stilt counter on him.");
    assert_eq!(stilt_man.uses(), Some(2));

    let shuriken = MockCard::new(
        CardType::Upgrade,
        "{s} Discount 1 ([MARTIAL ARTIST]).\nUses (3 shuriken counters).",
    );
    assert_eq!(shuriken.uses(), Some(3));

    let criminal_enterprise = MockCard::new(
        CardType::Environment,
        "Criminal Enterprise enters play with 2{i} infamy counters on it.",
    );
    assert_eq!(criminal_enterprise.uses(), None);

    let state_of_madness = MockCard::new(
        CardType::Environment,
        "State of Madness enters play with 2{i} madness counters on it.",
    );
    assert_eq!(state_of_madness.uses(), None);

    let holding_cell = MockCard::new(
        CardType::Environment,
        "Enters play with 2{i} lock counters on it.",
    );
    assert_eq!(holding_cell.uses(), None);

    let (headers, rows) = load_tsv_rows();
    let shang_row = rows
        .iter()
        .find(|row| tsv_col(&headers, row, "marvelcdbId") == "63015")
        .expect("63015 Shang-Chi missing from marvelcdb.tsv");
    assert_eq!(
        tsv_col(&headers, shang_row, "databaseId"),
        "1a28ff35-b0b6-505d-94bf-542e22341346"
    );
    assert_eq!(tsv_col(&headers, shang_row, "uses"), "10");
}

// Checks INV-2: Elektra's Sai (63012A / 63012B) resolves to distinct UUIDs, CardBack::Player, distinct image URLs, marvelcdb_id "63012", and 1 copy each in Elektra (Hero).
#[test]
fn inv2_elektras_sai_dual_art_pipeline() {
    let sai_a_uuid = "ef9a355e-236a-58d8-ad00-36fbca63fc45";
    let sai_b_uuid = "2e95845a-3926-5a94-960c-03125f239796";

    assert_eq!(uuid("63012A").to_string(), sai_a_uuid);
    assert_eq!(uuid("63012B").to_string(), sai_b_uuid);
    assert_eq!(marvelcdb::card_id("63", "12A"), "63012");
    assert_eq!(marvelcdb::card_id("63", "12B"), "63012");

    let packs: HashMap<Uuid, Pack> = tokio_test::block_on(cerebro::get_packs(Some(true)))
        .unwrap()
        .into_iter()
        .map(|p| (p.id, p))
        .collect();
    let sets: HashMap<Uuid, Set> = tokio_test::block_on(cerebro::get_sets(Some(true)))
        .unwrap()
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    let cards = tokio_test::block_on(cerebro::get_cards(Some(true))).unwrap();
    let cerebro_sai = cards
        .iter()
        .find(|c| c.id == "63012A")
        .expect("63012A Elektra's Sai missing from Cerebro fixture");

    let compiled = DragnCard::from_cerebro_card(cerebro_sai, &packs, &sets);
    assert_eq!(compiled.len(), 2, "Elektra's Sai must compile 2 printings");

    for (code, expected_uuid, expected_img) in [
        ("63012A", sai_a_uuid, "/official/63012A.jpg"),
        ("63012B", sai_b_uuid, "/official/63012B.jpg"),
    ] {
        let (card, _, _) = compiled
            .iter()
            .find(|(c, _, _)| c.cerebro_id == code)
            .unwrap_or_else(|| panic!("missing compiled printing for {code}"));
        assert_eq!(card.database_id.to_string(), expected_uuid);
        assert_eq!(card.card_back, CardBack::Player);
        assert_eq!(card.image_url, expected_img);
        assert_eq!(card.marvelcdb_id, "63012");
    }

    let pre_built = read_json("json/preBuiltDecks.json");
    let elektra_cards = pre_built["preBuiltDecks"]["Elektra (Hero)"]["cards"]
        .as_array()
        .expect("Elektra (Hero) cards must be an array");

    let qty_for = |target_uuid: &str| -> u64 {
        elektra_cards
            .iter()
            .filter(|c| c["databaseId"].as_str() == Some(target_uuid))
            .filter_map(|c| c["quantity"].as_u64())
            .sum()
    };
    assert_eq!(qty_for(sai_a_uuid), 1, "Elektra (Hero) must have 1x 63012A");
    assert_eq!(qty_for(sai_b_uuid), 1, "Elektra (Hero) must have 1x 63012B");

    let (headers, rows) = load_tsv_rows();
    for (expected_uuid, expected_img) in [
        (sai_a_uuid, "/official/63012A.jpg"),
        (sai_b_uuid, "/official/63012B.jpg"),
    ] {
        let row = rows
            .iter()
            .find(|r| tsv_col(&headers, r, "databaseId") == expected_uuid)
            .unwrap_or_else(|| panic!("missing {expected_uuid} from marvelcdb.tsv"));
        assert_eq!(tsv_col(&headers, row, "cardBack"), "player");
        assert_eq!(tsv_col(&headers, row, "marvelcdbId"), "63012");
        assert_eq!(tsv_col(&headers, row, "imageUrl"), expected_img);
    }
}

// Checks INV-3: Ninja (Supplementary) loads 6 cards into playerNDeck2, Double-Cross [treachery bundle] loads 3 cards into playerNOutOfPlay, Elektra deckMenu entries exist, and offline pack 63 audit has 0 findings and 0 overrides.
#[test]
fn inv3_ninja_set_double_cross_bundle_and_zero_audit_findings() {
    let pre_built = read_json("json/preBuiltDecks.json");
    let decks = pre_built["preBuiltDecks"]
        .as_object()
        .expect("preBuiltDecks must be an object");

    for required in [
        "Elektra (Hero)",
        "Elektra (Hero) [marvelcdb bundle]",
        "Elektra Nemesis (Nemesis)",
        "Ninja (Supplementary)",
        "Double-Cross [treachery bundle]",
    ] {
        assert!(
            decks.contains_key(required),
            "{required} missing from json/preBuiltDecks.json"
        );
    }

    let ninja_cards = decks["Ninja (Supplementary)"]["cards"]
        .as_array()
        .expect("Ninja (Supplementary) cards must be an array");
    assert_eq!(ninja_cards.len(), 3);
    let mut ninja_total = 0u64;
    for expected_uuid in [
        "076d2488-95ac-51f0-acef-3e174e55b86e",
        "6be09cf6-72ae-5ac2-8165-ca07b32b60bf",
        "a60735e4-7373-56b8-a75d-7d5cd8231fe7",
    ] {
        let card = ninja_cards
            .iter()
            .find(|c| c["databaseId"].as_str() == Some(expected_uuid))
            .unwrap_or_else(|| panic!("Ninja card {expected_uuid} missing"));
        assert_eq!(card["loadGroupId"].as_str(), Some("playerNDeck2"));
        assert_eq!(card["quantity"].as_u64(), Some(2));
        ninja_total += card["quantity"].as_u64().unwrap_or(0);
    }
    assert_eq!(ninja_total, 6);

    let dc_cards = decks["Double-Cross [treachery bundle]"]["cards"]
        .as_array()
        .expect("Double-Cross [treachery bundle] cards must be an array");
    assert_eq!(dc_cards.len(), 3);
    for expected_uuid in [
        "e528bde5-4ba7-5d85-96a7-0901b510dd26",
        "39cdcf0a-c40d-5fde-a3f1-24d442c7115c",
        "84e424da-70c3-5e1d-b012-595e4c0fb27e",
    ] {
        let card = dc_cards
            .iter()
            .find(|c| c["databaseId"].as_str() == Some(expected_uuid))
            .unwrap_or_else(|| panic!("Double-Cross treachery {expected_uuid} missing"));
        assert_eq!(card["loadGroupId"].as_str(), Some("playerNOutOfPlay"));
        assert_eq!(card["quantity"].as_u64(), Some(1));
    }

    let deck_menu = read_json("json/deckMenu.json");
    let mut menu_ids = Vec::new();
    collect_deck_list_ids(&deck_menu["deckMenu"], &mut menu_ids);
    assert!(menu_ids.iter().any(|id| id == "Elektra (Hero)"));
    assert!(menu_ids.iter().any(|id| id == "Elektra Nemesis (Nemesis)"));

    let packs = tokio_test::block_on(cerebro::get_packs(Some(true))).unwrap();
    let sets = tokio_test::block_on(cerebro::get_sets(Some(true))).unwrap();
    let cards = tokio_test::block_on(cerebro::get_cards(Some(true))).unwrap();
    let mcdb = tokio_test::block_on(marvelcdb::get_cards(Some(true))).unwrap();
    let overrides = AuditOverrides::from_toml(
        &fs::read_to_string("fixtures/audit_overrides.toml")
            .expect("fixtures/audit_overrides.toml must exist"),
    )
    .expect("fixtures/audit_overrides.toml must parse");
    assert!(
        !overrides.overrides.is_empty(),
        "fixtures/audit_overrides.toml must remain valid"
    );
    let pre_built_index = PreBuiltDeckIndex::from_pre_built_decks_json(
        &fs::read_to_string("json/preBuiltDecks.json").expect("json/preBuiltDecks.json must exist"),
    )
    .expect("json/preBuiltDecks.json must parse");

    let report = run_audit(
        &packs,
        &sets,
        &cards,
        &mcdb,
        &AuditOptions {
            pack_query: Some("elektra".to_string()),
            include_cards: true,
            overrides: AuditOverrides::default(),
            pre_built_decks: pre_built_index,
        },
    )
    .expect("Elektra audit should succeed");

    assert!(
        report.is_clean(),
        "expected Elektra audit to be clean without overrides, got: {:?}",
        report.findings
    );
}

// Checks INV-4: Elektra loads Ninja (Supplementary) with visible playerNDeck2 ($HAS_DISCARD = false), menuOptions, Ninja seat ownership, and Option A in-play discard prompt.
#[test]
fn inv4_elektra_ninja_deck_ui_seat_and_discard_prompt() {
    let automation = read_json("json/automation.json");
    let post_load = &automation["automation"]["postLoadActionList"];

    assert!(value_contains_str(
        post_load,
        "d5a7ad10-4622-538d-ac74-2694d1a9fe74"
    ));
    assert!(value_contains_exact_json(
        post_load,
        &json!(["LOAD_CARDS", "Ninja (Supplementary)"])
    ));
    assert!(value_contains_str(post_load, "Ninja Deck"));
    assert!(value_contains_str(post_load, "menuOptions"));
    assert!(value_contains_str(post_load, "SHUFFLE_TOP_N_CARDS"));
    assert!(value_contains_exact_json(
        post_load,
        &json!(["DEFINE", "$PLAYER_N_DECK_2_NO_DISCARD", true])
    ));
    assert!(value_contains_str(post_load, "/cardById/$CARD_ID/owner"));
    assert!(value_contains_str(post_load, "elektraNinjaDiscardPrompt"));

    let action_lists = read_json("json/actionLists.json");
    let discard_prompt = &action_lists["actionLists"]["elektraNinjaDiscardPrompt"];
    assert!(!discard_prompt.is_null());
    assert!(value_contains_str(
        discard_prompt,
        "elektraNinjaDiscardChoice"
    ));

    let prompts = read_json("json/prompts.json");
    let choice = &prompts["prompts"]["elektraNinjaDiscardChoice"];
    let options = choice["options"]
        .as_array()
        .expect("elektraNinjaDiscardChoice.options must be an array");
    assert_eq!(options.len(), 2);

    let opt1 = &options[0]["code"];
    assert!(value_contains_str(opt1, "rotation"));
    assert!(value_contains_str(opt1, "tokens"));
    assert!(value_contains_str(opt1, "Deck2"));
    assert!(value_contains_str(opt1, "SHUFFLE_GROUP"));
    assert!(value_contains_str(opt1, "sides.A.name"));
    assert!(value_contains_str(opt1, "remaining"));

    let opt2 = &options[1]["code"];
    assert!(value_contains_str(opt2, "rotation"));
    assert!(value_contains_str(opt2, "tokens"));
    assert!(value_contains_str(opt2, "sharedEncounterDiscard"));
}

// Checks INV-5: Reusable generic discardOrShuffleIntoDeck actionList & prompt have zero card/set/UUID hardcoding and are wired to Aka, Hand Blademaster, and Hand Archer on load.
#[test]
fn inv5_reusable_discard_or_shuffle_into_deck_hook() {
    let action_lists = read_json("json/actionLists.json");
    let hook = &action_lists["actionLists"]["discardOrShuffleIntoDeck"];
    assert!(
        !hook.is_null(),
        "discardOrShuffleIntoDeck actionList missing"
    );
    assert!(value_contains_str(hook, "discardOrShuffleIntoDeckChoice"));

    let prompts = read_json("json/prompts.json");
    let choice = &prompts["prompts"]["discardOrShuffleIntoDeckChoice"];
    let options = choice["options"]
        .as_array()
        .expect("discardOrShuffleIntoDeckChoice.options must be an array");
    assert_eq!(options.len(), 2);

    let opt1 = &options[0]["code"];
    assert!(value_contains_str(opt1, "deckGroupId"));
    assert!(value_contains_str(opt1, "SHUFFLE_GROUP"));
    assert!(value_contains_str(opt1, "rotation"));
    assert!(value_contains_str(opt1, "tokens"));

    let opt2 = &options[1]["code"];
    assert!(value_contains_str(opt2, "discardGroupId"));
    assert!(value_contains_str(opt2, "rotation"));
    assert!(value_contains_str(opt2, "tokens"));

    for forbidden in [
        "Aka",
        "Hand",
        "Ninja",
        "Elektra",
        "ba68c2c3-1614-5011-9617-6066f144f651",
        "baf8d3eb-ac20-5fae-bb88-72e60e7361cd",
        "39ef68d7-0c39-56fb-bd6f-9b26188e8df3",
    ] {
        assert!(
            !value_contains_str(hook, forbidden),
            "discardOrShuffleIntoDeck must not hardcode {forbidden}"
        );
        assert!(
            !value_contains_str(choice, forbidden),
            "discardOrShuffleIntoDeckChoice must not hardcode {forbidden}"
        );
    }

    let automation = read_json("json/automation.json");
    let post_load = &automation["automation"]["postLoadActionList"];
    assert!(value_contains_str(post_load, "discardOrShuffleIntoDeck"));
    for minion_uuid in [
        "ba68c2c3-1614-5011-9617-6066f144f651",
        "baf8d3eb-ac20-5fae-bb88-72e60e7361cd",
        "39ef68d7-0c39-56fb-bd6f-9b26188e8df3",
    ] {
        assert!(
            value_contains_str(post_load, minion_uuid),
            "postLoadActionList must wire discardOrShuffleIntoDeck for {minion_uuid}"
        );
    }
}

// Checks INV-6: Double-Cross auto-loads its treachery bundle and triggers doubleCrossShuffleTreacheries via discardVictoryChoice without emptying sharedEncounterDeck.
#[test]
fn inv6_double_cross_bundle_and_top_10_shuffle() {
    let automation = read_json("json/automation.json");
    let post_load = &automation["automation"]["postLoadActionList"];
    assert!(value_contains_str(
        post_load,
        "09b3c96c-7510-5a35-b581-f325e8af9f5b"
    ));
    assert!(value_contains_exact_json(
        post_load,
        &json!(["LOAD_CARDS", "Double-Cross [treachery bundle]"])
    ));

    let prompts = read_json("json/prompts.json");
    let victory_opt1 = &prompts["prompts"]["discardVictoryChoice"]["options"][0]["code"];
    assert!(value_contains_str(
        victory_opt1,
        "09b3c96c-7510-5a35-b581-f325e8af9f5b"
    ));
    assert!(value_contains_exact_json(
        victory_opt1,
        &json!(["ACTION_LIST", "doubleCrossShuffleTreacheries"])
    ));

    let action_lists = read_json("json/actionLists.json");
    let shuffle_action = &action_lists["actionLists"]["doubleCrossShuffleTreacheries"];
    assert!(
        !shuffle_action.is_null(),
        "doubleCrossShuffleTreacheries actionList missing"
    );
    assert!(value_contains_str(shuffle_action, "sharedVictoryDisplay"));
    for treachery_uuid in [
        "e528bde5-4ba7-5d85-96a7-0901b510dd26",
        "39cdcf0a-c40d-5fde-a3f1-24d442c7115c",
        "84e424da-70c3-5e1d-b012-595e4c0fb27e",
    ] {
        assert!(
            value_contains_str(shuffle_action, treachery_uuid),
            "doubleCrossShuffleTreacheries must handle {treachery_uuid}"
        );
    }
    assert!(value_contains_str(shuffle_action, "sharedEncounterDeck"));
    assert!(value_contains_str(shuffle_action, "SHUFFLE_TOP_X"));
    assert!(
        !value_contains_str(shuffle_action, "MOVE_STACKS"),
        "doubleCrossShuffleTreacheries must not use MOVE_STACKS out of sharedEncounterDeck"
    );
}

// Checks INV-7: postLoadActionList swaps duplicate Elektra's Sai imageUrl/databaseId on MarvelCDB URL and mc4db imports.
#[test]
fn inv7_elektras_sai_import_duplicate_art_swap() {
    let automation = read_json("json/automation.json");
    let post_load = &automation["automation"]["postLoadActionList"];

    assert!(value_contains_str(post_load, "Elektra's Sai"));
    assert!(value_contains_str(post_load, "/official/63012A.jpg"));
    assert!(value_contains_str(post_load, "/official/63012B.jpg"));
    assert!(value_contains_str(
        post_load,
        "ef9a355e-236a-58d8-ad00-36fbca63fc45"
    ));
    assert!(value_contains_str(
        post_load,
        "2e95845a-3926-5a94-960c-03125f239796"
    ));
}

// Checks INV-8: Elektra (63001B, 63007, 63008, 63009, 63011) and Double-Cross (63034) register Shift+A abilities.
#[test]
fn inv8_elektra_and_double_cross_shift_a_abilities() {
    let automation = read_json("json/automation.json");
    let cards = &automation["automation"]["cards"];

    let elektra_b = &cards["d5a7ad10-4622-538d-ac74-2694d1a9fe74"]["ability"]["B"];
    assert!(value_contains_exact_json(
        elektra_b,
        &json!([
            "SHUFFLE_TOP_N_CARDS",
            "{{$PLAYER_N}}Deck2",
            "sharedEncounterDeck",
            1
        ])
    ));

    for single_uuid in [
        "2f12d9b2-647f-5804-95f4-c5805b700c53", // 63007 Killer Blow
        "b32d369a-475a-5d78-8313-4e116dc9fa40", // 63008 Move Unseen
        "1b4c1bd9-4a65-5fc8-8e00-95acfd5ed370", // 63011 White Tiger
    ] {
        let ability_a = &cards[single_uuid]["ability"]["A"];
        assert!(
            value_contains_exact_json(
                ability_a,
                &json!([
                    "SHUFFLE_TOP_N_CARDS",
                    "{{$PLAYER_N}}Deck2",
                    "sharedEncounterDeck",
                    1
                ])
            ),
            "Shift+A ability missing SHUFFLE_TOP_N_CARDS for {single_uuid}"
        );
    }

    let sai_strike = &cards["b2ceed97-1730-594a-b427-f115ee7d5ec6"]["ability"]["A"];
    assert!(value_contains_str(sai_strike, "Elektra's Sai"));
    assert!(value_contains_str(sai_strike, "$PLAYER_N"));
    assert!(value_contains_str(sai_strike, "SHUFFLE_TOP_N_CARDS"));
    assert!(value_contains_str(sai_strike, "{{$PLAYER_N}}Deck2"));
    assert!(value_contains_str(sai_strike, "sharedEncounterDeck"));

    let double_cross = &cards["09b3c96c-7510-5a35-b581-f325e8af9f5b"]["ability"]["A"];
    assert!(value_contains_exact_json(
        double_cross,
        &json!(["ACTION_LIST", "doubleCrossShuffleTreacheries"])
    ));
}

// Checks INV-9: All modified JSON files parse cleanly, contain zero nested dotted paths in {{...}}, and resolve all Elektra cross-references.
#[test]
fn inv9_json_dragnlang_safety_and_cross_references() {
    let action_lists = read_json("json/actionLists.json");
    let prompts = read_json("json/prompts.json");
    let automation = read_json("json/automation.json");
    let functions = read_json("json/functions.json");
    let pre_built = read_json("json/preBuiltDecks.json");
    let _deck_menu = read_json("json/deckMenu.json");

    assert_no_nested_dotted_interpolation(&action_lists, "json/actionLists.json");
    assert_no_nested_dotted_interpolation(&prompts, "json/prompts.json");
    assert_no_nested_dotted_interpolation(&automation, "json/automation.json");
    assert_no_nested_dotted_interpolation(&functions, "json/functions.json");

    for action_name in [
        "elektraNinjaDiscardPrompt",
        "discardOrShuffleIntoDeck",
        "doubleCrossShuffleTreacheries",
    ] {
        assert!(
            action_lists["actionLists"][action_name].is_array(),
            "missing actionList {action_name}"
        );
    }

    for prompt_name in [
        "elektraNinjaDiscardChoice",
        "discardOrShuffleIntoDeckChoice",
    ] {
        assert!(
            prompts["prompts"][prompt_name].is_object(),
            "missing prompt {prompt_name}"
        );
    }

    for deck_name in ["Ninja (Supplementary)", "Double-Cross [treachery bundle]"] {
        assert!(
            pre_built["preBuiltDecks"][deck_name].is_object(),
            "missing preBuiltDeck {deck_name}"
        );
    }
}
