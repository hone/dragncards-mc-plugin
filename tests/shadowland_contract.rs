use dragncards_mc::cerebro::{Set, SetType};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn read_json(path: &str) -> Value {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid JSON in {path}: {e}"))
}

fn value_contains_str(val: &Value, needle: &str) -> bool {
    match val {
        Value::String(s) => s.contains(needle),
        Value::Array(items) => items.iter().any(|item| value_contains_str(item, needle)),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k.contains(needle) || value_contains_str(v, needle)),
        _ => false,
    }
}

fn value_contains_exact_json(val: &Value, target: &Value) -> bool {
    if val == target {
        return true;
    }
    match val {
        Value::Array(items) => items
            .iter()
            .any(|item| value_contains_exact_json(item, target)),
        Value::Object(map) => map
            .values()
            .any(|item| value_contains_exact_json(item, target)),
        _ => false,
    }
}

fn collect_deck_list_ids(node: &Value, out: &mut Vec<String>) {
    if let Some(deck_lists) = node.get("deckLists").and_then(|v| v.as_array()) {
        for item in deck_lists {
            if let Some(id) = item.get("deckListId").and_then(|v| v.as_str()) {
                out.push(id.to_string());
            }
        }
    }
    if let Some(sub_menus) = node.get("subMenus").and_then(|v| v.as_array()) {
        for sub in sub_menus {
            collect_deck_list_ids(sub, out);
        }
    }
}

