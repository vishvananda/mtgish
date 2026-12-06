//! Prepare selections introduced by Source selectors at the operation that
//! consumes them. Selector reduction also runs outside an executable program.
use super::{
    ir::*,
    movement::{self, EntryState},
    semantics::bind_arrival_flags,
    visit::{VisitorMut, WalkMut},
};

const SELECTION: &str = "MTGish::ResolutionSelection";

pub(crate) fn random(objects: ObjectSet, count: Expr) -> ObjectSet {
    choose(None, objects, Count::AsManyAsCan(count))
}

pub(crate) fn choose(chooser: Option<PlayerSet>, objects: ObjectSet, count: Count) -> ObjectSet {
    ObjectSet::Primitive {
        name: SELECTION.into(),
        operands: vec![
            Operand::Objects(objects),
            chooser.map_or(Operand::Absent, Operand::Players),
            encode_count(count),
        ],
    }
}

fn encode_count(count: Count) -> Operand {
    let (kind, operands) = match count {
        Count::Exactly(n) => ("Exactly", vec![Operand::Number(n)]),
        Count::UpTo(n) => ("UpTo", vec![Operand::Number(n)]),
        Count::AtLeast(n) => ("AtLeast", vec![Operand::Number(n)]),
        Count::AsManyAsCan(n) => ("AsManyAsCan", vec![Operand::Number(n)]),
        Count::AnyNumber => ("AnyNumber", vec![]),
        Count::Between { minimum, maximum } => (
            "Between",
            vec![Operand::Number(minimum), Operand::Number(maximum)],
        ),
        Count::PerPlayer { players, each } => (
            "PerPlayer",
            vec![Operand::Players(players), encode_count(*each)],
        ),
    };
    Operand::Term {
        family: "Count".into(),
        form: kind.into(),
        operands,
    }
}

fn decode_count(operand: &Operand) -> Option<Count> {
    let Operand::Term { form, operands, .. } = operand else {
        return None;
    };
    Some(match (form.as_str(), operands.as_slice()) {
        ("Exactly", [Operand::Number(n)]) => Count::Exactly(n.clone()),
        ("UpTo", [Operand::Number(n)]) => Count::UpTo(n.clone()),
        ("AtLeast", [Operand::Number(n)]) => Count::AtLeast(n.clone()),
        ("AsManyAsCan", [Operand::Number(n)]) => Count::AsManyAsCan(n.clone()),
        ("AnyNumber", []) => Count::AnyNumber,
        ("Between", [Operand::Number(minimum), Operand::Number(maximum)]) => Count::Between {
            minimum: minimum.clone(),
            maximum: maximum.clone(),
        },
        ("PerPlayer", [Operand::Players(players), each]) => Count::PerPlayer {
            players: players.clone(),
            each: Box::new(decode_count(each)?),
        },
        _ => return None,
    })
}

struct Selections {
    root: bool,
    steps: Vec<SelectionStep>,
}

impl Selections {
    fn add(
        &mut self,
        chooser: SelectionChooser,
        objects: ObjectSet,
        count: Count,
        constraints: Vec<SelectionConstraint>,
    ) -> ObjectSet {
        let binding = SelectionId(self.steps.len() as u32);
        self.steps.push(SelectionStep {
            binding: binding.clone(),
            chooser,
            objects,
            count,
            constraints,
        });
        ObjectSet::Prepared(binding)
    }

    fn wrap(self, action: Operation) -> Operation {
        if self.steps.is_empty() {
            action
        } else {
            Operation::WithSelections {
                steps: self.steps,
                action: Box::new(action),
            }
        }
    }
}

