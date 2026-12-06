// Project MTGish's bound source flags before the contract builds a typed
// battlefield or exile arrival. Unsupported flags remain visible as drafts.
pub fn bind_arrival_flags(flags: &[Operand]) -> crate::movement::EntrySpec {
    let mut entry = crate::movement::EntrySpec::default();
    let mut hidden = false;
    for flag in flags {
        bind_arrival_flag(flag, &mut entry, &mut hidden);
    }
    if hidden
        && !entry
            .states
            .iter()
            .any(|state| matches!(state, EntryState::FaceDown))
    {
        entry.states.push(EntryState::FaceDown);
    }
    entry
}

fn arrival_flag_descriptor(operand: &Operand) -> Option<(&str, &str, &[Operand])> {
    match operand {
        Operand::Vocabulary { family, form } => Some((family, form, &[])),
        Operand::Term {
            family,
            form,
            operands,
        } => Some((family, form, operands)),
        Operand::Form(named) => Some((&named.source_type, &named.form, &named.operands)),
        _ => None,
    }
}

fn bind_arrival_flag(
    flag: &Operand,
    entry: &mut crate::movement::EntrySpec,
    hidden: &mut bool,
) {
    if let Operand::List(flags) = flag {
        for flag in flags {
            bind_arrival_flag(flag, entry, hidden);
        }
        return;
    }
    let Some((family, form, args)) = arrival_flag_descriptor(flag) else {
        entry.states.push(EntryState::Draft {
            name: "MovementEntry::Unclassified".into(),
            operands: vec![flag.clone()],
        });
        return;
    };
    if family == "CounterType" {
        if let Some(kind) = counter_kind(flag) {
            entry.counters.push((kind, Expr::Constant(1)));
            return;
        }
    }
    match (family, form, args) {
        ("EnterFlag", "EntersNormally", []) => {}
        ("EnterFlag", "EntersTapped", []) => entry.tapped = true,
        ("EnterFlag", "EntersUnderPlayersControl", [Operand::Player(player)]) => {

            entry.controller = Some(EntryController::Player(player.clone()));
        }
        ("EnterFlag", "EntersUnderAPlayersControl", [Operand::Players(players)]) => {

            entry.controller = Some(EntryController::Player(PlayerRef::OneOf(Box::new(
                players.clone(),
            ))));
        }
        ("EnterFlag", "EntersUnderOwnersControl", []) => {

            entry.controller = Some(EntryController::Owner);
        }
        ("EnterFlag", "EntersAttachedToPermanent", [Operand::Object(host)]) => {
            entry.states.push(EntryState::AttachedTo(host.clone()))
        }
        ("EnterFlag", "EntersAttachedToAPermanent", [Operand::Objects(objects)]) => entry
            .states
            .push(EntryState::AttachedToChosen(ObjectFilter::InSet(Box::new(
                objects.clone(),
            )))),
        ("EnterFlag", "EntersAttachedToPlayer", [Operand::Player(player)]) => entry
            .states
            .push(EntryState::AttachedToPlayer(player.clone())),
        ("EnterFlag", "EntersWithACounter", [kind]) => match counter_kind(kind) {
            Some(kind) => entry.counters.push((kind, Expr::Constant(1))),
            None => entry.states.push(reduce_entry_flag(
                format!("{family}::{form}"),
                args.to_vec(),
            )),
        },
        ("EnterFlag", "EntersWithNumberCounters", [Operand::Number(amount), kind]) => {
            match counter_kind(kind) {
                Some(kind) => entry.counters.push((kind, amount.clone())),
                None => entry.states.push(reduce_entry_flag(
                    format!("{family}::{form}"),
                    args.to_vec(),
                )),
            }
        }
        ("EnterFlag", "EntersTransformed" | "EntersConverted", []) => {
            entry.states.push(EntryState::Transformed)
        }
        ("EnterFlag", "EntersFaceDown", []) => entry.states.push(EntryState::FaceDown),
        ("EntryState", "FaceDown", []) => entry.states.push(EntryState::FaceDown),
        ("ExiledCardEffect", "AddAbility", [Operand::Ability(ability)]) => {
            entry
                .states
                .push(EntryState::Changes(vec![Change::GrantAbility(
                    ability.clone(),
                )]));
        }
        ("ExiledCardEffect", "AddAbilityIfItDoesntHaveIt", [Operand::Ability(ability)]) => entry
            .states
            .push(EntryState::Changes(vec![Change::GrantAbilityIfAbsent(
                ability.clone(),
            )])),
        ("EnterFlag", "EntersFlipped", []) => entry.states.push(EntryState::Flipped),
        ("EnterFlag", "EntersAttacking", []) => entry.states.push(EntryState::Attacking {
            player: None,
            or_planeswalker: false,
        }),
        ("EnterFlag", "EntersAttackingPlayer", [Operand::Player(player)]) => {
            entry.states.push(EntryState::Attacking {
                player: Some(player.clone()),
                or_planeswalker: false,
            })
        }
        (
            "EnterFlag",
            "EntersAttackingPlayerOrPlaneswalkerControlledBy",
            [Operand::Player(player)],
        ) => entry.states.push(EntryState::Attacking {
            player: Some(player.clone()),
            or_planeswalker: true,
        }),
        ("EnterFlag", "EntersBlockingAttacker", [Operand::Object(host)]) => {
            entry.states.push(EntryState::Blocking(host.clone()))
        }
        ("ExileFlag", "ExilesIntoShuffledFaceDownPile", []) => {
            *hidden = true;
            entry.states.push(EntryState::ExilePile { shuffled: true });
        }
        ("ExileFlag", "FaceDownPile" | "ExilesIntoFaceDownPile", []) => {
            *hidden = true;
            entry.states.push(EntryState::ExilePile { shuffled: false });
        }
        ("ExileFlag", "FaceUpPile" | "ExilesIntoFaceUpPile", []) => {
            entry.states.push(EntryState::ExilePile { shuffled: false })
        }
        ("ExileFlag", "ExilesFaceDown", []) => *hidden = true,
        ("ExileFlag", "ExilesFaceUp", []) => *hidden = false,
        _ => entry.states.push(reduce_entry_flag(
            format!("{family}::{form}"),
            args.to_vec(),
        )),
    }
}
