#[path = "support/fresh_producer.rs"]
mod fresh_producer;
use mtgish_ast::{canonical, corpus, ir::*, lower, read_ir, mtg_types as source, validate};
use serde_json::{json, Value};

fn fixtures() -> impl Iterator<Item = &'static str> {
    include_str!("fixtures/reference_shared_x_20261110.ronl").lines()
        .chain(include_str!("fixtures/reference_target_actor_20261110.ronl").lines())
        .chain(include_str!("fixtures/reference_scope_20261110.ronl").lines())
        .chain(include_str!("fixtures/reference_history_20261110.ronl").lines())
        .chain(include_str!("fixtures/reference_crew_history_20261110.ronl").lines())
}
fn canonical_abilities(mut value: Value) -> Value {
    let abilities: Vec<Ability> = serde_json::from_value(value.clone()).unwrap();
    validate::abilities(&abilities).unwrap();
    canonical::abilities(&mut value).unwrap();
    let abilities: Vec<Ability> = serde_json::from_value(value.clone()).unwrap();
    validate::abilities(&abilities).unwrap();
    value
}
#[test]
fn complete_reviewed_cards_match_explicit_semantic_repairs() {
    corpus::on_large_stack(|| {
        let expected: Value = serde_json::from_str(include_str!("fixtures/reference32_expected_20261110.json")).unwrap();
        let nyla = read_ir(include_str!("fixtures/nyla_reviewed_proposal_expected.json")).unwrap();
        let mjolnir = read_ir(include_str!("fixtures/mjolnir_reviewed_proposal_expected.json")).unwrap();
        let mut names = std::collections::BTreeSet::new();
        for line in fixtures() {
            let input: source::OracleCard = ron::from_str(line).unwrap();
            let card = lower::card(&input).unwrap();
            names.insert(card.name.clone());
            validate::card(&card).unwrap_or_else(|error| panic!("{}: {error}",card.name));
            let actual = canonical_abilities(serde_json::to_value(&card.abilities).unwrap());
            let want = if card.name == "Nyla, Shirshu Sleuth" {
                serde_json::to_value(&nyla.faces[0].abilities).unwrap()
            } else if card.name == "Mjölnir, Storm Hammer" {
                serde_json::to_value(&mjolnir.faces[0].abilities).unwrap()
            } else { expected[&card.name].clone() };
            let mut want = canonical_abilities(want);
            if card.name == "Nyla, Shirshu Sleuth" {
                // The historical reviewed proposal is not rewritten by migration.
                // Fresh Source checks the exiled card's After characteristics.
                let phase = &mut want[0]["args"]["body"]["instructions"][1]["args"]["condition"]["args"]["left"]["args"]["args"]["objects"]["args"]["phase"];
                assert_eq!(*phase, json!("Before"));
                *phase = json!("After");
            }
            if let Ok(dir) = std::env::var("REFERENCE_FIX_EVIDENCE") {
                std::fs::write(format!("{dir}/{}.actual.json",card.name),serde_json::to_vec_pretty(&actual).unwrap()).unwrap();
                std::fs::write(format!("{dir}/{}.expected.json",card.name),serde_json::to_vec_pretty(&want).unwrap()).unwrap();
            }
            let baseline=if card.name=="Nyla, Shirshu Sleuth" {"nyla_reviewed_proposal_expected.json"} else {"reference32_expected_20261110.json"};
            fresh_producer::assert_named(baseline,&card.name,&want,&actual);
        }
        assert_eq!(names.len(),32);
    });
}
fn source_card(name: &str) -> Card {
    let line = fixtures().find(|line| line.contains(&format!("Name: {name:?}"))).unwrap();
    lower::card(&ron::from_str::<source::OracleCard>(line).unwrap()).unwrap()
}
fn reject_edit(name: &str, edit: impl FnOnce(&mut Value), message: &str) {
    let card = source_card(name);
    let mut value = serde_json::to_value(card).unwrap();
    edit(&mut value);
    let card: Card = serde_json::from_value(value).unwrap();
    let error = validate::card(&card).unwrap_err();
    assert!(error.contains(message),"{name}: {error}");
}
#[test]
fn recorded_facts_require_their_exact_event_or_producer_family() {
    corpus::on_large_stack(|| {
        reject_edit("Aragorn, Company Leader", |v| {
            v["abilities"][0]["args"]["event"]["Player"]["event"] = json!("Draws");
        }, "Ring temptation");
        reject_edit("Horrid Shadowspinner", |v| {
            let count = v["abilities"][1]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["cost"]["parts"][0]["Draw"]["count"].clone();
            v["abilities"][1]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["cost"]["parts"][0] = json!({"Mill":{"count":count}});
        }, "draw cost component");
        reject_edit("Horrid Shadowspinner", |v| {
            v["abilities"][1]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"][0]["args"]["operation"]["args"]["amount"]["args"]["component"] = json!([9]);
        }, "invalid component path");
        reject_edit("Starving Revenant", |v| {
            v["abilities"][0]["args"]["body"]["instructions"][1]["args"]["operation"]["args"]["amount"] = json!({"kind":"SurveilKeptOnTop","args":1});
        }, "did not surveil");
        reject_edit("Hofri Ghostforge", |v| {
            v["abilities"][1]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"][0]["args"]["operation"]["args"]["entry"]["states"][0] = json!({"LinkExiledCards":{"kind":"Selected","args":999}});
        }, "999");
        // The creation link belongs to arrival history, not the token's copy
        // recipe. Its quoted return ability contains only its own Source.
        let hofri=serde_json::to_value(source_card("Hofri Ghostforge")).unwrap();
        let create=&hofri["abilities"][1]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"][0]["args"]["operation"]["args"];
        assert!(create["entry"]["states"][0].get("LinkExiledCards").is_some());
        let recipe=serde_json::to_string(&create["tokens"][0]["recipe"]).unwrap();
        assert!(recipe.contains("CreationLinkedCards"));
        assert!(!recipe.contains("CostObjects"));
        assert!(!recipe.contains("LinkExiledCards"));
        let ghoulcaller=serde_json::to_value(source_card("Veteran Ghoulcaller")).unwrap();
        assert_eq!(ghoulcaller["abilities"][1]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["card"],json!({"DuplicateLastKnown":{"kind":"EventSubject"}}));
    });
}

