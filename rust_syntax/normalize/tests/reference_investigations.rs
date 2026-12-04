use mtgish_ast::{corpus, ir::*, lower, mtg_types::OracleCard, unified, validate};
use serde_json::{json, Value};
fn source_card(name: &str) -> OracleCard {
    include_str!("fixtures/reference_investigations.ronl")
        .lines()
        .map(|l| ron::from_str(l).unwrap())
        .find(|s| {
            corpus::Identity::of(s)
                .unwrap()
                .names
                .iter()
                .any(|n| n == name)
        })
        .unwrap()
}
fn card(name: &str) -> Card {
    let source = source_card(name);
    let c = lower::card(&source).unwrap();
    validate::card(&c).unwrap();
    c
}
fn find<'a>(v: &'a Value, kind: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if v["kind"] == kind {
                return Some(&v["args"]);
            }
            m.values().find_map(|x| find(x, kind))
        }
        Value::Array(a) => a.iter().find_map(|x| find(x, kind)),
        _ => None,
    }
}
#[test]
fn creativity_draw_and_discard_share_a_pre_draw_number() {
    let c = serde_json::to_value(card("Laquatus's Creativity")).unwrap();
    let bound = find(&c, "BindValue").unwrap();
    assert!(bound["value"].to_string().contains("Hand"));
    let draw = find(&c, "Draw").unwrap();
    let discard = find(&c, "Discard").unwrap();
    assert_eq!(draw["amount"], discard["amount"]);
    assert_eq!(draw["amount"]["kind"], "BoundValue");
}
#[test]
fn ambergris_uses_one_optional_compound_payment_and_its_choice() {
    let c = serde_json::to_value(card("Ambergris, Agent of Law")).unwrap();
    let pay = find(&c, "PayCost").unwrap();
    assert_eq!(pay["optional"], true);
    let parts = pay["cost"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert!(parts[0].get("PlayerAction").is_some());
    assert_eq!(
        parts[1],
        json!({"Draw":{"count":{"kind":"Constant","args":2}}})
    );
    assert!(find(&c, "PaymentChosen").is_some());
}
#[test]
fn villainous_choice_retains_its_marker_and_option_programs() {
    let c = serde_json::to_value(card("Missy")).unwrap();
    let choice = find(&c, "ChooseAction").unwrap();
    assert_eq!(choice["villainous"], true);
    assert_eq!(choice["options"].as_array().unwrap().len(), 2);
    assert!(find(&c, "ChooseOne").is_none());
}

#[test]
fn great_intelligences_plan_keeps_the_chooser_and_caster_distinct() {
    let card = serde_json::to_value(card("Great Intelligence's Plan")).unwrap();
    let choice = find(&card, "ChooseAction").unwrap();
    let chooser = &choice["actor"];
    assert_eq!(chooser["args"]["kind"], "Target");
    let discard = find(&choice["options"][0], "Discard").unwrap();
    assert_eq!(&discard["players"], chooser);
    let optional = find(&choice["options"][1], "Optional").unwrap();
    let controller = json!({"kind":"AbilityController"});
    assert_eq!(optional["decider"], controller);
    let play = find(optional, "PlayCards").unwrap();
    assert_eq!(play["actor"], json!({"kind":"One","args":controller}));
    let hand = &play["cards"]["args"]["scope"]["Players"];
    assert_eq!(hand["zone"], "Hand");
    assert_eq!(hand["players"], play["actor"]);
}

#[test]
fn search_and_play_fallbacks_keep_their_original_zone() {
    let pathmaker = serde_json::to_value(card("Guidelight Pathmaker")).unwrap();
    let search = find(&pathmaker, "Optional").unwrap();
    let steps = find(search, "Group").unwrap();
    let after_place = &steps["instructions"][3]["args"]["operation"]["args"];
    assert_eq!(after_place["objects"]["kind"], "InZone");
    assert_eq!(after_place["objects"]["args"]["zone"], "Library");
    assert!(after_place["destination"].get("OwnersHand").is_some());

    let enigma = unified::lower(&source_card("Enigma Sphinx Avatar"));
    assert!(enigma.diagnostics.is_empty(), "{:?}", enigma.diagnostics);
    let enigma = serde_json::to_value(&enigma.card.faces[0]).unwrap();
    let reorder = find(&enigma, "ReorderLibrary").unwrap();
    assert_eq!(reorder["objects"]["kind"], "InZone");
    assert_eq!(reorder["objects"]["args"]["zone"], "Library");
    assert_eq!(reorder["end"], "Bottom");
}

#[test]
fn merchant_follows_a_performed_search_and_results_require_an_entry() {
    let merchant = serde_json::to_value(card("Unlucky Cabbage Merchant")).unwrap();
    let optional = find(&merchant, "Optional").unwrap();
    let guard = find(optional, "If").unwrap();
    assert_eq!(guard["condition"]["kind"], "Searched");
    assert_eq!(find(&guard["then"], "Move").unwrap()["destination"]["Library"]["position"], "Bottom");
    assert!(find(&guard["then"], "Shuffle").is_some());
    assert_eq!(guard["otherwise"]["instructions"], json!([]));

    let unexpected = serde_json::to_value(card("Unexpected Results")).unwrap();
    let ability = &unexpected["abilities"][0];
    let land_branch = &ability["args"]["body"]["instructions"][3]["args"]["then"];
    let placed_land = &land_branch["instructions"][0]["args"]["body"]["instructions"][0];
    let guard = &land_branch["instructions"][1]["args"];
    assert_eq!(placed_land["args"]["operation"]["kind"], "Move");
    let matched = &guard["condition"]["args"];
    assert_eq!(matched["filter"], json!({"kind":"InZone","args":{"Shared":"Battlefield"}}));
    assert_eq!(matched["object"]["args"]["result"], placed_land["args"]["result"]);
    let returns = find(&guard["then"], "Move").unwrap();
    assert_eq!(returns["objects"]["args"]["kind"], "Source");
    assert!(returns["destination"].get("OwnersHand").is_some());
}


#[test]
fn reflexive_compound_costs_trigger_from_payment_including_replaced_draws() {
    for name in ["Ambergris, Agent of Balance", "Ambergris, Agent of Tyranny"] {
        let c = serde_json::to_value(card(name)).unwrap();
        let pay = find(&c, "PayCost").unwrap();
        assert_eq!(pay["cost"]["parts"].as_array().unwrap().len(), 2);
        assert_eq!(pay["optional"], true);
        assert!(find(&c, "Optional").is_none());
        let trigger = find(&c, "ReflexiveTrigger").unwrap();
        let result = trigger["performed"].clone();
        fn payment_receipt(v: &Value) -> Option<&Value> {
            if v["kind"] == "Effect" && v["args"]["operation"]["kind"] == "PayCost" {
                return Some(&v["args"]["result"]);
            }
            match v {
                Value::Object(m) => m.values().find_map(payment_receipt),
                Value::Array(a) => a.iter().find_map(payment_receipt),
                _ => None,
            }
        }
        assert_eq!(Some(&result), payment_receipt(&c), "{c}");
    }
}