impl VisitorMut for Selections {
    fn operation(&mut self, _: &mut Operation) -> bool {
        std::mem::replace(&mut self.root, false)
    }
    fn instruction(&mut self, _: &mut Instruction) -> bool {
        false
    }
    fn ability(&mut self, _: &mut Ability) -> bool {
        false
    }
    fn cost(&mut self, _: &mut Cost) -> bool {
        false
    }
    fn announcement(&mut self, _: &mut Announcement) -> bool {
        false
    }
    fn target_spec(&mut self, _: &mut TargetSpec) -> bool {
        false
    }
    fn event_spec(&mut self, _: &mut EventSpec) -> bool {
        false
    }
    fn object_filter(&mut self, _: &mut ObjectFilter) -> bool {
        false
    }

    fn object_set_end(&mut self, objects: &mut ObjectSet) {
        let ObjectSet::Primitive { name, operands } = objects else {
            return;
        };
        if name != SELECTION {
            return;
        }
        let [Operand::Objects(pool), chooser, count] = operands.as_slice() else {
            return;
        };
        let chooser = match chooser {
            Operand::Absent => SelectionChooser::Chance,
            Operand::Players(players) => SelectionChooser::Players(players.clone()),
            _ => return,
        };
        let Some(count) = decode_count(count) else {
            return;
        };
        *objects = self.add(chooser, pool.clone(), count, vec![]);
    }
}

struct Prepare;
impl VisitorMut for Prepare {
    fn operation_end(&mut self, operation: &mut Operation) {
        if matches!(operation, Operation::WithSelections { .. }) {
            return;
        }
        let mut selections = Selections {
            root: true,
            steps: vec![],
        };
        operation.walk_mut(&mut selections);
        if !selections.steps.is_empty() {
            let action = std::mem::replace(operation, Operation::Together(vec![]));
            *operation = selections.wrap(action);
        }
    }
}

pub(crate) fn prepare<T: WalkMut>(value: &mut T) {
    value.walk_mut(&mut Prepare);
}

