// One binder for program recipes. It reuses the existing Context frame and
// branch invalidation; it does not turn each-player batches into iteration.
impl Context {
    fn prepared_program(
        &self,
        input: crate::pipeline::programs::ProgramRef<'_>,
    ) -> Option<crate::pipeline::programs::InstructionRecipe> {
        use crate::pipeline::programs;
        if !self.prepared.programs.is_empty() {
            if let Some(recipe) = self.prepared.programs.get(&programs::source_key(input)) {
                return Some(recipe.clone());
            }
        }
        programs::rewrite(input)
    }
    fn program_instruction(
        &mut self,
        recipe: &crate::pipeline::programs::InstructionRecipe,
        actor: &PlayerSet,
    ) -> Result<Instruction> {
        let mut program = self.bind_program_recipe(recipe, actor)?;
        if program.instructions.len() != 1 {
            return Err(invalid("an action recipe requires exactly one instruction"));
        }
        Ok(program.instructions.remove(0))
    }
    fn for_each_player(
        &mut self,
        players: PlayerSet,
        lower: impl FnOnce(&mut Self, &PlayerSet) -> Result<Instruction>,
    ) -> Result<Instruction> {
        let binding = LoopBinding(self.binding_depth);
        let mut child = self.clone();
        child.entered_from_one = None;
        child.binding_depth = self
            .binding_depth
            .checked_add(1)
            .ok_or_else(|| invalid("player iteration nesting is too deep"))?;
        child.iterated = Some(PlayerRef::Bound(binding.clone()));
        let one = PlayerSet::One(PlayerRef::Bound(binding.clone()));
        let body = match lower(&mut child, &one)? {
            Instruction::Group(program) => program,
            instruction => Program {
                instructions: vec![instruction],
            },
        };
        self.result = child.result;
        self.invalidate_child_bindings(&child);
        self.adopt_loop(&child);
        if Self::one_coin_per_player(&body, &binding) && Self::stable_coin_players(&players) {
            self.coin_players = Some(players.clone());
        }
        // Each run's picks add up, so the loop's choice reads as a set afterward.
        let picks = child.picks[self.picks.len()..].iter().map(|(who, result)| {
            let own = matches!(who, Some(PlayerRef::Bound(b)) if b.0 == binding.0);
            (who.clone().filter(|_| !own), result.clone())
        });
        self.picks.extend(picks.collect::<Vec<_>>());
        self.permanent_choice = child.permanent_choice.or(self.permanent_choice.take());
        self.hand_choice = child.hand_choice.or(self.hand_choice.take());
        self.exile_choice = child.exile_choice.or(self.exile_choice.take());
        self.grave_choice = child.grave_choice.or(self.grave_choice.take());
        self.took = child.took.or(self.took.take());
        Ok(Instruction::ForEachPlayer {
            players,
            binding,
            starting_with: None,
            in_chosen_direction: false,
            body,
        })
    }

    /// A loop's runs add up, so what its body did reads as a set afterward.
    fn adopt_loop(&mut self, child: &Self) {
        self.did.extend(child.did.clone());
        self.looped
            .extend(child.did.values().map(|result| result.0));
        for (action, result) in &child.acted {
            self.acted.insert(*action, result.clone());
        }
        self.created_tokens = child.created_tokens.clone().or(self.created_tokens.take());
        if child.paid_entry_latest {
            self.entered = None;
            self.paid_entry_latest = true;
        } else if child.entered.is_some() {
            self.paid_entry_latest = false;
            self.entered = child.entered.clone();
        }
        if child.exiled.is_some() {
            self.exiled = child.exiled.clone();
            self.exile_found = child.exile_found.clone();
            self.exile_found_single = false;
            self.exiled_permanents = child.exiled_permanents;
        }
    }

    fn for_each_death(
        &mut self,
        objects: ObjectSet,
        actions: &[source::Action],
        actor: &PlayerSet,
    ) -> Result<Instruction> {
        if let [source::Action::ReturnACardFromPlayersGraveyardToBattlefield(cards, owner, flags)] =
            actions
        {
            if let ([source::EnterFlag::EntersUnderOwnersControl], PlayerSet::One(chooser)) =
                (flags.as_slice(), actor)
            {
                let destination = MovementDestination::Battlefield {
                    controller: EntryController::Owner,
                    arrival: BattlefieldArrival::default(),
                };
                // Each run contributes to the loop's one choice result. Move the
                // gathered cards together after the loop has reserved their IDs.
                let selected = ResultId(self.result);
                let gather = self.for_each_object(objects, |context| {
                    let graveyard = context.private_cards(
                        EventZone::Graveyard,
                        PlayerSet::One(context.player(owner)?),
                        context.card_filter(cards)?,
                    );
                    let choice = context.effect(Operation::ChooseObjects {
                        player: chooser.clone(),
                        objects: graveyard,
                        count: Count::AsManyAsCan(Expr::Constant(1)),
                        constraints: vec![
                            SelectionConstraint::Unpicked,
                            SelectionConstraint::CanMoveTo {
                                destination: destination.clone(),
                            },
                        ],
                    });
                    Ok(Program { instructions: vec![choice] })
                })?;
                let move_cards = self.effect(Operation::Move {
                    objects: ObjectSet::Selected(selected),
                    destination,
                    qualifiers: Vec::new(),
                });
                return Ok(Instruction::Group(Program {
                    instructions: vec![gather, move_cards],
                }));
            }
        }
        self.for_each_object(objects, |context| {
            let instructions = actions
                .iter()
                .map(|action| context.action(action, actor))
                .collect::<Result<_>>()?;
            Ok(Program { instructions })
        })
    }

