//! The checked-in legacy tagged Source JSON must describe the same complete
//! records as parser RON, even though default Rust serde uses external tags.
use mtgish_ast::{corpus, mtg_types::OracleCard};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::BufRead,
};
fn untag(value: Value) -> Value {
    untag_value(value, true)
}
fn untag_value(value: Value, root: bool) -> Value {
    match value {
        Value::Array(values) => {
            Value::Array(values.into_iter().map(|v| untag_value(v, false)).collect())
        }
        Value::Object(mut fields) => {
            if let Some(tag) = fields.keys().find(|key| key.starts_with('_')).cloned() {
                let variant = fields.remove(&tag).unwrap().as_str().unwrap().to_owned();
                // Nested card faces are Source structs, despite legacy JSON
                // adding the same tag used for the root OracleCard enum.
                if tag == "_OracleCard" && !root {
                    return untag_value(Value::Object(fields), false);
                }
                if fields.is_empty() {
                    return Value::String(variant);
                }
                let payload = if fields.len() == 1 && fields.contains_key("args") {
                    untag_value(fields.remove("args").unwrap(), false)
                } else {
                    untag_value(Value::Object(fields), false)
                };
                Value::Object([(variant, payload)].into_iter().collect())
            } else {
                Value::Object(
                    fields
                        .into_iter()
                        .map(|(key, value)| (key, untag_value(value, false)))
                        .collect(),
                )
            }
        }
        other => other,
    }
}
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
enum RecordKey {
    Card(String),
    StickerSheet(Vec<String>),
}

fn key(card: &OracleCard, value: &Value) -> RecordKey {
    if let Some(stickers) = value
        .pointer("/StickerSheet/Stickers")
        .and_then(Value::as_array)
    {
        // Source stores a sheet's three name stickers instead of a card name.
        let names: Vec<_> = stickers
            .iter()
            .filter_map(|sticker| sticker["NameSticker"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(names.len(), 3);
        return RecordKey::StickerSheet(names);
    }
    let name = corpus::Identity::of(card)
        .unwrap()
        .names
        .into_iter()
        .next()
        .unwrap();
    RecordKey::Card(name)
}

pub fn assert_fixture_matches(text: &str) {
    let wanted: BTreeSet<_> = text
        .lines()
        .map(|line| {
            let card: OracleCard = ron::from_str(line).unwrap();
            key(&card, &serde_json::to_value(&card).unwrap())
        })
        .collect();
    let names: Vec<_> = wanted
        .iter()
        .filter_map(|key| match key {
            RecordKey::Card(name) => Some(name),
            RecordKey::StickerSheet(_) => None,
        })
        .collect();
    let include_sheets = names.len() < wanted.len();

    // The historical fixtures identify the cards under test. Compare both wire
    // formats from the same release so a parser update cannot skew that check.
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let published_ron = std::fs::read_to_string(data.join("mtgish.lines.ron")).unwrap();
    let named_ron: Vec<_> = names.iter().map(|name| format!("Name: {name:?}")).collect();
    let mut source = BTreeMap::new();
    for line in published_ron.lines() {
        if !named_ron.iter().any(|name| line.contains(name))
            && !(include_sheets && line.starts_with("StickerSheet("))
        {
            continue;
        }
        let card: OracleCard = ron::from_str(line).unwrap();
        let value = serde_json::to_value(&card).unwrap();
        let key = key(&card, &value);
        if wanted.contains(&key) {
            assert!(
                !source.contains_key(&key),
                "duplicate published RON record for {key:?}"
            );
            source.insert(key, value);
        }
    }
    assert_eq!(
        source.keys().collect::<BTreeSet<_>>(),
        wanted.iter().collect()
    );

    let path = data.join("mtgish.lines.json");
    let named_json: Vec<_> = names
        .iter()
        .map(|name| format!("\"Name\":{name:?}"))
        .collect();
    for line in std::io::BufReader::new(std::fs::File::open(path).unwrap()).lines() {
        let line = line.unwrap();
        if !named_json.iter().any(|name| line.contains(name))
            && !(include_sheets && line.contains(r#""_OracleCard":"StickerSheet""#))
        {
            continue;
        }
        let value = untag(serde_json::from_str(&line).unwrap());
        let card: OracleCard = serde_json::from_value(value.clone()).unwrap();
        let key = key(&card, &value);
        if wanted.contains(&key) {
            let expected = source
                .remove(&key)
                .unwrap_or_else(|| panic!("duplicate tagged JSON record for {key:?}"));
            assert_eq!(value, expected, "{key:?}");
        }
    }
    assert!(
        source.is_empty(),
        "missing tagged JSON rows: {:?}",
        source.keys()
    );
}
