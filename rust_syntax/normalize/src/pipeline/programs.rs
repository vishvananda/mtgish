//! Structural instruction recipes. LoopBinding, result allocation, and legality are
//! later operations. Unresolved source is permitted here, never in final Card.
use super::{
    numbers::number_tree,
    operands::{check_tree, cost_tree, CheckRecipe, CostRecipe},
    source_tree, ExpandedRecipe, Quantity,
};
use crate::{
    mtg_types as source,
    program_spec::{Domain, Registry},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum InstructionRecipe {
    Source(ProgramSource),
    Effect(ExpandedRecipe),
    Sequence(Vec<InstructionRecipe>),
    Actor {
        actor: ActorInput,
        body: Box<InstructionRecipe>,
    },
    Optional {
        actor: ActorInput,
        body: Box<InstructionRecipe>,
    },
    Conditional {
        condition: CheckRecipe,
        negated: bool,
        then: Box<InstructionRecipe>,
        otherwise: Box<InstructionRecipe>,
    },
    Payment {
        player: Option<source::Player>,
        cost: CostRecipe,
        optional: bool,
    },
    Targeted {
        targets: Vec<source::Target>,
        body: Box<InstructionRecipe>,
    },
    Distributed {
        targets: Vec<source::DistributedTarget>,
        distribution: source::Distribution,
        body: Box<InstructionRecipe>,
    },
    Modal {
        bounds: ModeBounds,
        modes: Vec<InstructionRecipe>,
        weights: Vec<i64>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ActorInput {
    Inherit,
    Player(source::Player),
    Batch(source::Players),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ModeBounds {
    Implied,
    Exact(i64),
    All,
    OneOrMore,
    AnyNumber,
    UpTo(i64),
    UpToSource(Quantity),
    RepeatSource(Quantity),
    UpToRepeatSource(Quantity),
    OneOrBothIf(source::Condition),
    BothIf(source::Condition),
    Unchosen(bool),
    UnchosenLastCombat(source::Player),
    Random,
    Chooser(source::Players),
    OneOrMoreIf(source::Condition),
    /// One mode, picked by this condition rather than a player.
    Either(source::Condition),
    ExactlyDifferentTargets(i64),
    MayDifferentTargets(i64),
    Budget(Quantity),
    Escalate(source::Cost),
    DifferentTargets,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ProgramSource {
    Action(source::Action),
    Actions(source::Actions),
}
#[derive(Clone, Copy, Serialize)]
pub enum ProgramRef<'a> {
    Action(&'a source::Action),
    Actions(&'a source::Actions),
}
impl ProgramSource {
    pub fn as_ref(&self) -> ProgramRef<'_> {
        match self {
            Self::Action(a) => ProgramRef::Action(a),
            Self::Actions(a) => ProgramRef::Actions(a),
        }
    }
    pub fn decode(domain: Domain, value: &serde_json::Value) -> Result<Self, String> {
        match domain {
            Domain::Action => source_tree::decode(value)
                .map(Self::Action)
                .map_err(|e| e.to_string()),
            Domain::Actions => source_tree::decode(value)
                .map(Self::Actions)
                .map_err(|e| e.to_string()),
        }
    }
}
pub fn registry() -> &'static Registry {
    static REGISTRY: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| {
        Registry::parse(include_str!("../../rewrites/programs.json5"))
            .expect("validated program registry")
    })
}
pub fn source_key(value: ProgramRef<'_>) -> String {
    serde_json::to_string(&value).expect("typed program source")
}
pub fn rewrite(value: ProgramRef<'_>) -> Option<InstructionRecipe> {
    match value {
        ProgramRef::Action(a) => generated_action(a),
        ProgramRef::Actions(a) => {
            if let source::Actions::ActionList(actions) = a {
                if let Some(expanded) = expand_published_sequence(actions) {
                    return Some(InstructionRecipe::Sequence(
                        expanded.iter().map(action_tree).collect(),
                    ));
                }
            }
            generated_program(a)
        }
    }
}
pub fn action_tree(value: &source::Action) -> InstructionRecipe {
    generated_action(value).unwrap_or_else(|| {
        super::rewrite(value)
            .filter(|_| !has_row(value))
            .map(|s| InstructionRecipe::Effect(s.expand()))
            .unwrap_or_else(|| InstructionRecipe::Source(ProgramSource::Action(value.clone())))
    })
}

/// A form with both a recipe and a reviewed row lowers as an action, so the row
/// can take over when the recipe's operands don't resolve in this scope.
fn has_row(value: &source::Action) -> bool {
    let text = format!("{value:?}");
    let variant = text.split(['(', ' ']).next().unwrap_or(&text);
    crate::primitive_spec::lookup(&format!("Action::{variant}")).is_some()
}
pub fn program_tree(value: &source::Actions) -> InstructionRecipe {
    rewrite(ProgramRef::Actions(value))
        .unwrap_or_else(|| InstructionRecipe::Source(ProgramSource::Actions(value.clone())))
}

/// Expand bundled Source actions before the recipe binder assigns result slots.
fn expand_published_sequence(actions: &[source::Action]) -> Option<Vec<source::Action>> {
    use source::{Action as A, CardInHand as H, Condition as C, Player as P, Players as Ps};
    let (first, rest) = actions.split_first()?;
    match (first, rest) {
        (
            A::EachPlayerChoosesACardInHand(choosers),
            [A::EachPlayerAction(revealers, reveal), tail @ ..],
        ) if matches!(
            reveal.as_ref(),
            A::RevealCardFromHand(H::TheCardInHandChosenThisWay)
        ) && serde_json::to_value(choosers).ok() == serde_json::to_value(revealers).ok() =>
        {
            // Every card is chosen privately before the separate reveal pass.
            let choice = A::SecretlyChooseACardInHand(Box::new(source::CardsInHand::AnyCard));
            let mut actions = vec![
                A::EachPlayerAction(choosers.clone(), Box::new(choice)),
                A::EachPlayerAction(revealers.clone(), Box::new(A::RevealTheSecretlyChosenCard)),
            ];
            actions.extend_from_slice(tail);
            Some(actions)
        }
        (A::MayActions(draw), [A::If(condition, followup), tail @ ..])
            if matches!(draw.as_slice(), [A::DrawNumberCards(_)])
                && matches!(condition, C::PlayerPassesFilter(player, filter)
                    if matches!(player.as_ref(), P::You)
                        && matches!(filter.as_ref(), Ps::DrewACardThisWay)) =>
        {
            // Keep the conditional in the scope of the draw's actual receipt,
            // which only exists if the controller took the optional action.
            let mut optional = draw.clone();
            optional.push(A::Unless(C::ACardWasntDrawnThisWay, followup.clone()));
            let mut actions = vec![A::MayActions(optional)];
            actions.extend_from_slice(tail);
            Some(actions)
        }
        (A::PlayerAction(owner, action), _) => {
            let A::RevealHandAndPlayerMayChooseACardToPutOnBattlefield(chooser, cards, flags) =
                action.as_ref()
            else {
                return None;
            };
            let reveal = A::PlayerAction(owner.clone(), Box::new(A::RevealHand));
            Some(expand_hand_placement(
                reveal, owner, chooser, cards, flags, rest,
            ))
        }
        (A::LookAtPlayersHandAndMayChooseACardToPutOnBattlefield(owner, cards, flags), _) => {
            let look = A::LookAtPlayersHand(owner.clone());
            Some(expand_hand_placement(
                look,
                owner,
                &P::You,
                cards,
                flags,
                rest,
            ))
        }
        _ => None,
    }
}

fn expand_hand_placement(
    observation: source::Action,
    owner: &source::Player,
    chooser: &source::Player,
    cards: &source::Cards,
    flags: &[source::EnterFlag],
    rest: &[source::Action],
) -> Vec<source::Action> {
    use source::{Action as A, CardInHand as H, Condition as C};
    let dependent = rest
        .iter()
        .take_while(|action| hand_placement_followup(action))
        .count();
    let mut optional = vec![
        A::ChooseACardFromPlayersRevealedHand(Box::new(cards.clone()), Box::new(owner.clone())),
        A::PutCardFromHandOnBattlefield(H::TheCardInHandChosenThisWay, flags.to_vec()),
    ];
    if dependent != 0 {
        optional.push(A::If(
            C::APermanentWasPutOntoBattlefieldThisWay,
            rest[..dependent].to_vec(),
        ));
    }
    let mut actions = vec![
        observation,
        A::PlayerMayActions(Box::new(chooser.clone()), optional),
    ];
    actions.extend_from_slice(&rest[dependent..]);
    actions
}

fn hand_placement_followup(action: &source::Action) -> bool {
    use source::{Action as A, Actions, Permanent};
    let placed =
        |object: &Permanent| matches!(object, Permanent::ThePermanentPutOnTheBattlefieldThisWay);
    match action {
        A::CreatePermanentLayerEffect(object, _) => placed(object),
        A::CreateFutureTrigger(_, body) => matches!(
            body.as_ref(),
            Actions::ActionList(actions) if matches!(
                actions.as_slice(),
                [A::SacrificePermanent(object) | A::PutPermanentIntoItsOwnersHand(object)]
                    if placed(object)
            )
        ),
        _ => false,
    }
}
include!(concat!(env!("OUT_DIR"), "/pipeline_programs.rs"));