fn assert_no_nested_dotted_interpolation(val: &Value, context: &str) {
    const OBJECT_VARS: [&str; 11] = [
        "$GAME",
        "$CARD",
        "$THIS",
        "$TARGET",
        "$ACTIVE_CARD",
        "$DISCARD_CARD",
        "$PROTEGE",
        "$GROUP",
        "$IDENTITY",
        "$VILLAIN",
        "$SCHEME_CARD",
    ];
    match val {
        Value::String(s) => {
            let mut rest = s.as_str();
            while let Some(start) = rest.find("{{") {
                let after_open = &rest[start + 2..];
                if let Some(end) = after_open.find("}}") {
                    let expr = &after_open[..end];
                    if expr.starts_with('$') && expr.contains('.') {
                        for seg in expr.split('.').skip(1) {
                            assert!(
                                !OBJECT_VARS.contains(&seg),
                                "nested dotted object path in {context}: {{{{{expr}}}}}"
                            );
                        }
                    }
                    rest = &after_open[end + 2..];
                } else {
                    break;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_nested_dotted_interpolation(item, context);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                assert_no_nested_dotted_interpolation(v, &format!("{context}.{k}"));
            }
        }
        _ => {}
    }
}

// Checks INV-1: Special Set deserializes cleanly, formats Display as "Special", builds Dark Protégé (Special) with all 16 cards, and omits Special sets from deckMenu.json.
#[test]
fn inv1_special_set_deserializes_displays_builds_and_omits_from_menu() {
    let raw_sets = fs::read_to_string("fixtures/cerebro/sets.json")
        .expect("failed to read fixtures/cerebro/sets.json");
    let sets: Vec<Set> =
        serde_json::from_str(&raw_sets).expect("sets.json must deserialize with SetType::Special");

    let dark_protege = sets
        .iter()
        .find(|s| s.id.to_string() == "e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01")
        .expect("Dark Protégé set missing from sets.json");
    assert_eq!(dark_protege.r#type, SetType::Special);
    assert_eq!(dark_protege.r#type.to_string(), "Special");

    let pre_built = read_json("json/preBuiltDecks.json");
    let decks = pre_built["preBuiltDecks"]
        .as_object()
        .expect("preBuiltDecks must be an object");

    let dp_deck = decks
        .get("Dark Protégé (Special)")
        .expect("Dark Protégé (Special) missing from preBuiltDecks.json");
    let dp_cards = dp_deck["cards"]
        .as_array()
        .expect("Dark Protégé (Special) cards must be an array");
    assert_eq!(dp_cards.len(), 16);

    let villain_count = dp_cards
        .iter()
        .filter(|c| c["loadGroupId"] == "sharedVillainDeck")
        .count();
    let encounter_count = dp_cards
        .iter()
        .filter(|c| c["loadGroupId"] == "sharedEncounterDeck")
        .count();
    assert_eq!(villain_count, 6);
    assert_eq!(encounter_count, 10);

    let sitn_required = decks
        .get("Shadows in the Night (Scenario) [required]")
        .expect("Shadows in the Night (Scenario) [required] missing from preBuiltDecks.json");
    let sitn_req_cards = sitn_required["cards"].as_array().unwrap();
    assert!(sitn_req_cards.len() >= 16);
    let dp_db_ids: HashSet<&str> = dp_cards
        .iter()
        .filter_map(|c| c["databaseId"].as_str())
        .collect();
    let req_db_ids: HashSet<&str> = sitn_req_cards
        .iter()
        .filter_map(|c| c["databaseId"].as_str())
        .collect();
    assert!(dp_db_ids.is_subset(&req_db_ids));

    let deck_menu = read_json("json/deckMenu.json");
    let mut menu_ids = Vec::new();
    collect_deck_list_ids(&deck_menu["deckMenu"], &mut menu_ids);
    assert!(
        !menu_ids.iter().any(|id| id == "Dark Protégé (Special)"),
        "Dark Protégé (Special) must be omitted from deckMenu.json"
    );
}

// Checks INV-2: Scenarios with villains in required sets emit ["LOAD_MODE"], while villain-less scenarios do not.
#[test]
fn inv2_shadows_in_the_night_emits_load_mode_without_polluting_villain_less_scenarios() {
    let pre_built = read_json("json/preBuiltDecks.json");
    let decks = &pre_built["preBuiltDecks"];

    let sitn = decks
        .get("Shadows in the Night (Scenario)")
        .expect("Shadows in the Night (Scenario) missing from preBuiltDecks.json");
    assert!(
        value_contains_exact_json(&sitn["postLoadActionList"], &json!(["LOAD_MODE"])),
        "Shadows in the Night (Scenario) must emit [\"LOAD_MODE\"]"
    );

    let art_museum = &decks["Art Museum Heist (Scenario)"];
    assert!(
        !value_contains_exact_json(&art_museum["postLoadActionList"], &json!(["LOAD_MODE"])),
        "Art Museum Heist (Scenario) must not emit [\"LOAD_MODE\"]"
    );

    let wrecking_crew = &decks["Wrecking Crew (Scenario)"];
    assert!(
        !value_contains_exact_json(&wrecking_crew["postLoadActionList"], &json!(["LOAD_MODE"])),
        "Wrecking Crew (Scenario) must not emit [\"LOAD_MODE\"]"
    );
}

// Checks INV-3: Dark Protégé special set stays free of scenario-specific post_load_action_list hooks.
#[test]
fn inv3_dark_protege_has_no_scenario_specific_post_load_hook() {
    assert!(
        !Path::new("fixtures/post_load_action_list/e98cf9ef-7a24-4f3f-9c7d-46f5d9638d01.json")
            .exists(),
        "Dark Protégé must not have a scenario-specific post_load_action_list fixture"
    );

    let pre_built = read_json("json/preBuiltDecks.json");
    let dp = pre_built["preBuiltDecks"]
        .get("Dark Protégé (Special)")
        .expect("Dark Protégé (Special) missing from preBuiltDecks.json");
    assert!(
        dp.get("postLoadActionList")
            .map(Value::is_null)
            .unwrap_or(true),
        "Dark Protégé (Special) must not carry a postLoadActionList"
    );
}

// Checks INV-4: SET_VILLAIN_HEALTH reads $CARD.currentFace hitPointsFixed and hitPointsScaling instead of hardcoded sides.A.
#[test]
fn inv4_set_villain_health_reads_current_face() {
    let functions = read_json("json/functions.json");
    let svh_code = &functions["functions"]["SET_VILLAIN_HEALTH"]["code"];

    assert!(value_contains_str(
        svh_code,
        "$CARD.currentFace.hitPointsFixed"
    ));
    assert!(value_contains_str(
        svh_code,
        "$CARD.currentFace.hitPointsScaling"
    ));
    assert!(!value_contains_str(
        svh_code,
        "$CARD.sides.A.hitPointsFixed"
    ));
    assert!(!value_contains_str(
        svh_code,
        "$CARD.sides.A.hitPointsScaling"
    ));
}

// Checks INV-5: Expert postLoadActionList resets stale $VILLAIN_CARD and guards stage == "A" flip with $VILLAIN_CARD.sides.B.type == "Villain".
#[test]
fn inv5_expert_stage_a_flip_guards_for_double_sided_villains() {
    let automation = read_json("json/automation.json");
    let post_load = &automation["automation"]["postLoadActionList"];

    assert!(
        value_contains_exact_json(post_load, &json!(["DEFINE", "$VILLAIN_CARD", null])),
        "postLoadActionList must reset $VILLAIN_CARD to null before scanning sharedVillain"
    );

    let expected_guard = json!([
        "AND",
        ["EQUAL", "$VILLAIN_CARD.sides.A.stage", "A"],
        ["EQUAL", "$VILLAIN_CARD.sides.B.type", "Villain"],
        ["EQUAL", "$GAME.mode", "expert"]
    ]);
    let expected_guard_alt = json!([
        "AND",
        ["EQUAL", "$VILLAIN_CARD.sides.A.stage", "A"],
        ["EQUAL", "$GAME.mode", "expert"],
        ["EQUAL", "$VILLAIN_CARD.sides.B.type", "Villain"]
    ]);

    assert!(
        value_contains_exact_json(post_load, &expected_guard)
            || value_contains_exact_json(post_load, &expected_guard_alt),
        "postLoadActionList must guard Expert stage A flip with $VILLAIN_CARD.sides.B.type == \"Villain\""
    );
}

// Checks INV-6: Dark Protégé 6x5 linked matrix, scenario-agnostic $POST_SELECT_ACTION_LIST prompt/selector, indexed random lookup, and deletion of unchosen cards.
#[test]
fn inv6_dark_protege_linked_matrix_prompt_and_deletion() {
    let expected_matrix: [(&str, &str, [&str; 5]); 6] = [
        (
            "Archpriestess",
            "e50e280b-117d-513f-b748-7c90ce17cad8",
            [
                "f34cc38c-a3d7-5553-a9a1-9408e95ac2de", // 65019
                "2f13b64f-6033-5059-a6b4-87ec87bb76f6", // 65022
                "7b9c76a2-9879-5d37-9b71-4b9a88c932fd", // 65023
                "54eff049-7c38-5662-ad97-a21e8b2ff216", // 65024
                "d0fa600e-c6f1-560d-a9b6-2cab43a2494b", // 65026
            ],
        ),
        (
            "Daredevil",
            "83825da9-eb57-51de-a1e3-37067a316361",
            [
                "f34cc38c-a3d7-5553-a9a1-9408e95ac2de", // 65019
                "ffd97c5e-58e9-50f0-8da5-c07da07ab7dd", // 65021
                "7b9c76a2-9879-5d37-9b71-4b9a88c932fd", // 65023
                "afd7172c-e914-5c36-ba01-f3193f9f1bbd", // 65025
                "a614bf2d-32bf-5550-9458-3846e61fb845", // 65027
            ],
        ),
        (
            "Elektra",
            "fc16a2c1-c541-5565-9571-a84cfef733fb",
            [
                "4a3ca909-01d1-5562-ae20-db8fd710a836", // 65018
                "ffd97c5e-58e9-50f0-8da5-c07da07ab7dd", // 65021
                "7b9c76a2-9879-5d37-9b71-4b9a88c932fd", // 65023
                "54eff049-7c38-5662-ad97-a21e8b2ff216", // 65024
                "a614bf2d-32bf-5550-9458-3846e61fb845", // 65027
            ],
        ),
        (
            "Gorgon",
            "4a22b4b3-428f-5cc3-a712-c799686a20f2",
            [
                "f34cc38c-a3d7-5553-a9a1-9408e95ac2de", // 65019
                "ba18bd46-da41-54b6-b6f4-9771bb7002f5", // 65020
                "2f13b64f-6033-5059-a6b4-87ec87bb76f6", // 65022
                "afd7172c-e914-5c36-ba01-f3193f9f1bbd", // 65025
                "d0fa600e-c6f1-560d-a9b6-2cab43a2494b", // 65026
            ],
        ),
        (
            "Lady Bullseye",
            "3a598823-08d7-556b-a7b0-e08e76ac5b0b",
            [
                "4a3ca909-01d1-5562-ae20-db8fd710a836", // 65018
                "ba18bd46-da41-54b6-b6f4-9771bb7002f5", // 65020
                "ffd97c5e-58e9-50f0-8da5-c07da07ab7dd", // 65021
                "afd7172c-e914-5c36-ba01-f3193f9f1bbd", // 65025
                "d0fa600e-c6f1-560d-a9b6-2cab43a2494b", // 65026
            ],
        ),
        (
            "White Tiger",
            "5611808a-5dee-522d-b98f-0c3d215f224c",
            [
                "4a3ca909-01d1-5562-ae20-db8fd710a836", // 65018
                "ba18bd46-da41-54b6-b6f4-9771bb7002f5", // 65020
                "2f13b64f-6033-5059-a6b4-87ec87bb76f6", // 65022
                "54eff049-7c38-5662-ad97-a21e8b2ff216", // 65024
                "a614bf2d-32bf-5550-9458-3846e61fb845", // 65027
            ],
        ),
    ];

    // Cross-check the matrix independently against fixtures/cerebro/cards.json Linked(...) rules.
    let linked_id_by_uuid: [(&str, &str); 10] = [
        ("f34cc38c-a3d7-5553-a9a1-9408e95ac2de", "65019"),
        ("4a3ca909-01d1-5562-ae20-db8fd710a836", "65018"),
        ("ba18bd46-da41-54b6-b6f4-9771bb7002f5", "65020"),
        ("ffd97c5e-58e9-50f0-8da5-c07da07ab7dd", "65021"),
        ("2f13b64f-6033-5059-a6b4-87ec87bb76f6", "65022"),
        ("7b9c76a2-9879-5d37-9b71-4b9a88c932fd", "65023"),
        ("54eff049-7c38-5662-ad97-a21e8b2ff216", "65024"),
        ("afd7172c-e914-5c36-ba01-f3193f9f1bbd", "65025"),
        ("d0fa600e-c6f1-560d-a9b6-2cab43a2494b", "65026"),
        ("a614bf2d-32bf-5550-9458-3846e61fb845", "65027"),
    ];
    let cerebro_cards = read_json("fixtures/cerebro/cards.json");
    let cards_arr = cerebro_cards.as_array().unwrap();
    for (villain_name, _, linked_uuids) in &expected_matrix {
        for linked_uuid in linked_uuids {
            let cerebro_id = linked_id_by_uuid
                .iter()
                .find(|(u, _)| u == linked_uuid)
                .unwrap()
                .1;
            let card = cards_arr
                .iter()
                .find(|c| c["Id"] == cerebro_id)
                .expect("linked card missing from cerebro/cards.json");
            let first_line = card["Rules"].as_str().unwrap().lines().next().unwrap();
            assert!(
                first_line.contains(villain_name),
                "expected {cerebro_id} first line `{first_line}` to link {villain_name}"
            );
        }
    }

    let prompts = read_json("json/prompts.json");
    let prompt = prompts["prompts"]
        .get("shadowlandDarkProtegePrompt")
        .expect("shadowlandDarkProtegePrompt missing from json/prompts.json");
    assert_eq!(
        prompt["args"],
        json!(["$PLAYER", "$POST_SELECT_ACTION_LIST"])
    );
    let options = prompt["options"].as_array().unwrap();
    assert_eq!(options.len(), 7);
    assert!(value_contains_str(&prompt["options"], "random"));
    for (_, villain_uuid, _) in &expected_matrix {
        assert!(
            value_contains_str(&prompt["options"], villain_uuid),
            "prompt missing option for {villain_uuid}"
        );
    }
    assert!(value_contains_str(
        &prompt["options"],
        "SHADOWLAND_SELECT_DARK_PROTEGE"
    ));
    assert!(value_contains_str(
        &prompt["options"],
        "$POST_SELECT_ACTION_LIST"
    ));

    let functions = read_json("json/functions.json");
    let selector = functions["functions"]
        .get("SHADOWLAND_SELECT_DARK_PROTEGE")
        .expect("SHADOWLAND_SELECT_DARK_PROTEGE missing from json/functions.json");
    assert_eq!(
        selector["args"],
        json!(["$VILLAIN_DB_ID", "$POST_SELECT_ACTION_LIST"])
    );
    let code = &selector["code"];
    assert!(value_contains_str(code, "RANDOM_INT"));
    assert!(value_contains_str(code, "$PROTEGE_IDS.[$RAND_IDX]"));
    assert!(value_contains_str(code, "DELETE_CARD"));
    assert!(value_contains_exact_json(
        code,
        &json!(["ACTION_LIST", "$POST_SELECT_ACTION_LIST"])
    ));
    assert!(!value_contains_str(code, "onDiscardActionList"));
    assert!(!value_contains_str(code, "shadowsInTheNightFlipVillain"));
    for (_, villain_uuid, linked_uuids) in &expected_matrix {
        assert!(value_contains_str(code, villain_uuid));
        for linked_uuid in linked_uuids {
            assert!(value_contains_str(code, linked_uuid));
        }
    }
}

// Checks INV-7: Generic onDiscardActionList card property + DISCARD_CARD dispatch + Shadows in the Night Side A -> B flip and shared health helper.
#[test]
fn inv7_generic_on_discard_action_list_and_shadows_in_the_night_flip() {
    let card_props = read_json("json/cardProperties.json");
    assert_eq!(
        card_props["cardProperties"]["onDiscardActionList"],
        json!({"type": "string", "default": null})
    );

    let functions = read_json("json/functions.json");
    let discard_code = &functions["functions"]["DISCARD_CARD"]["code"];
    assert!(value_contains_str(
        discard_code,
        "$DISCARD_CARD.onDiscardActionList"
    ));
    assert!(value_contains_exact_json(
        discard_code,
        &json!(["ACTION_LIST", "$DISCARD_CARD.onDiscardActionList"])
    ));
    assert!(!value_contains_str(discard_code, "Dark Protégé"));
    assert!(!value_contains_str(discard_code, "Shadows in the Night"));
    assert!(!value_contains_str(
        discard_code,
        "shadowsInTheNightFlipVillain"
    ));

    let action_lists = read_json("json/actionLists.json");
    let reveal = action_lists["actionLists"]
        .get("shadowsInTheNightRevealVillain")
        .expect("shadowsInTheNightRevealVillain missing from json/actionLists.json");
    assert!(value_contains_str(reveal, "onDiscardActionList"));
    assert!(value_contains_str(reveal, "shadowsInTheNightFlipVillain"));
    assert!(value_contains_exact_json(
        reveal,
        &json!(["ACTION_LIST", "shadowsInTheNightSetHealth"])
    ));

    let set_health = action_lists["actionLists"]
        .get("shadowsInTheNightSetHealth")
        .expect("shadowsInTheNightSetHealth missing from json/actionLists.json");
    assert!(value_contains_str(set_health, "SET_VILLAIN_HEALTH"));
    assert!(value_contains_str(set_health, "$GAME.numPlayers"));

    let flip = action_lists["actionLists"]
        .get("shadowsInTheNightFlipVillain")
        .expect("shadowsInTheNightFlipVillain missing from json/actionLists.json");
    assert!(value_contains_str(flip, "onDiscardActionList"));
    assert!(value_contains_exact_json(flip, &Value::Null));
    assert!(value_contains_str(flip, "tokens/tough"));
    assert!(value_contains_exact_json(
        flip,
        &json!(["ACTION_LIST", "shadowsInTheNightSetHealth"])
    ));
    assert!(value_contains_str(
        flip,
        "c77ae08d-84ec-5092-a099-99aa1c92a389"
    ));
    assert!(value_contains_str(flip, "DEAL_ENCOUNTER_CARD"));

    let automation = read_json("json/automation.json");
    let cards = &automation["automation"]["cards"];
    assert!(value_contains_str(
        &cards["808c4d4b-491b-5332-9372-16fa15967b68"]["ability"]["B"],
        "shadowsInTheNightFlipVillain"
    ));
    assert!(value_contains_str(
        &cards["7f2a1a10-4dfe-5a1f-993d-46c2a1b09a1a"]["ability"]["B"],
        "shadowsInTheNightFlipVillain"
    ));
}

// Checks INV-8: Shadow Labyrinth moves Trap! cards before narrowing sharedEncounter2Deck.onCardEnter, introduces SHUFFLE_TOP_N_CARDS, and wires 2A/65041/65045 with PREV guard.
#[test]
fn inv8_shadow_labyrinth_trap_deck_on_card_enter_and_shuffle_top_n() {
    let sl_hook =
        read_json("fixtures/post_load_action_list/e9e0bd46-428d-4599-835e-2e3b148df684.json");
    let actions = sl_hook
        .as_array()
        .expect("Shadow Labyrinth post_load_action_list must be an array");

    let trap_move_idx = actions
        .iter()
        .position(|step| {
            value_contains_str(step, "Trap!") && value_contains_str(step, "sharedEncounter2Deck")
        })
        .expect("Trap! card move to sharedEncounter2Deck missing");

    let on_card_enter_idx = actions
        .iter()
        .position(|step| value_contains_str(step, "/groupById/sharedEncounter2Deck/onCardEnter"))
        .expect("SET /groupById/sharedEncounter2Deck/onCardEnter missing");

    assert!(
        trap_move_idx < on_card_enter_idx,
        "Trap! cards must move into sharedEncounter2Deck before narrowing onCardEnter"
    );

    let on_card_enter_step = &actions[on_card_enter_idx];
    assert!(
        value_contains_exact_json(
            on_card_enter_step,
            &json!({"currentSide": "B", "controller": "shared", "inPlay": false})
        ),
        "onCardEnter must drop deckGroupId and discardGroupId"
    );

    let game_props = read_json("json/gameProperties.json");
    assert!(
        game_props["gameProperties"].get("trapDeckActive").is_none(),
        "gameProperties.json must not contain trapDeckActive"
    );

    let functions = read_json("json/functions.json");
    let discard_code = &functions["functions"]["DISCARD_CARD"]["code"];
    assert!(!value_contains_str(discard_code, "Trap!"));
    assert!(!value_contains_str(discard_code, "sharedEncounter2Discard"));

    let shuffle_top_n = functions["functions"]
        .get("SHUFFLE_TOP_N_CARDS")
        .expect("SHUFFLE_TOP_N_CARDS missing from json/functions.json");
    assert_eq!(
        shuffle_top_n["args"],
        json!(["$SOURCE_GROUP_ID", "$DEST_GROUP_ID", "$COUNT"])
    );

    let automation = read_json("json/automation.json");
    let cards = &automation["automation"]["cards"];

    let chamber = &cards["2ce1d3ce-bcfc-5591-b4de-a3a8f5d03d69"];
    let chamber_rule = &chamber["rules"]["chamberOfVileSecretsEnteredPlay"];
    assert!(value_contains_exact_json(
        &chamber_rule["listenTo"],
        &json!("/cardById/$THIS_ID/inPlay")
    ));
    assert!(
        value_contains_exact_json(&chamber_rule["condition"], &json!(["PREV", "$THIS.inPlay"])),
        "chamberOfVileSecretsEnteredPlay must guard against re-triggering on in-play moves via PREV"
    );
    assert!(value_contains_str(
        &chamber_rule["then"],
        "shadowLabyrinthRevealProtege"
    ));
    assert!(value_contains_str(
        &chamber["ability"]["A"],
        "shadowLabyrinthRevealProtege"
    ));

    let lord_deathstrike = &cards["904b92f7-3bf4-55b0-9013-59e4a653be6a"];
    assert!(value_contains_str(
        &lord_deathstrike["ability"]["A"],
        "SHUFFLE_TOP_N_CARDS"
    ));

    let sudden_shift = &cards["6367c1a8-8e45-5f32-a3eb-1ad6e35bed08"];
    assert!(value_contains_str(
        &sudden_shift["ability"]["A"],
        "MOVE_STACKS"
    ));
    assert!(value_contains_str(
        &sudden_shift["ability"]["A"],
        "SHUFFLE_TOP_N_CARDS"
    ));

    let action_lists = read_json("json/actionLists.json");
    let reveal_protege = action_lists["actionLists"]
        .get("shadowLabyrinthRevealProtege")
        .expect("shadowLabyrinthRevealProtege missing from json/actionLists.json");
    assert!(value_contains_str(
        reveal_protege,
        "4f1e9d17-d767-5788-b926-1ad31573db01"
    ));
    assert!(value_contains_str(reveal_protege, "parentCardId"));
    assert!(value_contains_str(reveal_protege, "SET_VILLAIN_HEALTH"));
}

// Checks INV-9: Heart of Shadow places 1 Creeping Corruption (65072A) per player, sets extras aside, and shuffles sharedEncounterDeck.
#[test]
fn inv9_heart_of_shadow_creeping_corruption_setup() {
    let hos_hook =
        read_json("fixtures/post_load_action_list/39366d43-85ca-4209-af92-b2d308fba546.json");
    assert!(value_contains_str(
        &hos_hook,
        "105d83d1-892f-5ac7-a4b6-92e3eb6b0d19"
    ));
    assert!(value_contains_str(&hos_hook, "$PLAYER_ORDER"));
    assert!(value_contains_str(&hos_hook, "Play1"));
    assert!(value_contains_str(&hos_hook, "sharedOutOfPlay"));
    assert!(value_contains_exact_json(
        &hos_hook,
        &json!(["SHUFFLE_GROUP", "sharedEncounterDeck"])
    ));
}

// Checks INV-10: JSON validity, no nested dotted {{...}} interpolations, TSV UUID coverage, announcements, and scenario tracker updates.
#[test]
fn inv10_dragnlang_json_safety_and_cross_references() {
    let json_files = [
        "json/cardProperties.json",
        "json/functions.json",
        "json/prompts.json",
        "json/actionLists.json",
        "json/automation.json",
        "json/announcements.json",
        "fixtures/post_load_action_list/5192debf-5c1a-4c4a-b40a-219333fb1747.json",
        "fixtures/post_load_action_list/e9e0bd46-428d-4599-835e-2e3b148df684.json",
        "fixtures/post_load_action_list/39366d43-85ca-4209-af92-b2d308fba546.json",
    ];
    for path in json_files {
        let val = read_json(path);
        assert_no_nested_dotted_interpolation(&val, path);
    }

    let tsv = fs::read_to_string("marvelcdb.tsv").expect("failed to read marvelcdb.tsv");
    let required_uuids = [
        "808c4d4b-491b-5332-9372-16fa15967b68", // 65001
        "7f2a1a10-4dfe-5a1f-993d-46c2a1b09a1a", // 65002
        "c77ae08d-84ec-5092-a099-99aa1c92a389", // 65003
        "8d1a7d56-9371-5020-b5c0-76e05d03afa3", // 65004
        "e50e280b-117d-513f-b748-7c90ce17cad8", // 65012
        "83825da9-eb57-51de-a1e3-37067a316361", // 65013
        "fc16a2c1-c541-5565-9571-a84cfef733fb", // 65014
        "4a22b4b3-428f-5cc3-a712-c799686a20f2", // 65015
        "3a598823-08d7-556b-a7b0-e08e76ac5b0b", // 65016
        "5611808a-5dee-522d-b98f-0c3d215f224c", // 65017
        "4a3ca909-01d1-5562-ae20-db8fd710a836", // 65018
        "f34cc38c-a3d7-5553-a9a1-9408e95ac2de", // 65019
        "ba18bd46-da41-54b6-b6f4-9771bb7002f5", // 65020
        "ffd97c5e-58e9-50f0-8da5-c07da07ab7dd", // 65021
        "2f13b64f-6033-5059-a6b4-87ec87bb76f6", // 65022
        "7b9c76a2-9879-5d37-9b71-4b9a88c932fd", // 65023
        "54eff049-7c38-5662-ad97-a21e8b2ff216", // 65024
        "afd7172c-e914-5c36-ba01-f3193f9f1bbd", // 65025
        "d0fa600e-c6f1-560d-a9b6-2cab43a2494b", // 65026
        "a614bf2d-32bf-5550-9458-3846e61fb845", // 65027
        "4f1e9d17-d767-5788-b926-1ad31573db01", // 65037
        "2ce1d3ce-bcfc-5591-b4de-a3a8f5d03d69", // 65039
        "904b92f7-3bf4-55b0-9013-59e4a653be6a", // 65041
        "6367c1a8-8e45-5f32-a3eb-1ad6e35bed08", // 65045
        "105d83d1-892f-5ac7-a4b6-92e3eb6b0d19", // 65072
    ];
    for uuid in required_uuids {
        assert!(
            tsv.contains(uuid),
            "Shadowland card UUID {uuid} missing from marvelcdb.tsv"
        );
    }

    let announcements = read_json("json/announcements.json");
    assert!(
        value_contains_str(&announcements, "Shadowland"),
        "json/announcements.json must include Shadowland announcement"
    );

    let tracker = fs::read_to_string("docs/SCENARIO_TRACKER.md")
        .expect("failed to read docs/SCENARIO_TRACKER.md");
    for scenario_uuid in [
        "5192debf-5c1a-4c4a-b40a-219333fb1747",
        "e9e0bd46-428d-4599-835e-2e3b148df684",
        "39366d43-85ca-4209-af92-b2d308fba546",
    ] {
        assert!(
            tracker
                .lines()
                .any(|line| line.contains("[x]") && line.contains(scenario_uuid)),
            "docs/SCENARIO_TRACKER.md must mark {scenario_uuid} as [x]"
        );
    }
}
