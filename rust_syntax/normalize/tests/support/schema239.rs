//! Upgrade the wire shapes in frozen pre-239 JSON assertions.
use serde_json::{Value, json};

pub fn tree(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(tree),
        Value::Object(fields) => fields.values_mut().for_each(tree),
        _ => return,
    }
    node(value);
}

pub fn node(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        if let Some(mut old) = fields.remove("PlayPermissionWith") {
            let mut permission = old["permission"]["PlayPermission"].take();
            permission["terms"] = old["terms"].take();
            fields.insert("PlayPermission".into(), permission);
        }
        if let Some(permission) = fields
            .get_mut("PlayPermission")
            .and_then(Value::as_object_mut)
        {
            if let Some(origin) = permission.remove("from") {
                permission.insert("origins".into(), json!([origin]));
            }
            for field in ["terms", "cast_effects", "counter_payment"] {
                permission.entry(field).or_insert(Value::Null);
            }
        }
        if let Some(recipients) = fields.get_mut("RedirectDamage") {
            if recipients.get("amount").is_none() {
                *recipients = json!({"recipients":recipients,"amount":"All"});
            }
        }
        if let Some(Value::Array(parts)) = fields.remove("RedirectSomeDamage") {
            fields.insert(
                "RedirectDamage".into(),
                json!({"recipients":parts[1],"amount":{"UpTo":parts[0]}}),
            );
        }
        if let Some(args) = fields.get_mut("change") {
            if args == "PreventDamage" {
                *args = json!({"PreventDamage":"All"});
            }
        }
        if let Some(types) = fields.remove("AddCreatureTypes") {
            fields.insert("Subtypes".into(), json!({"Add":types}));
        }
        if let Some(changes) = fields.get_mut("Perpetual").and_then(Value::as_array_mut) {
            for change in changes {
                if change["kind"] == "GrantKeyword" {
                    *change = json!({"kind":"GrantAbility","args":{"kind":"Keyword","args":change["args"]}});
                }
            }
        }
    }
    if value["kind"] == "Compare" && value["args"]["left"]["kind"] == "CountObjects" {
        if let Some(filter) = value.pointer_mut("/args/left/args/args/filter") {
            remove_any_filter(filter);
        }
    }
    let args = &value["args"];
    let replacement = match value["kind"].as_str() {
        Some("CreatureTypes") if args["types"] == "All" => json!({"kind":"AllCreatureTypes"}),
        Some("CreatureTypes") if args["mode"] == "Add" => {
            json!({"kind":"Subtypes","args":{"Add":args["types"]["Listed"]}})
        }
        Some("CreatureTypes") => {
            json!({"kind":"Subtypes","args":{"Replace":{"Creature":args["types"]["Listed"]}}})
        }
        Some("SetPower") => {
            json!({"kind":"SetBasePowerToughness","args":{"power":args,"toughness":null}})
        }
        Some("SetToughness") => {
            json!({"kind":"SetBasePowerToughness","args":{"power":null,"toughness":args}})
        }
        Some("AddLandType" | "AddArtifactType") => {
            json!({"kind":"Subtypes","args":{"Add":[args]}})
        }
        Some("AddEnchantmentType") if args["kind"] == "Vocabulary" => {
            json!({"kind":"Subtypes","args":{"Add":[args["args"]["form"]]}})
        }
        Some("AddCreatureTypes") => json!({"kind":"Subtypes","args":{"Add":args}}),
        Some("SetArtifactType") => {
            json!({"kind":"Subtypes","args":{"Replace":{"Artifact":[args]}}})
        }
        Some("SetEnchantmentTypes") => {
            json!({"kind":"Subtypes","args":{"Replace":{"Enchantment":args}}})
        }
        Some("RemoveSubtype") => json!({"kind":"Subtypes","args":{"Remove":[args]}}),
        Some("Controls") if args.get("minimum").is_some() => {
            let mut filter = args["filter"].clone();
            remove_any_filter(&mut filter);
            json!({
            "kind":"Compare","args":{
                "left":{"kind":"CountObjects","args":{"kind":"Zone","args":{
                    "scope":{"Players":{"zone":"Battlefield","players":{"kind":"One","args":args["player"]}}},
                    "kind":"Permanent", "filter":filter
                }}},
                "test":{"kind":"Compare","args":{"comparison":"GreaterOrEqual","value":{"kind":"Constant","args":args["minimum"]}}}
            }
            })
        }
        Some("DealDamage") if args.get("additional").is_none() => {
            value["args"]["rider"] = Value::Null;
            value["args"]["additional"] = json!([]);
            return;
        }
        Some("DealDamageWith") => json!({"kind":"DealDamage","args":{
            "source":args["source"], "recipients":args["recipients"], "amount":args["amount"],
            "rider":args["rider"], "additional":[], "preventable":true
        }}),
        Some("DealDamageParts") => {
            let (first, remaining) = args["parts"].as_array().unwrap().split_first().unwrap();
            let additional: Vec<_> = remaining.iter().map(|part| {
                json!({"recipients":part["recipients"],"amount":part["amount"],"rider":null})
            }).collect();
            json!({"kind":"DealDamage","args":{
                "source":args["source"], "recipients":first["recipients"], "amount":first["amount"],
                "rider":null, "additional":additional, "preventable":args["preventable"]
            }})
        }
        Some("PlayWith") => {
            value["kind"] = json!("PlayCards");
            return;
        }
        Some("Retarget") if args.get("suppress_triggers").is_none() => {
            value["args"]["suppress_triggers"] = Value::Null;
            return;
        }
        Some("PlayCards") if args.get("terms").is_none() => {
            let args = value["args"].as_object_mut().unwrap();
            let mut terms = serde_json::to_value(mtgish_ast::ir::PlayTerms::default()).unwrap();
            terms["cost"] = args.remove("cost").unwrap();
            terms["into_exile"] = args.remove("into_exile").unwrap();
            args.insert("terms".into(), terms);
            args.insert("group".into(), Value::Null);
            return;
        }
        _ => return,
    };
    *value = replacement;
}

fn remove_any_filter(filter: &mut Value) {
    if filter["kind"] == "AllOf" {
        let members = filter["args"].as_array_mut().unwrap();
        members.retain(|value| value["kind"] != "Any");
        match members.len() {
            0 => *filter = json!({"kind":"Any"}),
            1 => *filter = members.pop().unwrap(),
            _ => {}
        }
    }
}

pub fn upgrade(mut value: Value) -> Value {
    tree(&mut value);
    value
}
