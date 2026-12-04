use mtgish_ast::{mtg_types::OracleCard, unified, validate};
use serde_json::Value;

fn lower_source(line: &str) -> Value {
    let source: OracleCard = ron::from_str(line).unwrap();
    let report = unified::lower(&source);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    validate::unified(&report.card).unwrap();
    serde_json::to_value(report.card).unwrap()
}

fn mode_count(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(items) => items.iter().find_map(mode_count),
        Value::Object(items) => items
            .get("modes")
            .and_then(|modes| modes.get("count"))
            .or_else(|| items.values().find_map(mode_count)),
        _ => None,
    }
}

fn find<'a>(value: &'a Value, kind: &str) -> Option<&'a Value> {
    if value["kind"] == kind {
        return Some(&value["args"]);
    }
    match value {
        Value::Array(items) => items.iter().find_map(|item| find(item, kind)),
        Value::Object(items) => items.values().find_map(|item| find(item, kind)),
        _ => None,
    }
}

#[test]
fn current_source_keeps_mode_counts_and_remembers_the_original_host() {
    let mut cases = include_str!("fixtures/latest_source_controls.ronl")
        .lines()
        .map(lower_source);
    let raffine = cases.next().unwrap();
    assert!(find(&raffine, "CreatePerpetualEffect").is_some());

    let optional = cases.next().unwrap();
    let optional_modes = mode_count(&optional).unwrap();
    assert_eq!(optional_modes["minimum"]["args"], 1);
    assert_eq!(optional_modes["maximum"]["args"]["then"]["args"], 2);

    let mandatory = cases.next().unwrap();
    let mandatory_modes = mode_count(&mandatory).unwrap();
    assert_eq!(mandatory_modes["minimum"], mandatory_modes["maximum"]);
    assert_eq!(mandatory_modes["minimum"]["args"]["then"]["args"], 2);

    let apathy = cases.next().unwrap();
    let captured = &apathy["faces"][0]["abilities"][2]["args"]["event"]["WithOtherObject"];
    assert_eq!(captured["object"]["kind"], "AttachedTo");
    assert_eq!(captured["event"]["Turn"]["point"], "UpkeepBegins");
    assert!(find(&apathy, "EventOther").is_some());

    let beam = cases.next().unwrap();
    assert!(beam.to_string().contains("DuringNextUntapStep"));
    let genju = cases.next().unwrap();
    assert!(find(&genju, "Move").is_some());

    let harrier = cases.next().unwrap();
    let reduce = find(&harrier, "ReduceSpeed").unwrap();
    assert_eq!(reduce["floor"]["args"], 1);

    let temple = cases.next().unwrap();
    assert_eq!(find(&temple, "Subtype").unwrap(), "Dimension");
}

#[test]
fn reveal_until_accepts_both_source_arities() {
    use mtgish_ast::mtg_types::Action;
    for source in [
        "RevealCardsFromTheTopOfLibraryUntilACardOfTypeIsRevealedOrUntilNumberCardsAreRevealed(IsCardtype(Artifact),ValueX)",
        "RevealCardsFromTheTopOfLibraryUntilACardOfTypeIsRevealedOrUntilNumberCardsAreRevealed(IsCardtype(Artifact),ValueX,[])",
    ] {
        let action: Action = ron::from_str(source).unwrap();
        assert!(matches!(
            action,
            Action::RevealCardsFromTheTopOfLibraryUntilACardOfTypeIsRevealedOrUntilNumberCardsAreRevealed(_, _, steps) if steps.is_empty()
        ));
    }
}
