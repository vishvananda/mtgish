#[path = "support/fresh_producer.rs"]
mod fresh_producer;
use mtgish_ast::{canonical, human, read_ir, mtg_types, unified, validate};
use serde_json::{json, Value};

fn card(operation: &str) -> String {
    format!("Card{{name:\"Entry values\",properties:{{card_types:[Instant]}},abilities:[Spell{{do:[{operation}]}}]}}")
}
#[test]
fn entry_values_use_typed_expressions_abilities_and_programs() {
    let text=card("size=BindValue{value:5},TurnFaceDownAs{objects:One(This),as_creature:{power:BoundValue(size),toughness:3,creature_type:Some(Zombie),artifact:true}}");
    let doc = human::document::read(&text).unwrap();
    assert!(doc.write().unwrap().contains("BoundValue(size)"));
    for wrong in [
        "TurnFaceDownAs{objects:One(This),as_creature:{power_toughness:Integer(42),creature_type:None,artifact:false}}",
        "MoveObjects{objects:One(This),destination:OwnersBattlefield,entry:{states:[FaceDownLand(Objects(Targets(t99)))]}}",
        "MoveObjects{objects:One(This),destination:OwnersBattlefield,entry:{states:[Optional([Integer(42)])]}}",
        "MoveObjects{objects:One(This),destination:Exile,entry:{states:[ExiledForWith{until:EndOfTurn,objects:One(This),do:Integer(42)}]}}",
        "MoveObjects{objects:One(This),destination:OwnersBattlefield,entry:{states:[Draft{name:\"EnterFlag::EntersFaceDown\",operands:[]}]}}",
    ] { assert!(human::read(&card(wrong)).is_err(),"{wrong}"); }
    let quoted=card("size=BindValue{value:4},MoveObjects{objects:One(This),destination:OwnersBattlefield,entry:{states:[FaceDownWith{face_down:{power:3,toughness:3,artifact:false},abilities:[Spell{do:[DrawCards{players:You,amount:BoundValue(size)}]}],noted:None}]}}");
    assert!(human::read(&quoted).is_err());
    human::read(&quoted.replace("BoundValue(size)", "2")).unwrap();
}

#[test]
fn source_entry_payloads_match_captured_expectations() {
    mtgish_ast::corpus::on_large_stack(|| {
        let mut count = 0;
        for old in include_str!("fixtures/entry_internals_expected.jsonl").lines() {
            // Source capture order is not a semantic key; use its recorded name.
            let before: Value = serde_json::from_str(old).unwrap();
            let name = before["faces"][0]["name"].as_str().unwrap();
            let source = include_str!("fixtures/entry_internals.ronl")
                .lines()
                .find(|line| line.contains(&format!("Name: {}", json!(name))))
                .unwrap();
            let source: mtg_types::OracleCard = ron::from_str(source).unwrap();
            let expected = unified::lower(&source).card;
            let saved = read_ir(old).unwrap_or_else(|e| panic!("{name}: {e}"));
            let after = serde_json::to_value(&saved).unwrap();
            fresh_producer::assert_matches(
                "entry_internals_expected.jsonl",
                &after,
                &serde_json::to_value(&expected).unwrap(),
            );
            validate::unified(&saved).unwrap();
            let code = human::write(&saved).unwrap();
            let read = human::read(&code).unwrap();
            assert_eq!(
                serde_json::to_value(canonical::mapped_unified(&read).unwrap().card).unwrap(),
                serde_json::to_value(canonical::mapped_unified(&saved).unwrap().card)
                    .unwrap(),
                "{name}"
            );
            count += 1;
        }
        assert_eq!(count, 16);
    });
}

#[test]
fn every_captured_named_document_retains_its_identities_and_scope_names() {
    mtgish_ast::corpus::on_large_stack(|| {
        for old in include_str!("fixtures/entry_documents_expected.jsonl").lines() {
            let value: Value = serde_json::from_str(old).unwrap();
            let name = &value["card"]["faces"][0]["name"];
            let doc =
                human::document::Document::from_json(old).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                serde_json::to_value(doc.bindings()).unwrap(),
                value["bindings"],
                "{name}"
            );
            let text = doc.write().unwrap();
            let back = human::document::read(&text).unwrap();
            assert_eq!(
                serde_json::to_value(canonical::mapped_unified(doc.card()).unwrap().card).unwrap(),
                serde_json::to_value(canonical::mapped_unified(back.card()).unwrap().card).unwrap()
            );
            let saved = serde_json::to_string(&doc).unwrap();
            assert_eq!(
                human::document::Document::from_json(&saved)
                    .unwrap()
                    .write()
                    .unwrap(),
                text
            );
        }
    });
}