/// Lower a Source movement with optional selection and arrival flags.
pub(crate) fn move_cards(
    actor: PlayerSet,
    mut cards: ObjectSet,
    count: Option<Count>,
    random: bool,
    group: Option<Box<Operand>>,
    mut destination: Destination,
    flags: Vec<Operand>,
    face_down: Option<FaceDownAs>,
) -> Operation {
    let mut entry = bind_arrival_flags(&flags);
    match entry.controller.take() {
        Some(EntryController::Player(player)) => destination = Destination::Battlefield(player),
        Some(EntryController::Owner) => destination = Destination::OwnersBattlefield,
        _ => {}
    }
    if let Some(shape) = face_down {
        entry.states.push(EntryState::FaceDownAs(shape));
    }
    let mut terms = MovementTerms::default();
    if matches!(destination, Destination::OwnersLibraryTopOrBottom) {
        terms.placement = MovementPlacement::By(actor.clone());
    }
    let mut selections = Selections {
        root: false,
        steps: vec![],
    };
    cards.walk_mut(&mut selections);
    let mut constraints = group
        .iter()
        .map(|g| group_constraint(g))
        .collect::<Vec<_>>();
    if let Some(mut count) = count {
        count.walk_mut(&mut selections);
        constraints.iter_mut().for_each(|c| c.walk_mut(&mut selections));
        cards = selections.add(
            if random {
                SelectionChooser::Chance
            } else {
                SelectionChooser::Players(actor.clone())
            },
            cards,
            count,
            constraints,
        );
    } else {
        terms.qualifiers = constraints;
        if random {
            terms.order = MovementOrder::Random;
        }
    }
    match movement::move_to(cards, destination, entry, false, terms) {
        Ok(action) => selections.wrap(action),
        Err(message) => Operation::Named {
            actor,
            form: Named {
                source_type: "Movement".into(),
                form: message,
                operands: flags,
            },
        },
    }
}
fn descriptor(operand: &Operand) -> Option<(&str, &str, &[Operand])> {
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

fn group_constraint(group: &Operand) -> SelectionConstraint {
    let Some((family, form, args)) = descriptor(group) else {
        return SelectionConstraint::Primitive {
            name: "MovementGroup::Unclassified".into(),
            operands: vec![group.clone()],
        };
    };
    if family == "GroupFilter" {
        use DistinctProperty as D;
        use SelectionConstraint as C;
        let known = match (form, args) {
            ("DifferentNames", []) => Some(C::DifferentNames),
            ("DifferentManaValues", []) => Some(C::DifferentProperty(Property::ManaValue)),
            ("DifferentPowers", []) => Some(C::DifferentProperty(Property::Power)),
            ("DifferentControllers" | "ControlledByDifferentPlayers", []) => {
                Some(C::DifferentControllers)
            }
            ("TotalPowerIs" | "TotalManaValueIs", [Operand::Comparison(comparison, amount)]) => {
                Some(C::TotalProperty {
                    property: if form == "TotalPowerIs" {
                        Property::Power
                    } else {
                        Property::ManaValue
                    },
                    comparison: comparison.clone(),
                    amount: amount.clone(),
                })
            }
            ("ShareACardType", []) => Some(C::CommonProperty(D::CardTypes)),
            ("ShareAllCardTypes", []) => Some(C::AllSameProperty(D::CardTypes)),
            ("ShareAColor", []) => Some(C::CommonProperty(D::Colors)),
            ("HasAColorNotInCommon", []) => Some(C::NoCommonProperty(D::Colors)),
            ("ShareACreatureType" | "ShareACreatureTypeOfChoice", []) => {
                Some(C::CommonProperty(D::CreatureTypes))
            }
            ("SharesNoCreatureTypes", []) => Some(C::NoCommonProperty(D::CreatureTypes)),
            ("ShareALandType", []) => Some(C::CommonProperty(D::LandTypes)),
            ("ShareAGraveyard", []) => Some(C::CommonProperty(D::Owners)),
            ("SameNames", []) => Some(C::CommonProperty(D::Names)),
            ("SameToughness", []) => Some(C::CommonProperty(D::Toughness)),
            ("ControlledByTheSamePlayer", []) => Some(C::CommonProperty(D::Controllers)),
            ("SharesANameWithEachPermanent", [Operand::Objects(objects)]) => {
                Some(C::NamedAfterOneEach(objects.clone()))
            }
            ("ANumberOfDifferentCardTypes", [Operand::Comparison(comparison, amount)]) => {
                Some(C::DistinctCount {
                    property: D::CardTypes,
                    comparison: comparison.clone(),
                    amount: amount.clone(),
                })
            }
            ("OnePerCardType", []) => Some(C::OneForEachCardType(CardTypeDomain::All)),
            ("OnePerPermanentType", []) => Some(C::OneForEachCardType(CardTypeDomain::Permanent)),
            ("OneAndAllSameName", []) => Some(C::AllWithChosenName),
            ("OnePerCardTypeAmong", [Operand::Objects(objects)]) => Some(C::OneForEachCardType(
                CardTypeDomain::AmongObjects(objects.clone()),
            )),
            ("OnePerCardTypeAmong", [Operand::Filter(ObjectFilter::AllOf(parts))]) => {
                let casts = parts.iter().find_map(|p| match p {
                    ObjectFilter::Cast {
                        by: Some(by),
                        from: None,
                    } => Some(by.clone()),
                    _ => None,
                });
                let filters = parts
                    .iter()
                    .filter(|p| !matches!(p, ObjectFilter::Cast { .. }))
                    .cloned()
                    .collect();
                casts.map(|by| {
                    C::OneForEachCardType(CardTypeDomain::AmongCasts {
                        by,
                        filter: ObjectFilter::AllOf(filters),
                        window: HistoryWindow::ThisTurn,
                    })
                })
            }
            _ => None,
        };
        if let Some(known) = known {
            return known;
        }
    }
    SelectionConstraint::Primitive {
        name: format!("{family}::{form}"),
        operands: args.to_vec(),
    }
}