    /// The payment decisions cover all attackers before one effect grants
    /// first strike to the blockers of unpaid attackers (Tidal Flats).
    fn payments_before_blocker_effect(
        &mut self,
        attackers: &ObjectSet,
        actions: &[source::Action],
    ) -> Option<Result<Instruction>> {
        use source::{Action, Condition, Permanent, Permanents, Player};

        let [Action::PlayerMayCost(payer, cost), Action::Unless(Condition::CostWasPaid, fallback)] =
            actions
        else {
            return None;
        };
        let Player::ControllerOfPermanent(attacker) = payer.as_ref() else {
            return None;
        };
        if !matches!(attacker.as_ref(), Permanent::EachablePermanent) {
            return None;
        }
        let [Action::CreateEachPermanentLayerEffectUntil(blockers, changes, duration)] =
            fallback.as_slice()
        else {
            return None;
        };
        let Permanents::And(filters) = blockers.as_ref() else {
            return None;
        };
        let [other, Permanents::IsBlockingAttacker(blocked)] = filters.as_slice() else {
            return None;
        };
        if !matches!(blocked.as_ref(), Permanent::EachablePermanent) {
            return None;
        }
        Some((|| {
            let paid = ResultId(self.result);
            let payments = self.for_each_object(attackers.clone(), |context| {
                let player = context.player(payer)?;
                let cost = context.cost_for(cost, &player)?;
                let payment = context.effect(Operation::PayCost {
                    player,
                    cost,
                    optional: true,
                });
                Ok(Program { instructions: vec![payment] })
            })?;
            let blocker_filter = ObjectFilter::BlockingAny(Box::new(ObjectFilter::InSet(
                Box::new(ObjectSet::Unpaid(paid)),
            )));
            let effect = self.effect(Operation::CreateContinuousEffect {
                source: ObjectRef::Source,
                affected: EffectSubjects::Objects(ObjectSet::Zone {
                    scope: ZoneScope::Shared(EventZone::Battlefield),
                    kind: ObjectKind::Permanent,
                    filter: ObjectFilter::AllOf(vec![self.filter(other)?, blocker_filter]),
                }),
                changes: self.changes(changes)?,
                duration: self.duration(duration)?,
                evaluation: EffectEvaluation::Snapshot,
            });
            Ok(Instruction::Group(Program { instructions: vec![payments, effect] }))
        })())
    }

    /// Run `lower`'s body once per object; earlier bindings stay readable.
    fn for_each_object(
        &mut self,
        objects: ObjectSet,
        lower: impl FnOnce(&mut Self) -> Result<Program>,
    ) -> Result<Instruction> {
        let binding = LoopBinding(self.binding_depth);
        let mut child = self.clone();
        child.entered_from_one = None;
        child.binding_depth = self
            .binding_depth
            .checked_add(1)
            .ok_or_else(|| invalid("object iteration nesting is too deep"))?;
        child.iterated_object = Some(binding.clone());
        let body = lower(&mut child)?;
        self.result = child.result;
        self.invalidate_child_bindings(&child);
        self.adopt_loop(&child);
        Ok(Instruction::ForEachObject {
            objects,
            binding,
            body,
        })
    }

