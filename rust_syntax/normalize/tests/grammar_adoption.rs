//! Complete amended faces, not name-specific substitutions in production.
use mtgish_ast::{
    canonical, corpus,
    ir::{Card, UnifiedCard},
    read_ir, mtg_types::OracleCard,
    unified, validate,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "support/fresh_producer.rs"]
mod fresh_producer;

fn read_reference_face(face: Value) -> Card {
    let record = json!({
        "schema_version": face["schema_version"],
        "layout": "Card",
        "faces": [face],
        "data": [],
    });
    read_ir(&record.to_string())
        .unwrap()
        .faces
        .remove(0)
}

fn key(card: &UnifiedCard) -> Vec<String> {
    let mut names = card
        .faces
        .iter()
        .map(|f| f.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names
}
fn meaning(card: &UnifiedCard) -> serde_json::Value {
    // Face arrays are not a primary-face ordering contract. Compare each
    // complete ability list under its immutable face name.
    let mut faces = card.faces.iter().collect::<Vec<_>>();
    faces.sort_by(|a, b| a.name.cmp(&b.name));
    let mut abilities =
        serde_json::to_value(faces.iter().map(|f| canonical::semantic_card(f).unwrap().abilities).collect::<Vec<_>>()).unwrap();
    for face in abilities.as_array_mut().unwrap() {
        canonical::semantic_abilities(face).unwrap();
    }
    abilities
}

#[test]
fn grammar_050_adapter_amendments_agree_with_the_reference() {
    use mtgish_ast::oracle_export::{self, Request};

    corpus::on_large_stack(|| {
        let sources = include_str!("fixtures/grammar_050_lowering.ronl")
            .lines()
            .map(|line| ron::from_str(line).unwrap())
            .collect::<Vec<OracleCard>>();
        let mut requests = include_str!("fixtures/grammar_050_lowering_reference.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect::<Vec<Request>>();
        let expectations = requests
            .iter_mut()
            .find(|request| request.name == "Break Expectations")
            .unwrap()
            .expected
            .as_mut()
            .unwrap();
        // U0125 amended the draft receipt. Its older guard also needs
        // the exile-zone check introduced by U0087 for Corpse Appraiser.
        let exile_guard = expectations
            .pointer_mut("/abilities/0/args/body/instructions/1/args/condition/args/filter")
            .unwrap();
        assert_eq!(*exile_guard, json!({"kind":"Any"}));
        *exile_guard = json!({"kind":"InZone","args":{"Shared":"Exile"}});
        for request in &mut requests {
            let expected = request.expected.take().unwrap();
            let expected = serde_json::to_value(read_reference_face(expected)).unwrap();
            let expected = fresh_producer::reviewed(
                "grammar_050_lowering_reference.jsonl",
                &request.name,
                &expected,
            );
            request.expected = Some(expected);
        }

        let report = oracle_export::compare(&sources, &requests).unwrap();
        assert_eq!(report.input_faces, 41);
        let differences = report.findings.iter().filter(|row| {
            !matches!(row["status"].as_str(), Some("equal" | "canonical_only" | "presentation_only"))
        }).map(|row| (&row["name"], &row["status"], &row["difference"])).collect::<Vec<_>>();
        assert!(differences.is_empty(), "{differences:#?}");
    });
}

#[test]
fn amendments_align_with_only_explicitly_reported_remaining_differences() {
    corpus::on_large_stack(|| {
        let expected = include_str!("fixtures/grammar_adoption_expected.jsonl")
            .lines()
            .map(|l| {
                let c = read_ir(l).unwrap();
                (key(&c), c)
            })
            .collect::<BTreeMap<_, _>>();
        let remaining: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/grammar_adoption_remaining.json")).unwrap();
        let mut errors = vec![];
        let mut checked = 0;
        for line in include_str!("fixtures/grammar_adoption.ronl").lines() {
            let source: OracleCard = ron::from_str(line).unwrap();
            let actual = unified::lower(&source);
            assert!(
                actual.diagnostics.is_empty(),
                "{:?}: {:?}",
                key(&actual.card),
                actual.diagnostics
            );
            validate::unified(&actual.card).unwrap();
            unified::round_trip(&actual.card).unwrap();
            let names = key(&actual.card);
            let Some(gold) = expected.get(&names) else {
                errors.push(format!("Missing reference for {names:?}"));
                continue;
            };
            let (got, mut want) = (meaning(&actual.card), meaning(gold));
            want = fresh_producer::reviewed(
                "grammar_adoption_expected.jsonl",
                &names.join(" // "),
                &want,
            );
            checked += 1;
            if names == ["Currency Converter"] {
                // Schema 229 can name the actual destination of one discarded card.
                let reference = want.pointer_mut(concat!(
                    "/0/0/args/body/instructions/0/args/body/instructions/0",
                    "/args/operation/args/objects/args/args/objects/args/objects/args/kind",
                )).unwrap();
                assert_eq!(*reference, json!("Discarded"));
                *reference = json!("EventDestination");
            }
            if got == want {
                continue;
            }
            // Keep unresolved reference/normalization differences explicit and
            // input checked. Neither production comparison nor gold is repaired.
            for entry in remaining.as_array().unwrap() {
                if entry["names"] != serde_json::to_value(&names).unwrap() {
                    continue;
                }
                for change in entry["changes"].as_array().unwrap() {
                    let path = change["path"].as_str().unwrap();
                    assert_eq!(
                        want.pointer(path),
                        Some(&change["reference"]),
                        "{names:?}: original reference at {path}"
                    );
                    assert_eq!(
                        got.pointer(path),
                        Some(&change["source"]),
                        "{names:?}: reviewed Source at {path}"
                    );
                    *want.pointer_mut(path).unwrap() = change["source"].clone();
                }
            }
            if got != want {
                errors.push(names.join(" // "));
                if let Ok(root) = std::env::var("GRAMMAR_ADOPTION_EVIDENCE") {
                    std::fs::create_dir_all(&root).unwrap();
                    std::fs::write(
                        format!("{root}/{checked}.json"),
                        serde_json::to_vec_pretty(
                            &serde_json::json!({"names":names,"actual":got,"expected":want}),
                        )
                        .unwrap(),
                    )
                    .unwrap();
                }
            }
        }
        assert_eq!(checked, expected.len());
        assert!(
            errors.is_empty(),
            "{} disagreeing records: {}",
            errors.len(),
            errors.join(", ")
        );
    });
}

#[test]
fn overabundance_gives_the_tapper_mana_and_keeps_the_enchantment_damage_source() {
    corpus::on_large_stack(|| {
        let source: OracleCard =
            ron::from_str(include_str!("fixtures/overabundance_023.ronl").trim()).unwrap();
        let lowered = unified::lower(&source);
        assert!(lowered.diagnostics.is_empty());
        validate::unified(&lowered.card).unwrap();
        let body = serde_json::to_value(&lowered.card.faces[0].abilities[0]).unwrap();
        let body = &body["args"]["body"]["instructions"];
        assert_eq!(body[0]["args"]["operation"]["kind"], "AddMana");
        assert_eq!(
            body[0]["args"]["operation"]["args"]["players"],
            serde_json::json!({"kind":"One","args":{"kind":"EventSubject"}})
        );
        assert_eq!(body[1]["args"]["operation"]["kind"], "DealDamage");
        assert_eq!(
            body[1]["args"]["operation"]["args"]["source"],
            serde_json::json!({"kind":"Source"})
        );
    });
}

#[test]
fn player_iteration_keeps_your_library_and_linked_card_power_keeps_vehicles() {
    corpus::on_large_stack(|| {
        for line in include_str!("fixtures/grammar_023_controls.ronl").lines() {
            let source: OracleCard = ron::from_str(line).unwrap();
            let lowered = unified::lower(&source);
            assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
            validate::unified(&lowered.card).unwrap();
            let face = &lowered.card.faces[0];
            let abilities = serde_json::to_value(&face.abilities).unwrap();
            match face.name.as_str() {
                "Protection Racket" => {
                    let policy = &abilities[0]["args"]["body"]["instructions"][0]["args"]
                        ["operation"]["args"];
                    let body = &policy["body"][0]["args"]["instructions"];
                    assert_eq!(body[0]["args"]["operation"]["kind"], "Reveal");
                    assert_eq!(
                        body[0]["args"]["operation"]["args"]["objects"]["args"]["objects"]["args"]
                            ["scope"]["Players"]["players"],
                        serde_json::json!({"kind":"One","args":{"kind":"AbilityController"}})
                    );
                    assert_eq!(
                        body[1]["args"]["operation"]["args"]["player"],
                        serde_json::json!({"kind":"Acting"})
                    );
                }
                "Drach'Nyen" => {
                    let power = &abilities[1]["args"]["changes"][1]["args"]["power"];
                    assert_eq!(power["kind"], "Aggregate");
                    assert_eq!(power["args"]["aggregation"], "Sum");
                    assert_eq!(
                        power["args"]["objects"]["args"]["filter"],
                        serde_json::json!({"kind":"ExiledWith","args":{"kind":"Source"}})
                    );
                }
                "Ensnared by the Mara" => {
                    // The opponent makes the villainous choice; YOU may cast.
                    // A player loop must not rebind every implicit action.
                    let optional = abilities.pointer("/0/args/body/instructions/0/args/body/instructions/0/args/operation/args/options/0/args/instructions/1").unwrap();
                    assert_eq!(optional["kind"], "Optional");
                    assert_eq!(
                        optional["args"]["decider"],
                        serde_json::json!({"kind":"AbilityController"})
                    );
                    assert_eq!(
                        optional
                            .pointer("/args/body/instructions/0/args/operation/args/actor")
                            .unwrap(),
                        &serde_json::json!({"kind":"One","args":{"kind":"AbilityController"}})
                    );
                }
                other => panic!("unexpected control {other}"),
            }
        }
    });
}

#[test]
fn schema_193_corrections_agree_with_prepared_reference() {
    corpus::on_large_stack(|| {
        let mut gold = include_str!("fixtures/grammar_050_expected.jsonl")
            .lines()
            .map(|line| {
                let card = read_reference_face(serde_json::from_str(line).unwrap());
                (card.name.clone(), card)
            })
            .collect::<BTreeMap<_, _>>();
        for line in include_str!("fixtures/grammar_050.ronl").lines() {
            let source: OracleCard = ron::from_str(line).unwrap();
            let lowered = unified::lower(&source);
            assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
            for face in lowered.card.faces {
                if let Some(expected) = gold.remove(&face.name) {
                    let semantic = |card: &mtgish_ast::ir::Card| {
                        serde_json::to_value(canonical::semantic_card(card).unwrap()).unwrap()
                    };
                    assert_eq!(semantic(&face), semantic(&expected), "{}", face.name);
                }
            }
        }
        assert!(gold.is_empty(), "Missing faces: {:?}", gold.keys());
    });
}

#[test]
fn schema_240_lowers_payment_category_and_turn_part_reads() {
    corpus::on_large_stack(|| {
        let samples: &[(&str, &[&str])] = &[
            ("Ancient Imperiosaur", &["ConvokeCount"]),
            ("Full Throttle", &["AfterCurrentMainPhase", "\"kind\":\"Active\""]),
            ("Rest in Peace", &["IsCard", "Token"]),
            ("Squandered Resources", &["CostObjects", "\"view\":\"Inputs\"", "\"phase\":\"Before\""]),
            ("Perilous Forays", &["HasBasicLandType"]),
            ("Pinnacle Starcage", &["TransitionWhere", "\"from\":\"Exile\"", "\"to\":\"Graveyard\""]),
            ("The Tenth Doctor", &[r#""filter":{"kind":"Not","args":{"kind":"HasKeywordFamily","args":"Suspend"}}"#]),
            ("Delay", &[r#""kind":"Counter""#, "GrantAbilityIfAbsent", "TimeCounter"]),
        ];
        for (name, shapes) in samples {
            let prefix = format!("Card(Name: {name:?},");
            let entry = include_str!("fixtures/grammar_019_lowering.ronl")
                .lines()
                .find(|line| line.starts_with(&prefix))
                .unwrap_or_else(|| panic!("missing Source fixture for {name}"));
            let source: OracleCard = ron::from_str(entry).unwrap();
            let lowered = unified::lower(&source);
            assert!(lowered.diagnostics.is_empty(), "{name}: {:?}", lowered.diagnostics);
            validate::unified(&lowered.card).unwrap();
            let encoded = serde_json::to_string(&lowered.card).unwrap();
            for shape in *shapes {
                assert!(encoded.contains(shape), "{name}: missing {shape} in {encoded}");
            }
        }
    });
}

#[test]
fn schema_240_sequential_exile_retains_the_stopping_cards() {
    corpus::on_large_stack(|| {
        for (name, stop) in [
            ("Auspicious Starrix", "Matching"),
            ("Tasha's Hideous Laughter", "CumulativeAtLeast"),
            ("Guff Rewrites History", "Matching"),
        ] {
            let prefix = format!("Card(Name: {name:?},");
            let entry = include_str!("fixtures/grammar_019_lowering.ronl")
                .lines()
                .find(|line| line.starts_with(&prefix))
                .unwrap_or_else(|| panic!("missing Source fixture for {name}"));
            let source: OracleCard = ron::from_str(entry).unwrap();
            let lowered = unified::lower(&source);
            assert!(lowered.diagnostics.is_empty(), "{name}: {:?}", lowered.diagnostics);
            validate::unified(&lowered.card).unwrap();
            let encoded = serde_json::to_string(&lowered.card).unwrap();
            assert!(encoded.contains("ExileLibraryUntil") && encoded.contains(stop), "{encoded}");
            assert!(!encoded.contains("RevealUntil"), "{encoded}");
            if stop == "Matching" {
                assert!(encoded.contains("ExileUntilMatches"), "{encoded}");
            }
            if name == "Guff Rewrites History" {
                let card = serde_json::to_value(&lowered.card).unwrap();
                let instructions = &card["faces"][0]["abilities"][0]["args"]["body"]["instructions"];
                let body = |index: usize| &instructions[index]["args"]["body"]["instructions"][0];
                let cleanup = &body(2)["args"]["operation"]["args"]["objects"]["args"]["objects"];
                let cast = &body(3)["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["cards"];
                assert_eq!(cleanup["args"]["filter"]["kind"], "OwnedBy");
                assert_eq!(cast["args"]["args"]["objects"]["args"]["filter"]["kind"], "OwnedBy");
            }
        }
    });
}

#[test]
fn schema_240_counts_only_card_arrivals_in_the_graveyard() {
    use mtgish_ast::oracle_export::{self, Request};

    corpus::on_large_stack(|| {
        let sources: Vec<OracleCard> = include_str!("fixtures/grammar_020_lowering.ronl")
            .lines()
            .map(|line| ron::from_str(line).unwrap())
            .collect();
        let requests: Vec<Request> = include_str!("fixtures/grammar_020_lowering_reference.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let report = oracle_export::compare(&sources, &requests).unwrap();
        assert_eq!(report.input_faces, 2);
        for row in report.findings {
            assert!(
                row["semantic_equal"] == true,
                "{}: {} {}",
                row["name"],
                row["status"],
                row.get("semantic_difference").or_else(|| row.get("message")).unwrap_or(&Value::Null),
            );
        }
    });
}
