use mtgish_ast::{canonical, human, ir::*, read_ir, mtg_types as source, unified, validate};
use serde_json::Value;

fn spell(body: &str) -> String {
    format!("Card{{name:\"Copy test\",properties:{{card_types:[Instant]}},abilities:[Spell{{do:[{body}]}}]}}")
}
fn copy(exceptions: &str) -> String {
    format!("CreateTokens{{players:You,tokens:[{{amount:1,words:CreatingEffect,recipe:Copy{{object:This,exceptions:[{exceptions}]}}}}]}}")
}

#[test]
fn copy_expressions_use_the_creator_but_granted_abilities_are_fresh() {
    let valid = spell(&format!(
        "size=BindValue{{value:4}},{}",
        copy("SetPowerToughness{power:BoundValue(size),toughness:2}")
    ));
    let doc = human::document::read(&valid).unwrap();
    assert!(doc.bindings().iter().any(|b| b.name == "size"));
    assert!(doc.write().unwrap().contains("BoundValue(size)"));
    assert!(human::read(&valid.replace("BoundValue(size)", "BoundValue(missing)")).is_err());
    let leaked=spell(&format!("size=BindValue{{value:4}},{}",copy("AddAbilities([Activated{origin:Ordinary,cost:{parts:[TapSymbol]},do:[DrawCards{players:You,amount:BoundValue(size)}]}])")));
    assert!(human::read(&leaked).is_err());
    human::read(&leaked.replace("BoundValue(size)", "2")).unwrap();
}

#[test]
fn copy_fields_refuse_operand_bags_and_incompatible_type_combinations() {
    for exception in [
        "Integer(42)",
        "Term{family:\"TokenCopyEffect\",form:\"SetPT\",operands:[]}",
        "SetTypes{card_types:[Artifact],subtypes:[Zombie]}",
        "Colors{mode:Set,colors:Listed([Chosen])}",
        "Colors{mode:Set,colors:Listed([Colorless])}",
    ] {
        assert!(
            human::read(&spell(&copy(exception))).is_err(),
            "{exception}"
        );
    }
    human::read(&spell(&copy(
        "SetTypes{card_types:[Creature],subtypes:[Zombie]},Colors{mode:Set,colors:Listed([])}",
    )))
    .unwrap();
}

#[test]
fn copy_color_result_requires_mana_provenance() {
    let effect = copy("Colors{mode:Set,colors:ManaFrom(colors)}");
    human::read(&spell(&format!(
        "colors=AddMana{{players:You,mana:Amount{{color:Blue,amount:1}}}},{effect}"
    )))
    .unwrap();
    assert!(human::read(&spell(&format!(
        "colors=DrawCards{{players:You,amount:1}},{effect}"
    )))
    .is_err());
}

#[test]
fn source_copy_payloads_match_captured_expectations() {
    mtgish_ast::corpus::on_large_stack(|| {
        for (old, source) in include_str!("fixtures/copy_payloads_expected.jsonl")
            .lines()
            .zip(include_str!("fixtures/typed_copy.ronl").lines())
        {
            let before: Value = serde_json::from_str(old).unwrap();
            let saved = read_ir(old)
                .unwrap_or_else(|e| panic!("{}: {e}", before["faces"][0]["name"]));
            let source: source::OracleCard = ron::from_str(source).unwrap();
            let fresh = unified::lower(&source).card;
            let mut expected = saved.clone();
            if expected.faces[0].name == "Donal, Herald of Wings" {
                // The stored optional trigger cap remains intact in `after`.
                // Fresh Source now uses a separate performance allowance.
                let Ability::Triggered { limits, body, .. } = &mut expected.faces[0].abilities[0] else { panic!("Donal trigger") };
                assert_eq!(limits.per_turn,Some(1)); limits.per_turn=None;
                let [Instruction::Optional { body: offered, .. }] = body.instructions.as_slice() else { panic!("Donal offer") };
                *body=Program { instructions: vec![Instruction::Effect {
                    result: ResultId(1), operation: Operation::PlayersDo {
                        players: PlayerSet::One(PlayerRef::AbilityController), any_one:false, optional:true, once_each_turn:true,
                        body:vec![Operand::Program(offered.clone())],otherwise:vec![],
                    },
                }] };
            }
            assert_eq!(
                serde_json::to_value(expected).unwrap(),
                serde_json::to_value(fresh).unwrap(),
                "{}",
                before["faces"][0]["name"]
            );
            validate::unified(&saved).unwrap();
            let text = human::write(&saved).unwrap();
            assert!(!text.contains("TokenCopyEffects"));
            assert!(!text.contains("CopyEffects"));
            let back = human::read(&text).unwrap();
            for (a, b) in saved.faces.iter().zip(back.faces.iter()) {
                assert_eq!(
                    serde_json::to_value(canonical::card(a).unwrap()).unwrap(),
                    serde_json::to_value(canonical::card(b).unwrap()).unwrap()
                );
            }
        }
    });
}

