#[path = "support/fresh_producer.rs"]
mod fresh_producer;
use mtgish_ast::{canonical, corpus, human, ir::*, read_ir, mtg_types, unified};
use serde_json::Value;
fn code(modes: &str) -> String {
    format!("Card{{name:\"Mode policies\",properties:{{card_types:[Instant]}},abilities:[Spell{{modes:{modes},do:[]}}]}}")
}
#[test]
fn mode_policies_are_independent_and_defaults_are_ordinary_choice() {
    let text = code("{options:[{weight:1,do:[]},{weight:2,do:[]}]}");
    let card = human::read(&text).unwrap();
    let readable = human::write(&card).unwrap();
    assert!(!readable.contains("repetition"), "{readable}");
    assert!(!readable.contains("mechanism"), "{readable}");
    let all=human::read(&code("{count:{minimum:0,maximum:3},options:[{weight:1,do:[]},{weight:2,do:[]}],rules:{repetition:MayRepeat,availability:Unchosen(ThisTurn),surcharge:Some({parts:[]}),targets:Distinct,acceptance:MayDecline},mechanism:Announced{chooser:OneOf(OpponentsOf(You)),method:Random},budget:Some(5)}")).unwrap();
    let value = serde_json::to_value(&all).unwrap();
    let selection = &value["faces"][0]["abilities"][0]["args"]["announcement"]["modes"];
    assert_eq!(selection["rules"]["repetition"], "MayRepeat");
    assert_eq!(selection["rules"]["targets"], "Distinct");
    assert_eq!(selection["mechanism"]["Announced"]["method"], "Random");
    let bytes = bincode::encode_to_vec(&all, bincode::config::standard()).unwrap();
    let (back, n): (UnifiedCard, usize) =
        bincode::decode_from_slice(&bytes, bincode::config::standard()).unwrap();
    assert_eq!(n, bytes.len());
    assert_eq!(value, serde_json::to_value(back).unwrap());
    for bad in [
        "{options:[],mechanism:Implied{chooser:Controller}}",
        "{options:[],rules:{repetition:true}}",
        "{options:[],implied:false}",
    ] {
        assert!(human::read(&code(bad)).is_err(), "{bad}");
    }
}
#[test]
fn source_mode_policies_match_captured_expectations() {
    corpus::on_large_stack(|| {
        let sources: Vec<mtg_types::OracleCard> = include_str!("fixtures/mode_policies.ronl")
            .lines()
            .map(|l| ron::from_str(l).unwrap())
            .collect();
        let mut count = 0;
        for line in include_str!("fixtures/mode_policies_expected.jsonl").lines() {
            let old: Value = serde_json::from_str(line).unwrap();
            let name = old["faces"][0]["name"].as_str().unwrap();
            let source = sources
                .iter()
                .find(|s| {
                    corpus::Identity::of(s)
                        .unwrap()
                        .names
                        .iter()
                        .any(|n| n == name)
                })
                .unwrap();
            let saved = read_ir(line).unwrap_or_else(|e| panic!("{name}: {e}"));
            let new = serde_json::to_value(&saved).unwrap();
            fresh_producer::assert_matches("mode_policies_expected.jsonl", &new, &serde_json::to_value(unified::lower(source).card).unwrap());
            let text = human::write(&saved).unwrap();
            let back = human::read(&text).unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
            assert_eq!(
                serde_json::to_value(canonical::mapped_unified(&back).unwrap().card).unwrap(),
                serde_json::to_value(canonical::mapped_unified(&saved).unwrap().card)
                    .unwrap(),
                "{name}"
            );
            count += 1;
        }
        assert_eq!(count, 178);
    });
}
#[test]
fn captured_names_and_nested_mode_scopes_roundtrip() {
    corpus::on_large_stack(|| {
        let mut count = 0;
        for old in include_str!("fixtures/mode_documents_expected.jsonl")
            .lines()
            .chain(include_str!("fixtures/mode_context_documents_expected.jsonl").lines())
        {
            let value: Value = serde_json::from_str(old).unwrap();
            let name = &value["card"]["faces"][0]["name"];
            let document = human::document::Document::from_json(old).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                serde_json::to_value(document.bindings()).unwrap(),
                value["bindings"],
                "{name}"
            );
            let text = document.write().unwrap();
            let back =
                human::document::read(&text).unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
            assert_eq!(
                serde_json::to_value(back.bindings()).unwrap(),
                value["bindings"],
                "{name}"
            );
            assert_eq!(
                serde_json::to_value(canonical::mapped_unified(back.card()).unwrap().card).unwrap(),
                serde_json::to_value(canonical::mapped_unified(document.card()).unwrap().card)
                    .unwrap(),
                "{name}"
            );
            count += 1;
        }
        assert_eq!(count, 181);
    });
}
#[test]
fn source_up_to_modes_may_repeat_without_requiring_any() {
    let source: mtg_types::OracleCard = ron::from_str(
        r#"Card(Name: "Repeated modes", Typeline: (Supertypes: [], Cardtypes: [Sorcery], Subtypes: []), Rules: [SpellActions(Modal_ChooseUptoNumberMayChooseSameModeMoreThanOnce(Integer(4), [ActionList([DrawACard]), ActionList([GainLife(Integer(1))])]))])"#,
    ).unwrap();
    let lowered = unified::lower(&source);
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    mtgish_ast::validate::unified(&lowered.card).unwrap();
    let Ability::Spell { announcement, .. } = &lowered.card.faces[0].abilities[0] else {
        panic!("expected a spell");
    };
    let modes = announcement.modes.as_ref().unwrap();
    assert!(matches!(modes.count.minimum, Expr::Constant(0)));
    assert!(matches!(modes.count.maximum, Expr::Constant(4)));
    assert_eq!(modes.rules.repetition, ModeRepetition::MayRepeat);
    assert_eq!(modes.options.len(), 2);
}
