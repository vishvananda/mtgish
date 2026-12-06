use mtgish_ast::{ir::*, mtg_types::OracleCard, unified, validate};

#[test]
fn arboria_matches_the_published_reading() {
    let source: OracleCard = ron::from_str(include_str!("fixtures/arboria.ronl").trim()).unwrap();
    let lowered = unified::lower(&source);
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    let saved: serde_json::Value = serde_json::from_str(include_str!("fixtures/arboria_expected.ir.json")).unwrap();
    let wrapper=serde_json::json!({"schema_version":SCHEMA_VERSION,"layout":"Card","faces":[saved],"data":[]});
    let expected = mtgish_ast::read_ir(&wrapper.to_string()).unwrap().faces.remove(0);
    validate::card(&expected).unwrap();
    assert_eq!(serde_json::to_value(&lowered.card.faces[0]).unwrap(), serde_json::to_value(expected).unwrap());
}