    fn nested_program_recipe(
        &mut self,
        recipe: &crate::pipeline::programs::InstructionRecipe,
        actor: &PlayerSet,
    ) -> Result<Program> {
        let mut child = self.clone();
        child.entered_from_one = None;
        let result = child.bind_program_recipe(recipe, actor)?;
        self.result = child.result;
        self.invalidate_child_bindings(&child);
        // What a "may" chose is still what "those cards" reads after it.
        let picks = child.picks[self.picks.len()..].iter().cloned();
        self.picks.extend(picks.collect::<Vec<_>>());
        Ok(result)
    }
    fn bind_program_recipe(
        &mut self,
        recipe: &crate::pipeline::programs::InstructionRecipe,
        actor: &PlayerSet,
    ) -> Result<Program> {
        use crate::pipeline::programs::{
            ActorInput as A, InstructionRecipe as R, ModeBounds as B, ProgramSource,
        };
        let instruction = match recipe {
            R::Source(ProgramSource::Action(a)) => self.action(a, actor)?,
            R::Source(ProgramSource::Actions(a)) => return self.actions(a),
            R::Effect(effect) => self.acted_by(actor, |context| {
                context.bind_pipeline_recipe(effect.clone(), actor)
            })?,
            R::Sequence(actions) => {
                let outer = self.reads_later;
                let instructions = (|| {
                    let mut instructions = Vec::new();
                    let mut actions_with_index = actions.iter().enumerate().peekable();
                    while let Some((i, a)) = actions_with_index.next() {
                        // Only a branch something later reads joins its results.
                        self.reads_later = outer
                            || matches!(
                                a,
                                R::Conditional { .. }
                                    | R::Source(ProgramSource::Action(
                                        source::Action::ChooseAnAction(..) | source::Action::EachPlayerChoosesAnAction(..)
                                    ))
                            ) && format!("{:?}", &actions[i + 1..]).contains("ThisWay");
                        if let Some((_, next)) = actions_with_index.peek() {
                            if let Some(program) = self.join_token_placements(a, next)? {
                                instructions.push(program);
                                actions_with_index.next();
                                continue;
                            }
                        }
                        let mut instruction = self.program_instruction(a, actor)
                            .map_err(|e| e.at(format!("actions[{i}]")))?;
                        Self::bind_sequence_reference(&instructions, &mut instruction);
                        instructions.push(instruction);
                    }
                    Ok(instructions)
                })();
                self.reads_later = outer;
                return Ok(Program {
                    instructions: instructions?,
                });
            }
            R::Actor { actor: input, body } => {
                let players = match input {
                    A::Inherit => actor.clone(),
                    A::Player(p) => PlayerSet::One(self.player(p)?),
                    A::Batch(p) => self.players(p)?,
                };
                if let (
                    A::Batch(_),
                    R::Source(ProgramSource::Action(source::Action::RevealTopCardOfLibrary)),
                ) = (input, body.as_ref())
                {
                    let reveal = self.effect(Operation::Reveal {
                        objects: ObjectSet::LibraryTops(players),
                    });
                    if let Instruction::Effect { result, .. } = &reveal {
                        self.revealed = Some(ObjectSet::Observed(result.clone()));
                    }
                    return Ok(Program {
                        instructions: vec![reveal],
                    });
                }
                let lower = |context: &mut Self, players: &PlayerSet| match body.as_ref() {
                    crate::pipeline::programs::InstructionRecipe::Sequence(_) => Ok(
                        Instruction::Group(context.bind_program_recipe(body, players)?),
                    ),
                    _ => context.program_instruction(body, players),
                };
                if !matches!(input, A::Batch(_)) {
                    let outer = self.iterated.clone();
                    if let PlayerSet::One(player) = &players {
                        self.iterated = Some(player.clone());
                    }
                    let instruction = lower(self, &players);
                    self.iterated = outer;
                    instruction?
                } else if (matches!(
                    body.as_ref(),
                    R::Effect(crate::pipeline::ExpandedRecipe::PlayerAmount {
                        operation: crate::pipeline::PlayerOperation::Draw,
                        amount: crate::pipeline::Quantity::Source(source::GameNumber::NumCardsShuffledIntoLibraryThisWay),
                    })
                ) || matches!(
                    body.as_ref(),
                    R::Source(ProgramSource::Action(source::Action::DrawNumberCards(number)))
                        if matches!(number.as_ref(), source::GameNumber::NumCardsShuffledIntoLibraryThisWay)
                )) && self.done(Done::Library).is_ok_and(|result| self.looped.contains(&result.0)) {
                    // The preceding shuffle has one receipt per player. Bind
                    // that player before reading the amount, instead of using
                    // one global amount for the whole drawing batch.
                    self.offered = Some(players.clone());
                    self.for_each_player(players, lower)?
                } else {
                    self.offered = Some(players.clone());
                    let before = self.clone();
                    let noted = self.blockers.borrow().len();
                    match lower(self, &players) {
                        Ok(instruction) if batch_actor_instruction(&instruction) => instruction,
                        _ => {
                            *self = before;
                            self.blockers.borrow_mut().truncate(noted);
                            self.for_each_player(players, lower)?
                        }
                    }
                }
            }
            R::Optional { actor: input, body } => {
                let optional = |context: &mut Self, players: &PlayerSet| {
                    let PlayerSet::One(decider) = players else {
                        return Err(invalid("optional choice requires one decider"));
                    };
                    // "For each opponent, you may put ... from that player's
                    // graveyard" (Sepulchral Primordial): under your "may", the
                    // player walked is still that player.
                    let walked = matches!(context.iterated, Some(PlayerRef::Bound(_)))
                        && matches!(decider, PlayerRef::AbilityController);
                    let outer = match walked {
                        true => context.iterated.clone(),
                        false => context.iterated.replace(decider.clone()),
                    };
                    // After an earlier creation "those tokens" could name either.
                    let shadowing = context.created_tokens.is_some();
                    let body = context.nested_program_recipe(body, players);
                    context.iterated = outer;
                    let mut body = body?;
                    context.note_moves(&body);
                    if shadowing {
                        context.created_tokens = None;
                        context.forgotten = true;
                    }
                    context.took = last_effect(&body).or(context.took.take());
                    // A chosen resolving payment already records the may.
                    // Its reflexive trigger observes that choice, including
                    // replacement, and does nothing when payment is declined.
                    if Self::optional_reflexive_payment(&mut body, decider) {
                        return Ok(Instruction::Group(body));
                    }
                    let guard = Self::optional_fixed_exile_guard(&body);
                    let optional = Instruction::Optional {
                        decider: decider.clone(),
                        body,
                    };
                    Ok(match guard {
                        Some(condition) => Instruction::If {
                            condition,
                            then: Program {
                                instructions: vec![optional],
                            },
                            otherwise: Program {
                                instructions: vec![],
                            },
                        },
                        None => optional,
                    })
                };
                match input {
                    A::Inherit => optional(self, actor)?,
                    A::Player(p) => {
                        let players = PlayerSet::One(self.player(p)?);
                        optional(self, &players)?
                    }
                    A::Batch(p) => {
                        let players = self.players(p)?;
                        self.offered = Some(players.clone());
                        self.for_each_player(players, optional)?
                    }
                }
            }
            R::Conditional {
                condition,
                negated,
                then,
                otherwise,
            } => {
                let from_choice = if matches!(condition, crate::pipeline::operands::CheckRecipe::Payment { negated: false })
                    && !negated
                {
                    self.payment.clone().filter(|result| matches!(
                        self.required_effect_outcomes.get(&result.0),
                        Some(RequiredEffectOutcome::Chosen)
                    ))
                } else {
                    None
                };
                let mut condition = self.bind_check_recipe(condition)?;
                if *negated {
                    condition = match condition {
                        Condition::Not(inner) => *inner,
                        other => Condition::Not(Box::new(other)),
                    };
                }
                let guarded = self.conditional(
                    condition,
                    |c| c.bind_program_recipe(then, actor),
                    |c| c.bind_program_recipe(otherwise, actor),
                )?;
                // A permission on the chosen card offers nothing when the
                // mandatory choice had no legal result.
                if let (Some(choice), Instruction::If { then, otherwise, .. }) =
                    (from_choice, &guarded)
                {
                    if otherwise.instructions.is_empty()
                        && Self::permission_only_on_choice(then, &choice)
                    {
                        return Ok(then.clone());
                    }
                }
                guarded
            }
            R::Payment {
                player,
                cost,
                optional,
            } => {
                let payer = if let Some(p) = player {
                    self.player(p)?
                } else {
                    let PlayerSet::One(p) = actor else {
                        return Err(invalid("payment requires one explicit payer"));
                    };
                    p.clone()
                };
                let cost = {
                    let mut context = self.clone();
                    context.payer = Some(payer.clone());
                    context.resolving_payment = true;
                    context.bind_cost_recipe(cost)?
                };
                // Source MustCost also spells compulsory effects whose success is tested later. Keep these
                // as ordinary effects with their actual receipts; PaymentChosen retains its CR 118.12 meaning.
                fn required_effect(body: &Program) -> Option<(&Operation, RequiredEffectOutcome)> {
                    match body.instructions.as_slice() {
                        [Instruction::Group(body)] => required_effect(body),
                        [Instruction::Effect { operation, .. }] => match operation.action() {
                            Operation::Destroy { .. } => {
                                Some((operation, RequiredEffectOutcome::Destroyed))
                            }
                            Operation::Move {
                                destination: MovementDestination::OwnersHand(_),
                                ..
                            } => Some((operation, RequiredEffectOutcome::ReturnedToHand)),
                            _ => None,
                        },
                        _ => None,
                    }
                }
                if let (false, [CostPart::PlayerAction { body, .. }]) =
                    (*optional, cost.parts.as_slice())
                {
                    if let Some((operation, outcome)) = required_effect(body) {
                        let step = self.effect(operation.clone());
                        let Instruction::Effect { result, .. } = &step else {
                            unreachable!()
                        };
                        self.payment = Some(result.clone());
                        self.required_effect_outcomes.insert(result.0, outcome);
                        return Ok(Program {
                            instructions: vec![step],
                        });
                    }
                }
                // The amount chosen while paying {X} is X from here on.
                let chooses_x = cost
                    .parts
                    .iter()
                    .any(|part| matches!(part, CostPart::ManaWithX { x: None, .. }));
                let reveals_top = cost.parts.iter().any(
                    |part| matches!(part, CostPart::Primitive { name, .. } if name == "Cost::RevealTopCardOfLibrary"),
                );
                if reveals_top {
                    self.revealed = Some(self.library_slice(
                        payer.clone(),
                        Expr::Constant(1),
                        SequenceEnd::Top,
                    ));
                }
                // A forced choice among exiled cards has nothing to decline, so
                // it counts as paid and later steps name what it chose.
                if let (false, [CostPart::PlayerAction { body, .. }]) =
                    (*optional, cost.parts.as_slice())
                {
                    if let [Instruction::Effect {
                        operation: choice @ Operation::ChooseObjects { objects, .. },
                        ..
                    }] = body.instructions.as_slice()
                    {
                        if matches!(objects, ObjectSet::Transition { .. }) {
                            let choice = self.effect(choice.clone());
                            if let Instruction::Effect { result, .. } = &choice {
                                self.exile_choice = Some(result.clone());
                                self.payment = Some(result.clone());
                                self.required_effect_outcomes.insert(result.0, RequiredEffectOutcome::Chosen);
                            }
                            return Ok(Program {
                                instructions: vec![choice],
                            });
                        }
                    }
                }
                let payment = self.effect(Operation::PayCost {
                    cost,
                    player: payer,
                    optional: *optional,
                });
                if let (true, Instruction::Effect { result, .. }) = (chooses_x, &payment) {
                    self.value_x = Some(result.clone());
                }
                payment
            }
            R::Targeted { targets, body } => {
                self.targets(targets)?;
                return self.bind_program_recipe(body, actor);
            }
            R::Distributed {
                targets,
                distribution,
                body,
            } => {
                self.distributed_targets(targets, distribution)?;
                return self.bind_program_recipe(body, actor);
            }
            R::Modal {
                bounds,
                modes,
                weights,
            } => {
                if self.modes.is_some() {
                    return Err(invalid("multiple mode declarations in one announcement"));
                }
                let (minimum, maximum, repeat) = match bounds {
                    B::Implied
                    | B::Random
                    | B::Chooser(_)
                    | B::Either(_)
                    | B::UnchosenLastCombat(_) => (Expr::Constant(1), Expr::Constant(1), false),
                    B::ExactlyDifferentTargets(n) | B::MayDifferentTargets(n) => {
                        (Expr::Constant(*n), Expr::Constant(*n), false)
                    }
                    B::Budget(n) => (
                        Expr::Constant(0),
                        self.proposal().pipeline_quantity(n)?,
                        true,
                    ),
                    B::OneOrMoreIf(condition) => (
                        Expr::Constant(1),
                        Expr::Conditional {
                            condition: Box::new(self.proposal().condition(condition)?),
                            then: Box::new(Expr::Constant(modes.len() as i64)),
                            otherwise: Box::new(Expr::Constant(1)),
                        },
                        false,
                    ),
                    B::Exact(n) => (Expr::Constant(*n), Expr::Constant(*n), false),
                    B::All => (
                        Expr::Constant(modes.len() as i64),
                        Expr::Constant(modes.len() as i64),
                        false,
                    ),
                    B::OneOrMore | B::Escalate(_) | B::DifferentTargets => {
                        (Expr::Constant(1), Expr::Constant(modes.len() as i64), false)
                    }
                    B::AnyNumber => (Expr::Constant(0), Expr::Constant(modes.len() as i64), false),
                    B::UpTo(n) => (Expr::Constant(0), Expr::Constant(*n), false),
                    B::UpToSource(n) => (
                        Expr::Constant(0),
                        self.proposal().pipeline_quantity(n)?,
                        false,
                    ),
                    B::UpToRepeatSource(n) => (
                        Expr::Constant(0),
                        self.proposal().pipeline_quantity(n)?,
                        true,
                    ),
                    B::RepeatSource(n) => {
                        let amount = self.proposal().pipeline_quantity(n)?;
                        (amount.clone(), amount, true)
                    }
                    B::Unchosen(_) => (Expr::Constant(1), Expr::Constant(1), false),
                    B::BothIf(condition) => {
                        let count = Expr::Conditional {
                            condition: Box::new(self.proposal().condition(condition)?),
                            then: Box::new(Expr::Constant(2)),
                            otherwise: Box::new(Expr::Constant(1)),
                        };
                        (count.clone(), count, false)
                    },
                    B::OneOrBothIf(condition) => (
                        Expr::Constant(1),
                        Expr::Conditional {
                            condition: Box::new(self.proposal().condition(condition)?),
                            then: Box::new(Expr::Constant(2)),
                            otherwise: Box::new(Expr::Constant(1)),
                        },
                        false,
                    ),
                };
                let modes = modes
                    .iter()
                    .enumerate()
                    .map(|(i, mode)| {
                        let mut context = Context {
                            event: self.event,
                            cast_x: self.cast_x.clone(),
                            result: self.result,
                            acted: self.acted.clone(),
                            singular: self.singular.clone(),
                            did: self.did.clone(),
                            exiled: self.exiled.clone(),
                            exiled_permanents: self.exiled_permanents,
                            entered: self.entered.clone(),
                            created_tokens: self.created_tokens.clone(),
                            rolled: self.rolled.clone(),
                            paid: self
                                .paid
                                .iter()
                                .filter(|(_, binding)| {
                                    !matches!(
                                        binding,
                                        Some(PaidBinding {
                                            payment: PaymentRef::Resolution(_),
                                            ..
                                        })
                                    )
                                })
                                .map(|(k, v)| (*k, v.clone()))
                                .collect(),
                            ..self.fresh()
                        };
                        let body = context
                            .bind_program_recipe(
                                mode,
                                &PlayerSet::One(PlayerRef::AbilityController),
                            )
                            .map_err(|e| e.at(format!("modes[{i}]")))?;
                        Ok(Mode {
                            announcement: Announcement {
                                targets: context.targets,
                                modes: context.modes.map(Box::new),
                            },
                            body,
                            weight: weights.get(i).copied().unwrap_or(1),
                            requires: match (bounds, i) {
                                (B::Either(condition), 0) => {
                                    Some(self.proposal().condition(condition)?)
                                }
                                (B::Either(condition), _) => Some(Condition::Not(Box::new(
                                    self.proposal().condition(condition)?,
                                ))),
                                _ => None,
                            },
                        })
                    })
                    .collect::<Result<_>>()?;
                let unchosen = match bounds {
                    B::Unchosen(true) => Some(ModeHistory::ThisTurn),
                    B::Unchosen(false) => Some(ModeHistory::ThisGame),
                    B::UnchosenLastCombat(player) => {
                        Some(ModeHistory::LastCombat(self.proposal().player(player)?))
                    }
                    _ => None,
                };
                let surcharge = match bounds {
                    B::Escalate(cost) => Some(self.proposal().cost(cost)?),
                    _ => None,
                };
                let mechanism = match bounds {
                    B::Implied | B::Either(_) => ModeMechanism::Implied,
                    B::Chooser(players) => ModeMechanism::Announced {
                        chooser: ModeChooser::OneOf(self.proposal().players(players)?),
                        method: ModePicking::PlayerChoice,
                    },
                    B::Random => ModeMechanism::Announced {
                        chooser: ModeChooser::Controller,
                        method: ModePicking::Random,
                    },
                    _ => ModeMechanism::Announced {
                        chooser: ModeChooser::Controller,
                        method: ModePicking::PlayerChoice,
                    },
                };
                self.modes = Some(ModeSelection {
                    count: ModeCount { minimum, maximum },
                    options: modes,
                    rules: ModeRules {
                        repetition: if repeat { ModeRepetition::MayRepeat } else { ModeRepetition::OnceEach },
                        availability: unchosen.map_or(ModeAvailability::Any, ModeAvailability::Unchosen),
                        surcharge,
                        targets: if matches!(
                            bounds,
                            B::DifferentTargets | B::ExactlyDifferentTargets(_) | B::MayDifferentTargets(_)
                        ) {
                            ModeTargetPolicy::Distinct
                        } else {
                            ModeTargetPolicy::MayShare
                        },
                        acceptance: if matches!(bounds, B::MayDifferentTargets(_)) {
                            ModeAcceptance::MayDecline
                        } else {
                            ModeAcceptance::Required
                        },
                    },
                    mechanism,
                    budget: match bounds {
                        B::Budget(n) => Some(self.proposal().pipeline_quantity(n)?),
                        _ => None,
                    },
                });
                return Ok(Program::empty());
            }
        };
        Ok(Program {
            instructions: vec![instruction],
        })
    }