#[test]
fn adjacent_cards_using_the_same_templates_preserve_all_other_operands() {
    corpus::on_large_stack(|| {
        let expected: Value = serde_json::from_str(include_str!("fixtures/reference_adjacent_expected_20261110.json")).unwrap();
        let mut count=0;
        for line in include_str!("fixtures/reference_adjacent_20261110.ronl").lines() {
            let card=lower::card(&ron::from_str::<source::OracleCard>(line).unwrap()).unwrap();
            validate::card(&card).unwrap();
            assert_eq!(canonical_abilities(serde_json::to_value(&card.abilities).unwrap()),canonical_abilities(expected[&card.name].clone()),"{}",card.name);
            count+=1;
        }
        assert_eq!(count,7);
    });
}

#[test]
fn a_private_look_also_supplies_the_observed_subset_to_a_later_optional_choice() {
    corpus::on_large_stack(|| {
        let source:source::OracleCard=ron::from_str(include_str!("fixtures/reference_look_choice_20261110.ronl").trim()).unwrap();
        let card=lower::card(&source).unwrap();
        validate::card(&card).unwrap();
        let expected:Value=serde_json::from_str(include_str!("fixtures/reference_look_choice_expected_20261110.json")).unwrap();
        assert_eq!(canonical_abilities(serde_json::to_value(&card.abilities).unwrap()),canonical_abilities(expected));

    });
}

#[test]
fn revealing_a_library_after_a_hand_does_not_replace_the_hand_receipt() {
    corpus::on_large_stack(|| {
        let input:source::OracleCard=ron::from_str(include_str!("fixtures/reference_two_observations_20261110.ronl").trim()).unwrap();
        let card=lower::card(&input).unwrap();validate::card(&card).unwrap();
        let expected:Value=serde_json::from_str(include_str!("fixtures/reference_two_observations_expected_20261110.json")).unwrap();
        assert_eq!(canonical_abilities(serde_json::to_value(&card.abilities).unwrap()),canonical_abilities(expected));

    });
}
