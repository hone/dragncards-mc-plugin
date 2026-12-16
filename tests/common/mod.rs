use serde_json::Value;
use std::fs;

pub fn read_json(path: &str) -> Value {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid JSON in {path}: {e}"))
}

pub fn value_contains_str(val: &Value, needle: &str) -> bool {
    match val {
        Value::String(s) => s.contains(needle),
        Value::Array(items) => items.iter().any(|item| value_contains_str(item, needle)),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k.contains(needle) || value_contains_str(v, needle)),
        _ => false,
    }
}

pub fn value_contains_exact_json(val: &Value, target: &Value) -> bool {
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

pub fn collect_deck_list_ids(node: &Value, out: &mut Vec<String>) {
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

pub fn assert_no_nested_dotted_interpolation(val: &Value, context: &str) {
    const OBJECT_VARS: [&str; 13] = [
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
        "$SOURCE_GROUP",
        "$CARD_ITEM",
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
