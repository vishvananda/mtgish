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