#[test]
fn source_copy_forms_must_belong_to_their_declared_family() {
    use Operand as O;
    let exception = O::Vocabulary {
        family: "CopyEffect".into(),
        form: "RemoveThisAbility".into(),
    };
    assert!(mtgish_ast::copying::from_source(&[exception]).is_err());
    let exception = O::Vocabulary {
        family: "TokenCopyEffect".into(),
        form: "RemoveThisAbility".into(),
    };
    mtgish_ast::copying::from_source(std::slice::from_ref(&exception)).unwrap();
    let wrapped = O::Term {
        family: "CopyEffects".into(),
        form: "CopyEffects".into(),
        operands: vec![exception],
    };
    assert!(mtgish_ast::copying::from_source(&[wrapped]).is_err());
}

#[test]
fn shared_ptx_values_are_expanded_into_both_expressions() {
    use Operand as O;
    let x = O::Term {
        family: "PTXValue".into(),
        form: "X".into(),
        operands: vec![],
    };
    let input = O::Term {
        family: "CopyEffect".into(),
        form: "SetPT".into(),
        operands: vec![O::Term {
            family: "PT".into(),
            form: "PTX".into(),
            operands: vec![x.clone(), x, O::Number(Expr::BoundValue(ResultId(3)))],
        }],
    };
    let result = mtgish_ast::copying::from_source(&[input]).unwrap();
    assert!(matches!(
        result.as_slice(),
        [CopyException::SetPowerToughness {
            power: Expr::BoundValue(ResultId(3)),
            toughness: Expr::BoundValue(ResultId(3))
        }]
    ));
}

#[test]
fn named_copy_documents_retain_every_binding() {
    mtgish_ast::corpus::on_large_stack(|| {
        for source in include_str!("fixtures/copy_documents_expected.jsonl").lines() {
            let old: Value = serde_json::from_str(source).unwrap();
            let document = human::document::Document::from_json(source)
                .unwrap_or_else(|e| panic!("{}: {e}", old["card"]["faces"][0]["name"]));
            assert_eq!(document.card().schema_version, SCHEMA_VERSION);
            assert_eq!(
                serde_json::to_value(document.bindings()).unwrap(),
                old["bindings"]
            );
            let expected = read_ir(&old["card"].to_string()).unwrap();
            assert_eq!(
                serde_json::to_value(document.card()).unwrap(),
                serde_json::to_value(expected).unwrap()
            );
            let output = document.write().unwrap();
            for binding in document.bindings().iter().filter(|b| b.explicit) {
                assert!(output.contains(&binding.name));
            }
            let saved = serde_json::to_string(&document).unwrap();
            assert_eq!(
                human::document::Document::from_json(&saved)
                    .unwrap()
                    .write()
                    .unwrap(),
                output
            );
        }
    });
}