    fn bind_sequence_reference(previous: &[Instruction], instruction: &mut Instruction) {
        let Instruction::Effect { operation, .. } = instruction else {
            return;
        };
        match (previous, operation) {
            // Two populations were selected for a simultaneous exchange. The
            // second count reads the first selection, and neither selection
            // can be replaced by the player who controls it.
            (
                [.., Instruction::Effect {
                    result: first_pick,
                    operation: Operation::ChooseObjects { count: Count::UpTo(_), .. },
                }, Instruction::Effect {
                    result: second_pick,
                    operation: Operation::ChooseObjects { count: Count::AsManyAsCan(amount), .. },
                }],
                Operation::Exchange { kind: ExchangeKind::Control, first, second, until: None },
            ) if matches!(amount, Expr::CountObjects(objects) if matches!(
                objects.as_ref(),
                ObjectSet::InZone { objects, zone: EventZone::Battlefield }
                    if matches!(objects.as_ref(), ObjectSet::Selected(pick) if pick.0 == first_pick.0)
            )) && matches!(first.as_ref(), Operand::Objects(ObjectSet::Selected(pick)) if pick.0 == second_pick.0)
                && matches!(second.as_ref(), Operand::Player(_)) =>
            {
                **first = Operand::Objects(ObjectSet::Selected(first_pick.clone()));
                **second = Operand::Objects(ObjectSet::Selected(second_pick.clone()));
            }
            // After separating one exiled card, the return refers to the
            // rest of the choice pool even if the chosen card never left exile.
            (
                [.., Instruction::Effect {
                    result: picked,
                    operation: Operation::ChooseObjects {
                        objects: candidates, count: Count::AsManyAsCan(Expr::Constant(1)), ..
                    },
                }, Instruction::Effect {
                    operation: Operation::Move {
                        objects: ObjectSet::InZone { objects: separated, zone: EventZone::Exile },
                        destination: MovementDestination::Library { position: LibraryPosition::Bottom, .. },
                        ..
                    },
                    ..
                }],
                Operation::Move {
                    objects: ObjectSet::InZone { objects, zone: EventZone::Exile },
                    destination: MovementDestination::Battlefield { .. },
                    ..
                },
            ) if matches!(separated.as_ref(), ObjectSet::One(ObjectRef::Result {
                result, phase: ObjectPhase::After, index: 0,
            }) if result.0 == picked.0)
                && serde_json::to_value(candidates).ok() == serde_json::to_value(&**objects).ok() =>
            {
                **objects = ObjectSet::Unselected(picked.clone());
            }
            // A sacrifice from a target group followed by counters on the
            // other members reads the actual sacrifice's pre-move objects.
            (
                [.., Instruction::Effect {
                    result,
                    operation: Operation::Sacrifice {
                        objects: ObjectSet::Targets(sacrificed),
                        choose: Some(Count::AsManyAsCan(Expr::Constant(1))), ..
                    },
                }],
                Operation::PutCounters { placements },
            ) => {
                if let [CounterPlacement {
                    recipients: Recipients::Objects(ObjectSet::Targets(slot)),
                    selection: None, ..
                }] = placements.as_slice() {
                    if slot.0 == sacrificed.0 {
                        placements[0].recipients = Recipients::Objects(ObjectSet::Difference {
                            objects: Box::new(ObjectSet::Targets(slot.clone())),
                            excluding: Box::new(ObjectSet::Transition {
                                result: result.clone(),
                                phase: ObjectPhase::Before,
                            }),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    fn join_token_placements(
        &mut self,
        first: &crate::pipeline::programs::InstructionRecipe,
        second: &crate::pipeline::programs::InstructionRecipe,
    ) -> Result<Option<Instruction>> {
        use crate::pipeline::programs::{ActorInput, InstructionRecipe as R, ProgramSource};
        use source::{Action as A, Players, PutCountersAction as Put};
        let R::Source(ProgramSource::Action(A::EachPlayerCreatesTokens(players, tokens, flags))) = first
        else { return Ok(None); };
        let R::Actor { actor: ActorInput::Batch(counter_players), body } = second
        else { return Ok(None); };
        let R::Source(ProgramSource::Action(A::PutCounters(placements))) = body.as_ref()
        else { return Ok(None); };
        if !matches!((&**players, counter_players), (Players::AnyPlayer, Players::AnyPlayer)) {
            return Ok(None);
        }
        let [placement @ Put::NumberCountersOfTypeOnEachPermanent(_, _, objects)] = placements.as_slice()
        else { return Ok(None); };
        if !matches!(&**objects,
            source::Permanents::TheTokensCreatedByAPlayerThisWay(players)
                if matches!(&**players, Players::SinglePlayer(player) if matches!(&**player, source::Player::EachablePlayer))
        ) {
            return Ok(None);
        }
        let create = A::CreateTokens(tokens.clone(), flags.clone());
        Ok(Some(self.for_each_player(PlayerSet::All, |context, one| {
            let create = context.action(&create, one)?;
            let Instruction::Effect { result, .. } = &create else {
                return Err(invalid("token creation must record its result"));
            };
            let mut placement = context.counter_placement(placement, one)?;
            placement.recipients = Recipients::Objects(ObjectSet::Created(result.clone()));
            let put = context.effect(Operation::PutCounters { placements: vec![placement] });
            Ok(Instruction::Group(Program { instructions: vec![create, put] }))
        })?))
    }

    fn permission_only_on_choice(body: &Program, choice: &ResultId) -> bool {
        let [instruction] = body.instructions.as_slice() else { return false; };
        match instruction {
            Instruction::Group(body) => Self::permission_only_on_choice(body, choice),
            Instruction::Effect {
                operation: Operation::CreateContinuousEffect { changes, .. },
                ..
            } => {
                let [Change::PlayerRule(rule)] = changes.as_slice() else { return false; };
                matches!(rule, PlayerRule::PlayPermission {
                    cards: ObjectSet::One(ObjectRef::Result { result, .. }),
                    ..
                } if result.0 == choice.0)
            }
            _ => false,
        }
    }
}
fn batch_actor_instruction(instruction: &Instruction) -> bool {
    // "Each player chooses, then sacrifices the rest": one sacrifice for them all.
    if let Instruction::Group(program) = instruction {
        return matches!(
            program.instructions.as_slice(),
            [
                Instruction::ForEachPlayer { .. },
                Instruction::Effect {
                    operation: Operation::Sacrifice { .. },
                    ..
                }
            ]
        );
    }
    matches!(
        instruction,
        Instruction::Effect {
            operation: Operation::CreateTokens { .. }
                | Operation::Draw { .. }
                | Operation::Discard { .. }
                | Operation::GainLife { .. }
                | Operation::LoseLife { .. }
                | Operation::Mill { .. }
                | Operation::Scry { .. }
                | Operation::Surveil { .. }
                | Operation::Shuffle { .. }
                | Operation::Sacrifice { .. },
            ..
        }
    )
}

impl Context {
    fn optional_payment_batch(
        &mut self,
        players: &source::Players,
        opportunities: Expr,
        payment: &source::Cost,
        declined: Option<&source::Action>,
    ) -> Result<Instruction> {
        let players = self.players(players)?;
        let binding = LoopBinding(self.binding_depth);
        let payer = PlayerRef::Bound(binding.clone());
        let mut child = self.clone();
        child.binding_depth = self
            .binding_depth
            .checked_add(1)
            .ok_or_else(|| invalid("player payment nesting is too deep"))?;
        child.iterated = Some(payer.clone());
        let cost = child.cost_for(payment, &payer)?;
        let declined = if let Some(action) = declined {
            let Instruction::Effect { operation, .. } =
                child.action(action, &PlayerSet::One(payer))?
            else {
                return Err(invalid("a declined offer requires one effect"));
            };
            Some(Box::new(operation))
        } else {
            None
        };
        Ok(self.effect(Operation::BatchOptionalPayments {
            players,
            opportunities,
            binding,
            cost,
            declined,
        }))
    }

    fn multiplayer_payment_then(&mut self, actions: &[source::Action]) -> Option<Result<Program>> {
        use source::{Action, Condition, Cost, Players};
        let [Action::AnyPlayerMayCost(players, cost), after @ Action::If(Condition::CostWasPaid, _)] =
            actions
        else {
            return None;
        };
        match (players.as_ref(), cost.as_ref()) {
            (Players::Opponent, Cost::SacrificeAPermanent(filter))
                if matches!(
                    filter.as_ref(),
                    source::Permanents::IsCardtype(source::CardType::Creature)
                ) => {}
            (Players::Opponent, Cost::HavePermanentDealDamage(..)) => {}
            (Players::AnyPlayer, Cost::Or(options))
                if matches!(
                    options.as_slice(),
                    [
                        Cost::SacrificeNumberPermanents(..),
                        Cost::HavePermanentDealDamage(..)
                    ]
                ) => {}
            _ => return None,
        }
        Some((|| {
            let payment = self.optional_payment_batch(players, Expr::Constant(1), cost, None)?;
            let after = self.action(after, &PlayerSet::One(PlayerRef::AbilityController))?;
            Ok(Program {
                instructions: vec![payment, after],
            })
        })())
    }

    fn repeated_optional_payments(
        &mut self,
        count: &source::GameNumber,
        actions: &[source::Action],
    ) -> Option<Result<Instruction>> {
        use source::{Action, Condition, Player};
        let [Action::ActionForEachPlayer(players, steps)] = actions else {
            return None;
        };
        let [Action::PlayerMayCost(payer, cost), Action::Unless(Condition::CostWasPaid, declined)] =
            steps.as_slice()
        else {
            return None;
        };
        let [Action::PlayerAction(player, action)] = declined.as_slice() else {
            return None;
        };
        if !matches!(
            (payer.as_ref(), player.as_ref()),
            (Player::EachablePlayer, Player::EachablePlayer)
        ) {
            return None;
        }
        Some((|| {
            self.optional_payment_batch(players, self.number(count)?, cost, Some(action))
        })())
    }

    fn destroyed_land_payments(
        &mut self,
        destroyed: &ObjectSet,
        actions: &[source::Action],
    ) -> Option<Result<Instruction>> {
        use source::{Action, Condition, DamageRecipient, Permanent, Player, Spell};
        let [Action::If(Condition::PermanentPassesFilter(object, filter), steps)] = actions else {
            return None;
        };
        if !matches!(object.as_ref(), Permanent::EachablePermanent) {
            return None;
        }
        let [Action::PlayerMayCost(payer, cost), Action::Unless(Condition::CostWasPaid, declined)] =
            steps.as_slice()
        else {
            return None;
        };
        let [Action::SpellDealsDamage(spell, damage, recipient)] = declined.as_slice() else {
            return None;
        };
        let (Player::ControllerOfPermanent(paid_by), DamageRecipient::Player(damaged)) =
            (payer.as_ref(), recipient.as_ref())
        else {
            return None;
        };
        let Player::ControllerOfPermanent(damaged) = damaged.as_ref() else {
            return None;
        };
        if !matches!(
            (paid_by.as_ref(), damaged.as_ref(), spell.as_ref()),
            (
                Permanent::EachablePermanent,
                Permanent::EachablePermanent,
                Spell::ThisSpell
            )
        ) {
            return None;
        }
        Some((|| {
            let objects = ObjectSet::Matching {
                objects: Box::new(destroyed.clone()),
                filter: self.filter(filter)?,
            };
            let receipt = ResultId(self.result);
            let payment = self.effect(Operation::AllocateObjectPayments {
                players: PlayerSet::All,
                objects,
                cost: self.cost_for(cost, &PlayerRef::Acting)?,
                controllers_only: true,
            });
            let damage = self.number(damage)?;
            let deal = self.for_each_player(PlayerSet::All, |context, each| {
                let by_player = ObjectSet::Matching {
                    objects: Box::new(ObjectSet::Unpaid(receipt)),
                    filter: ObjectFilter::ControlledBy(each.clone()),
                };
                Ok(context.effect(Operation::DealDamage {
                    source: ObjectRef::Source,
                    recipients: Recipients::Players(each.clone()),
                    amount: Expr::Multiply(
                        Box::new(damage),
                        Box::new(Expr::CountObjects(Box::new(by_player))),
                    ),
                    rider: None,
                    additional: vec![],
                    preventable: true,
                }))
            })?;
            Ok(Instruction::Group(Program {
                instructions: vec![payment, deal],
            }))
        })())
    }
}
