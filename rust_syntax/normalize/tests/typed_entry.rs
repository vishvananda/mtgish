use mtgish_ast::{human, ir::*, read_ir, validate};
use serde_json::{json, Value};

#[test]
fn captured_typed_entries_roundtrip() {
    for line in include_str!("fixtures/entry_payloads_expected.jsonl").lines() {
        let old: Value = serde_json::from_str(line).unwrap();
        let card =
            read_ir(line).unwrap_or_else(|e| panic!("{}: {e}", old["faces"][0]["name"]));
        assert_eq!(card.schema_version, SCHEMA_VERSION);
        for face in &card.faces {
            assert_eq!(face.schema_version, SCHEMA_VERSION);
            validate::card(face).unwrap();
        }
        let code = human::write(&card).unwrap();
        assert!(!code.contains("EntersNormally"));
        assert!(!code.contains("EntersTapped"));
        // Other independent permission/effect payloads may still use this
        // vocabulary; this cohort removes grammar entry flags specifically.

        let again = human::read(&code).unwrap();
        for (a, b) in card.faces.iter().zip(&again.faces) {
            assert_eq!(
                serde_json::to_value(mtgish_ast::canonical::card(a).unwrap()).unwrap(),
                serde_json::to_value(mtgish_ast::canonical::card(b).unwrap()).unwrap()
            );
        }
    }
}

#[test]
fn delay_retains_time_counters_and_granted_suspend() {
    let line = include_str!("fixtures/entry_payloads_expected.jsonl")
        .lines()
        .find(|line| line.contains("\"name\":\"Delay\"") || line.contains("\"name\": \"Delay\""))
        .unwrap();
    let card = read_ir(line).unwrap();
    struct Find(bool);
    impl mtgish_ast::visit::Visitor for Find {
        fn operation(&mut self, operation: &Operation) -> bool {
            if let Operation::Counter { destination: MovementDestination::Exile { arrival: entry, .. }, .. } = operation
            {
                assert_eq!(entry.counters.len(), 1);
                assert!(matches!(entry.counters[0].1, Expr::Constant(3)));
                assert!(
                    matches!(entry.states.as_slice(), [ExileState::Changes(changes)]
                    if matches!(changes.as_slice(), [Change::GrantAbility(ability)]
                        if matches!(&**ability, Ability::Mechanic {mechanic: Mechanic::BasicSuspend, ..})))
                );
                self.0 = true;
            }
            true
        }
    }
    use mtgish_ast::visit::Walk;
    let mut find = Find(false);
    card.walk(&mut find);
    assert!(find.0);
}

#[test]
fn current_entry_language_rejects_operand_bags() {
    for operation in [
        "MoveTopCard{actor:You,cards:Any,reveal:false,destination:OwnersHand,entry:[Integer(42)]}",
        "Populate{actor:You,entry:[Integer(42)]}",
        "CounterWith{object:This,destination:Exile,entry:[Integer(42)]}",
    ] {
        let text=format!("Card{{name:\"Invalid entry\",properties:{{card_types:[Instant]}},abilities:[Spell{{do:[{operation}]}}]}}");
        assert!(human::read(&text).is_err());
    }
    human::read("Card{name:\"Typed entry\",properties:{card_types:[Instant]},abilities:[Spell{do:[MoveTopCard{actor:You,cards:Any,reveal:false,destination:OwnersBattlefield,entry:{tapped:true}}]}]}").unwrap();
}

#[test]
fn typed_controller_overrides_have_the_correct_reference_scope() {
    let text = "Card{name:\"Controller\",properties:{card_types:[Instant]},abilities:[Spell{do:[Populate{actor:You,entry:{controller:Player(Target{slot:t99,index:0})}}]}]}";
    assert!(human::read(text)
        .unwrap_err()
        .contains("unbound target slot 99"));
    human::read(&text.replace("Target{slot:t99,index:0}", "You")).unwrap();
}

#[test]
fn top_card_destinations_are_checked_in_the_current_scope() {
    let code = "Card{name:\"Destination\",properties:{card_types:[Instant]},abilities:[Spell{do:[MoveTopCard{actor:You,cards:Any,reveal:false,destination:Battlefield(Target{slot:t99,index:0}),entry:{}}]}]}";
    assert!(human::read(code)
        .unwrap_err()
        .contains("unbound target slot 99"));
    human::read(&code.replace("Target{slot:t99,index:0}", "You")).unwrap();
}

#[test]
fn current_ir_reader_requires_current_record_and_face_stamps() {
    let current = human::read("Card{name:\"Versioned input\",properties:{card_types:[Instant]},abilities:[]}").unwrap();
    let current = serde_json::to_value(&current).unwrap();
    read_ir(&current.to_string()).unwrap();
    for field in ["/schema_version", "/faces/0/schema_version"] {
        for version in [SCHEMA_VERSION - 1, SCHEMA_VERSION + 1] {
            let mut wrong = current.clone();
            *wrong.pointer_mut(field).unwrap() = json!(version);
            assert!(read_ir(&wrong.to_string()).unwrap_err().contains("schema"));
        }
    }
    let mut extra = current;
    extra["unexpected"] = json!(true);
    assert!(read_ir(&extra.to_string()).is_err());
}

#[test]
fn current_ir_reader_accepts_browser_depth_and_rejects_excess_nesting() {
    let mut card = human::read("Card{name:\"Deep value\",properties:{card_types:[Instant]},abilities:[Spell{do:[DrawCards{players:You,amount:1}]}]}").unwrap();
    let Ability::Spell { body, .. } = &mut card.faces[0].abilities[0] else {
        panic!()
    };
    let Instruction::Effect {
        operation: Operation::Draw { amount, .. },
        ..
    } = &mut body.instructions[0]
    else {
        panic!()
    };
    for _ in 0..65 {
        *amount = Expr::Add(Box::new(amount.clone()), Box::new(Expr::Constant(0)));
    }
    let text = serde_json::to_string(&card).unwrap();
    // The default JSON recursion limit is below the supported browser depth.
    assert!(serde_json::from_str::<Value>(&text).is_err());
    read_ir(&text).unwrap();
    let excessive = "[".repeat(256) + &"]".repeat(256);
    assert!(read_ir(&excessive)
        .unwrap_err()
        .contains("255 levels"));
}
