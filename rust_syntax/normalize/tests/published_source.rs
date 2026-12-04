use mtgish_ast::{mtg_types::OracleCard, pipeline, validate};
use serde_json::{json, Value};

fn args_of<'a>(node: &'a Value, kind: &str) -> Option<&'a Value> {
    if node["kind"] == kind {
        return node.get("args");
    }
    match node {
        Value::Array(items) => items.iter().find_map(|item| args_of(item, kind)),
        Value::Object(fields) => fields.values().find_map(|item| args_of(item, kind)),
        _ => None,
    }
}

#[test]
fn published_december_source_preserves_the_original_bindings() {
    let mut checked = 0;
    // These rows are verbatim from MTGish 20261203.2, including the old
    // compound hand instructions and the implicit damage-role references.
    for row in include_str!("fixtures/published_source.ronl").lines() {
        let source: OracleCard = ron::from_str(row).unwrap();
        let card = pipeline::finalize(&source)
            .unwrap_or_else(|diagnostics| panic!("{row}\n{diagnostics:?}"));
        validate::card(&card).unwrap();
        let name = card.name.as_str();
        let abilities = serde_json::to_value(&card.abilities).unwrap();
        let damage_source = json!({"kind":"Damage","args":"Source"});
        match name {
            "Greatbow Doyen" => {
                let damage = args_of(&abilities, "DealDamage").unwrap();
                assert_eq!(damage["source"], damage_source);
                assert_eq!(
                    args_of(&damage["recipients"], "ControllerOf").unwrap(),
                    &json!({"kind":"Damage","args":"Recipient"})
                );
            }
            "Judgment of Alexander" => {
                let trigger = args_of(&abilities, "ReflexiveTrigger").unwrap();
                let damage = args_of(&trigger["body"], "DealDamageFromEach").unwrap();
                assert_eq!(
                    args_of(&damage["recipients"], "One").unwrap(),
                    &damage_source
                );
            }
            "Stronghold Gambit" => {
                let body = args_of(&abilities, "Spell").unwrap()["body"]["instructions"]
                    .as_array()
                    .unwrap()
                    .as_slice();
                let [choose, reveal, place] = body else {
                    panic!("{body:?}");
                };
                assert_eq!(
                    args_of(choose, "ChooseValue").unwrap()["terms"]["secret"],
                    true
                );
                assert!(args_of(reveal, "RevealChoices").is_some());
                assert!(args_of(place, "Move").is_some());
            }
            "Transcendent Archaic" => {
                let optional = args_of(&abilities, "Optional").unwrap();
                let body = optional["body"]["instructions"].as_array().unwrap();
                assert!(args_of(&body[0], "Draw").is_some());
                let when_drawn = args_of(&body[1], "If").unwrap();
                assert_eq!(
                    args_of(&when_drawn["condition"], "Performed").unwrap(),
                    &body[0]["args"]["result"],
                );
                assert!(args_of(&when_drawn["then"], "Discard").is_some());
            }
            "Treacherous Urge" | "Zara, Renegade Recruiter" => {
                let body =
                    &abilities.as_array().unwrap().last().unwrap()["args"]["body"]["instructions"];
                let observation = if name == "Treacherous Urge" {
                    "Reveal"
                } else {
                    "LookAt"
                };
                assert!(args_of(&body[0], observation).is_some());
                let optional = args_of(&body[1], "Optional").unwrap();
                assert!(args_of(optional, "ChooseObjects").is_some());
                assert!(args_of(optional, "Move").is_some());
                let followup = args_of(optional, "If").unwrap();
                assert!(args_of(&followup["condition"], "Transition").is_some());
                assert!(args_of(&followup["then"], "CreateDelayedTrigger").is_some());
            }
            _ => panic!("unexpected Source fixture {name}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 6);
}

#[test]
fn vengeance_record_has_distinct_layout_and_two_lowered_faces() {
    let source: OracleCard = ron::from_str(include_str!("fixtures/vengeance.ronl").trim()).unwrap();
    let lowered = mtgish_ast::unified::lower(&source);
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    validate::unified(&lowered.card).unwrap();
    assert_eq!(
        lowered.card.layout,
        mtgish_ast::ir::Layout::Extension {
            namespace: "org.mtgish.source".into(),
            name: "Avenger".into(),
        },
    );
    let [hela, tutor] = lowered.card.faces.as_slice() else {
        panic!("expected both faces");
    };
    assert_eq!(hela.name, "Hela, Mistress of Darkness");
    assert_eq!(tutor.name, "Dark Tutor");
    assert_eq!(
        serde_json::to_value(&tutor.characteristics.subtypes).unwrap(),
        json!(["Vengeance"]),
    );
    let abilities = serde_json::to_value(&hela.abilities).unwrap();
    let offered = args_of(&abilities, "PlayersDo").unwrap();
    assert_eq!(offered["once_each_turn"], true);
    assert!(args_of(&offered["body"], "PlayersDo").is_none());

    let spells = serde_json::to_value(&tutor.abilities).unwrap();
    let choice = args_of(&spells, "ChooseAction").unwrap();
    let options = choice["options"].as_array().unwrap();
    assert_eq!(options.len(), 2);
    for (option, destination) in options.iter().zip(["OwnersHand", "OwnersGraveyard"]) {
        let movement = args_of(option, "Move").unwrap();
        assert_eq!(args_of(movement, "Selected").unwrap(), 0);
        assert!(movement["destination"].get(destination).is_some());
    }
}

#[test]
fn payments_and_discards_use_their_resolution_receipts() {
    let mut checked = 0;
    for row in include_str!("fixtures/resolution_receipts.ronl").lines() {
        let source: OracleCard = ron::from_str(row).unwrap();
        let card = pipeline::finalize(&source)
            .unwrap_or_else(|diagnostics| panic!("{row}\n{diagnostics:?}"));
        validate::card(&card).unwrap();
        let abilities = serde_json::to_value(&card.abilities).unwrap();
        let body = &abilities.as_array().unwrap().last().unwrap()["args"]["body"]["instructions"];
        let body = match body.as_array().unwrap().as_slice() {
            [group] if group["kind"] == "Group" => &group["args"]["instructions"],
            _ => body,
        };
        match card.name.as_str() {
            "Casting of Bones" => {
                let choice = args_of(&body[1], "ChooseObjects").unwrap();
                let candidates = args_of(&choice["objects"], "InZone").unwrap();
                assert_eq!(candidates["zone"], "Hand");
                assert_eq!(
                    args_of(candidates, "Transition").unwrap()["result"],
                    body[0]["args"]["result"],
                );
                let discard = args_of(&body[2], "DiscardObjects").unwrap();
                assert_eq!(
                    args_of(discard, "Selected").unwrap(),
                    &body[1]["args"]["result"],
                );
            }
            "Cleansing" => {
                assert!(args_of(&body[0], "AllocateObjectPayments").is_some());
                assert_eq!(
                    args_of(&body[1], "Unpaid").unwrap(),
                    &body[0]["args"]["result"],
                );
            }
            "Strongarm Tactics" => {
                let discard = args_of(&body[0], "Discard").unwrap();
                assert_eq!(discard["players"]["kind"], "All");
                let losers = args_of(&body[1], "LoseLife").unwrap();
                let records = args_of(losers, "MovedBy").unwrap();
                assert_eq!(records["result"], body[0]["args"]["result"]);
                assert_eq!(records["phase"], "After");
                let cards = args_of(losers, "Matching").unwrap();
                assert!(cards.to_string().contains("HasDefinedCharacteristics"));
            }
            "Tidal Flats" => {
                let payments = args_of(&body[0], "ForEachObject").unwrap();
                assert!(args_of(payments, "PayCost").is_some());
                let effect = args_of(&body[1], "CreateContinuousEffect").unwrap();
                assert_eq!(
                    args_of(effect, "Unpaid").unwrap(),
                    &payments["body"]["instructions"][0]["args"]["result"],
                );
                assert_eq!(effect["evaluation"], "Snapshot");
            }
            name => panic!("unexpected Source fixture {name}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn published_dimension_land_type_lowers_as_a_subtype() {
    let source: OracleCard =
        ron::from_str(include_str!("fixtures/temple_of_khonshu.ronl").trim()).unwrap();
    let card = pipeline::finalize(&source).unwrap();
    validate::card(&card).unwrap();
    let abilities = serde_json::to_value(&card.abilities).unwrap();
    assert_eq!(args_of(&abilities, "Subtype").unwrap(), "Dimension");
}

#[test]
fn filtered_linked_exile_and_selective_mana_replacement_lower() {
    let mut checked = 0;
    for row in include_str!("fixtures/linked_exile_and_mana.ronl").lines() {
        let source: OracleCard = ron::from_str(row).unwrap();
        let card = pipeline::finalize(&source).unwrap();
        validate::card(&card).unwrap();
        let abilities = serde_json::to_value(&card.abilities).unwrap();
        match card.name.as_str() {
            "Duplicant" => {
                let last = args_of(&abilities, "LastLinkedExile").unwrap();
                assert_eq!(last["source"]["kind"], "Source");
                assert_eq!(args_of(&last["filter"], "CardType").unwrap(), "Creature");
            }
            "Quarum Trench Gnomes" => {
                let replacement = args_of(&abilities, "CreateReplacement").unwrap();
                let changes = args_of(&replacement["body"], "ModifyEvent").unwrap();
                assert_eq!(
                    changes["change"]["ReplaceMana"],
                    json!({"units":{"Color":"White"},"replacement":{"Color":"Colorless"}}),
                );
            }
            name => panic!("unexpected Source fixture {name}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 2);
}
