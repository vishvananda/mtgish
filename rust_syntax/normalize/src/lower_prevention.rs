/// One side of a would-be damage event. Every source form spells this pair in
/// its variant name, so the arms below only sort operands by type.
enum DamageFrom<'a> {
    Anything,
    Permanents(&'a source::Permanents),
    Permanent(&'a source::Permanent),
    Sources(&'a source::DamageSources),
    Source(&'a source::SingleDamageSource),
    Spells(&'a source::Spells),
    Spell(&'a source::Spell),
    Planes(&'a source::Planes),
}
enum DamageTo<'a> {
    Anything,
    List(&'a source::DamageRecipientsList),
    One(&'a source::SingleDamageRecipient),
}

fn damage_characteristic_filter(filter: &ObjectFilter) -> bool {
    match filter {
        ObjectFilter::CardType(_) | ObjectFilter::Subtype(_) => true,
        ObjectFilter::AllOf(filters) => filters.iter().any(damage_characteristic_filter),
        ObjectFilter::AnyOf(filters) => filters.iter().all(damage_characteristic_filter),
        ObjectFilter::Not(filter) => damage_characteristic_filter(filter),
        _ => false,
    }
}

impl Context {
    fn chosen_damage_filter(&self, source: &source::SingleDamageSource) -> Result<ObjectFilter> {
        match source {
            source::SingleDamageSource::TheChosenDamageSource => {
                Ok(ObjectFilter::SameObject(ObjectRef::Result {
                    result: self.chosen_damage_source.clone()
                        .ok_or_else(|| invalid("no damage source was chosen in this scope"))?,
                    phase: ObjectPhase::Before,
                    index: 0,
                }))
            }
            source::SingleDamageSource::CheckedDamageSource(source, filter) => {
                Ok(ObjectFilter::AllOf(vec![
                    self.chosen_damage_filter(source)?,
                    self.damage_sources(filter)?,
                ]))
            }
        }
    }

    fn damage_shape(
        &self,
        from: DamageFrom<'_>,
        to: DamageTo<'_>,
        kind: DamageKind,
    ) -> Result<DamageEvent> {
        // The prevented recipient is the event's subject, as for "that creature".
        let (source_kind, sources) = match from {
            DamageFrom::Anything => (ObjectKind::Any, ObjectFilter::Any),
            DamageFrom::Permanents(p) => {
                let filter = self.filter(p)?;
                // A characteristic condition applies to the damage source's
                // event information, including sources outside the battlefield.
                let kind = if !matches!(kind, DamageKind::Combat) && damage_characteristic_filter(&filter) {
                    ObjectKind::Any
                } else {
                    ObjectKind::Permanent
                };
                (kind, filter)
            }
            DamageFrom::Permanent(p) => (
                ObjectKind::Permanent,
                ObjectFilter::SameObject(self.object(p)?),
            ),
            DamageFrom::Sources(s) => (ObjectKind::Any, self.damage_sources(s)?),
            DamageFrom::Source(source) => (ObjectKind::Any, self.chosen_damage_filter(source)?),
            DamageFrom::Spells(s) => (ObjectKind::Spell, self.spell_filter(s)?),
            DamageFrom::Spell(s) => (ObjectKind::Spell, ObjectFilter::SameObject(self.spell(s)?)),
            DamageFrom::Planes(source::Planes::SinglePlane(_)) => {
                (ObjectKind::Card, ObjectFilter::SameObject(ObjectRef::Source))
            }
            DamageFrom::Planes(source::Planes::IsNamed(name)) => (
                ObjectKind::Card,
                self.card_filter(&source::Cards::IsNamed(name.clone()))?,
            ),
        };
        let recipients = match to {
            DamageTo::Anything => DamageRecipients::Any,
            DamageTo::List(source::DamageRecipientsList::APermanent(p)) => {
                DamageRecipients::Objects(self.filter(p)?)
            }
            DamageTo::List(source::DamageRecipientsList::APlayer(p)) => {
                DamageRecipients::Players(self.players(p)?)
            }
            DamageTo::List(source::DamageRecipientsList::APlayerOrAPermanent(players, objects)) => {
                DamageRecipients::ObjectsAndPlayers {
                    objects: self.filter(objects)?,
                    players: self.players(players)?,
                }
            }
            DamageTo::One(one) => self.single_recipient(one)?,
        };
        Ok(DamageEvent {
            source_kind,
            sources,
            recipients,
            kind,
            grouping: DamageGrouping::SourceRecipient,
            subject: DamageSubject::Recipient,
        })
    }

    fn numbered_damage_target(&self, position: usize) -> Result<(TargetSlot, u16)> {
        let kind = TargetKind::DamageRecipient;
        let ordinal = self.slot_of_arity(&kind, false, position);
        if let Ok(slot) = self.target(kind.clone(), ordinal, 0) {
            return Ok((slot, 0));
        }
        let element = position as u16;
        let ordinal = self.slot_of_arity(&kind, true, 0);
        Ok((self.target(kind, ordinal, element)?, element))
    }

    fn single_recipient(&self, value: &source::SingleDamageRecipient) -> Result<DamageRecipients> {
        use source::SingleDamageRecipient as S;
        let any_target = |index: u16| -> Result<DamageRecipients> {
            Ok(DamageRecipients::Target {
                slot: self.target(TargetKind::DamageRecipient, 0, index)?,
                index,
            })
        };
        match value {
            S::Player(p) => Ok(DamageRecipients::Players(PlayerSet::One(self.player(p)?))),
            S::Permanent(p) => Ok(DamageRecipients::Objects(ObjectFilter::SameObject(
                self.object(p)?,
            ))),
            S::Ref_AnyTarget | S::Ref_AnyTargets_1 | S::Ref_TargetPlayerOrPermanent => {
                any_target(0)
            }
            S::Ref_TargetPlayerOrPermanent1 | S::Ref_TargetPlayerOrPermanent2 => {
                let position = usize::from(matches!(value, S::Ref_TargetPlayerOrPermanent2));
                let (slot, index) = self.numbered_damage_target(position)?;
                Ok(DamageRecipients::Target { slot, index })
            }
            S::Ref_AnyTargets_2 => any_target(1),
            S::DistributedAnyTarget => Err(unsupported(value)),
        }
    }

    fn prevented_event(&self, value: &source::EventPreventDamage) -> Result<ReplacementEvent> {
        use source::EventPreventDamage as S;
        use DamageFrom as F;
        use DamageTo as T;
        if let S::ASpellOrAbilityWouldCauseASourceToDealDamageToRecipient(..) = value {
            let (name, operands) = self
                .primitive("EventPreventDamage", value)
                .ok_or_else(|| unsupported(value))?;
            return Ok(crate::semantics::reduce_replacement(name, operands));
        }
        if let S::Or(items) = value {
            return Ok(ReplacementEvent::Either(
                items
                    .iter()
                    .map(|item| self.prevented_event(item))
                    .collect::<Result<_>>()?,
            ));
        }
        if let S::EachDamageWouldBeDealtToRecipient(to) = value {
            let shape = self.damage_shape(F::Anything, T::One(to), DamageKind::Any)?;
            return Ok(ReplacementEvent::EachPoint(Box::new(
                ReplacementEvent::Damage(shape),
            )));
        }
        if let S::AnAmountOfDamageWouldBeDealtByASourceToRecipient(comparison, from, to) = value {
            let shape = self.damage_shape(F::Sources(from), T::One(to), DamageKind::Any)?;
            return self.measured(ReplacementEvent::Damage(shape), comparison);
        }
        let kind = match value {
            S::CombatDamageWouldBeDealt
            | S::CombatDamageWouldBeDealtByACreature(..)
            | S::CombatDamageWouldBeDealtByACreatureToASetOfRecipients(..)
            | S::CombatDamageWouldBeDealtByACreatureToARecipient(..)
            | S::CombatDamageWouldBeDealtByACreatureToRecipient(..)
            | S::CombatDamageWouldBeDealtByCreature(..)
            | S::CombatDamageWouldBeDealtByCreatureToARecipient(..)
            | S::CombatDamageWouldBeDealtToARecipient(..)
            | S::CombatDamageWouldBeDealtToRecipient(..) => DamageKind::Combat,
            S::NoncombatDamageWouldBeDealtToARecipient(..)
            | S::NoncombatDamageWouldBeDealtToRecipient(..) => DamageKind::Noncombat,
            _ => DamageKind::Any,
        };
        let (from, to) = match value {
            S::CombatDamageWouldBeDealt => (F::Anything, T::Anything),
            S::CombatDamageWouldBeDealtByACreature(p) | S::DamageWouldBeDealtByAPermanent(p) => {
                (F::Permanents(p), T::Anything)
            }
            S::CombatDamageWouldBeDealtByACreatureToARecipient(p, r)
            | S::CombatDamageWouldBeDealtByACreatureToASetOfRecipients(p, r)
            | S::DamageWouldBeDealtByAPermanentToARecipient(p, r) => {
                (F::Permanents(p), T::List(r))
            }
            S::CombatDamageWouldBeDealtByACreatureToRecipient(p, r)
            | S::DamageWouldBeDealtByAPermanentToRecipient(p, r) => (F::Permanents(p), T::One(r)),
            S::CombatDamageWouldBeDealtByCreature(p) | S::DamageWouldBeDealtByPermanent(p) => {
                (F::Permanent(p), T::Anything)
            }
            S::CombatDamageWouldBeDealtByCreatureToARecipient(p, r)
            | S::DamageWouldBeDealtByPermanentToARecipient(p, r) => (F::Permanent(p), T::List(r)),
            S::DamageWouldBeDealtByPermanentToRecipient(p, r) => (F::Permanent(p), T::One(r)),
            S::DamageWouldBeDealtByAPlaneToARecipient(p, r) => (F::Planes(p), T::List(r)),
            S::DamageWouldBeDealtByASource(s) => (F::Sources(s), T::Anything),
            S::DamageWouldBeDealtByASourceToARecipient(s, r) => (F::Sources(s), T::List(r)),
            S::DamageWouldBeDealtByASourceToRecipient(s, r) => (F::Sources(s), T::One(r)),
            S::DamageWouldBeDealtByASpell(s) => (F::Spells(s), T::Anything),
            S::DamageWouldBeDealtByASpellToARecipient(s, r) => (F::Spells(s), T::List(r)),
            S::DamageWouldBeDealtByASpellToRecipient(s, r) => (F::Spells(s), T::One(r)),
            S::DamageWouldBeDealtBySpell(s) => (F::Spell(s), T::Anything),
            S::DamageWouldBeDealtBySource(s) => (F::Source(s), T::Anything),
            S::DamageWouldBeDealtBySourceToRecipient(s, r) => (F::Source(s), T::One(r)),
            S::CombatDamageWouldBeDealtToARecipient(r)
            | S::DamageWouldBeDealtToARecipient(r)
            | S::NoncombatDamageWouldBeDealtToARecipient(r) => (F::Anything, T::List(r)),
            S::CombatDamageWouldBeDealtToRecipient(r)
            | S::DamageWouldBeDealtToRecipient(r)
            | S::NoncombatDamageWouldBeDealtToRecipient(r) => (F::Anything, T::One(r)),
            _ => return Err(unsupported(value)),
        };
        self.damage_shape(from, to, kind).map(ReplacementEvent::Damage)
    }

    fn measured(
        &self,
        event: ReplacementEvent,
        comparison: &source::Comparison,
    ) -> Result<ReplacementEvent> {
        let (comparison, amount) = self.comparison(comparison)?;
        Ok(ReplacementEvent::Measured {
            event: Box::new(event),
            comparison,
            amount,
        })
    }

    fn each_recipient(&self, value: &source::MultipleDamageRecipients) -> Result<DamageRecipients> {
        use source::DamageRecipients as R;
        let items = match value {
            source::MultipleDamageRecipients::EachPermanent(objects) => {
                return Ok(DamageRecipients::Objects(self.filter(objects)?))
            }
            source::MultipleDamageRecipients::MultipleRecipients(items) => items,
        };
        let (mut objects, mut players) = (Vec::new(), Vec::new());
        for item in items {
            match item {
                R::EachPermanent(p) => objects.push(self.filter(p)?),
                R::Permanent(p) => objects.push(ObjectFilter::SameObject(self.object(p)?)),
                R::EachPlayer(p) => players.push(self.players(p)?),
                R::Ref_AnyTarget => return Err(unsupported(item)),
            }
        }
        let any = ObjectFilter::AnyOf(objects.clone());
        let each = PlayerSet::Union(players.clone());
        Ok(match (objects.is_empty(), players.is_empty()) {
            (false, true) => DamageRecipients::Objects(any),
            (true, false) => DamageRecipients::Players(each),
            _ => DamageRecipients::ObjectsAndPlayers {
                objects: any,
                players: each,
            },
        })
    }

    /// Each target's share of a divided prevention shield.
    fn distributed_prevention(&self) -> Result<(DamageRecipients, Expr)> {
        let (_, share) = self.distribution()?;
        let Expr::DistributedShare(slot) = &share else {
            return Err(invalid("a distribution reads one slot's shares"));
        };
        Ok((DamageRecipients::Targets(slot.clone()), share.clone()))
    }

    fn future_prevention(
        &self,
        value: &source::FutureEventPreventDamage,
    ) -> Result<(ReplacementEvent, ReplacementLimit)> {
        use source::FutureEventPreventDamage as S;
        use DamageFrom as F;
        use DamageTo as T;
        let each = match value {
            S::NextDistributedDamageThisTurn => Some(self.distributed_prevention()?),
            S::NextAmountOfDamageThatWouldBeDealtThisTurnToRecipient(n, r)
                if matches!(**n, source::GameNumber::DistributedNumber)
                    && matches!(**r, source::SingleDamageRecipient::DistributedAnyTarget) =>
            {
                Some(self.distributed_prevention()?)
            }
            S::NextAmountOfDamageThatWouldBeDealtThisTurnToEachRecipient(n, recipients) => {
                Some((self.each_recipient(recipients)?, self.number(n)?))
            }
            _ => None,
        };
        if let Some((recipients, amount)) = each {
            let shape = self.damage_shape(F::Anything, T::Anything, DamageKind::Any)?;
            let shape = DamageEvent { recipients, ..shape };
            return Ok((
                ReplacementEvent::Damage(shape),
                ReplacementLimit::DamageToEach(amount),
            ));
        }
        let limit = match value {
            S::NextAmountOfDamageThatWouldBeDealtThisTurnByPermanent(n, ..)
            | S::NextAmountOfDamageThatWouldBeDealtThisTurnBySourceToARecipient(n, ..)
            | S::NextAmountOfDamageThatWouldBeDealtThisTurnBySourceToRecipient(n, ..)
            | S::NextAmountOfDamageThatWouldBeDealtThisTurnBySpellToRecipient(n, ..)
            | S::NextAmountOfDamageThatWouldBeDealtThisTurnToARecipient(n, ..)
            | S::NextAmountOfCombatDamageThatWouldBeDealtThisTurnToRecipient(n, ..)
            | S::NextAmountOfDamageThatWouldBeDealtThisTurnToRecipient(n, ..) => {
                ReplacementLimit::TotalDamage(self.number(n)?)
            }
            _ => ReplacementLimit::NextOccurrence,
        };
        let kind = match value {
            S::NextTimeCombatDamageWouldBeDealtThisTurnByCreature(..)
            | S::NextAmountOfCombatDamageThatWouldBeDealtThisTurnToRecipient(..)
            | S::NextTimeCombatDamageWouldBeDealtThisTurnByCreatureToRecipient(..)
            | S::NextTimeCombatDamageWouldBeDealtThisTurnByCreatureToAnyNumberOfRecipients(..)
            | S::NextTimeCombatDamageWouldBeDealtThisCombatByCreatureToAnyNumberOfRecipients(..) => {
                DamageKind::Combat
            }
            _ => DamageKind::Any,
        };
        let (from, to) = match value {
            S::NextAmountOfDamageThatWouldBeDealtThisTurnByPermanent(_, p)
            | S::NextTimeCombatDamageWouldBeDealtThisTurnByCreature(p)
            | S::NextTimeDamageWouldBeDealtThisTurnByPermanent(p) => (F::Permanent(p), T::Anything),
            S::NextTimeCombatDamageWouldBeDealtThisTurnByCreatureToRecipient(p, r)
            | S::NextTimeDamageWouldBeDealtThisTurnByPermanentToRecipient(p, r) => {
                (F::Permanent(p), T::One(r))
            }
            S::NextTimeCombatDamageWouldBeDealtThisTurnByCreatureToAnyNumberOfRecipients(p, r)
            | S::NextTimeCombatDamageWouldBeDealtThisCombatByCreatureToAnyNumberOfRecipients(p, r) => {
                (F::Permanent(p), T::List(r))
            }
            S::NextTimeDamageWouldBeDealtThisTurnByAPermanentToRecipient(p, r) => {
                (F::Permanents(p), T::One(r))
            }
            S::NextAmountOfDamageThatWouldBeDealtThisTurnBySourceToARecipient(_, s, r)
            | S::NextTimeDamageWouldBeDealtThisTurnBySourceToARecipient(s, r) => {
                (F::Source(s), T::List(r))
            }
            S::NextAmountOfDamageThatWouldBeDealtThisTurnBySourceToRecipient(_, s, r)
            | S::NextTimeDamageWouldBeDealtThisTurnBySourceToRecipient(s, r) => {
                (F::Source(s), T::One(r))
            }
            S::NextTimeDamageWouldBeDealtThisTurnBySource(s) => (F::Source(s), T::Anything),
            S::NextAmountOfDamageThatWouldBeDealtThisTurnBySpellToRecipient(_, s, r) => {
                (F::Spell(s), T::One(r))
            }
            S::NextAmountOfDamageThatWouldBeDealtThisTurnToARecipient(_, r) => {
                (F::Anything, T::List(r))
            }
            S::NextAmountOfDamageThatWouldBeDealtThisTurnToRecipient(_, r)
            | S::NextAmountOfCombatDamageThatWouldBeDealtThisTurnToRecipient(_, r)
            | S::NextTimeDamageWouldBeDealtThisTurnToRecipient(r) => (F::Anything, T::One(r)),
            _ => return Err(unsupported(value)),
        };
        Ok((
            ReplacementEvent::Damage(self.damage_shape(from, to, kind)?),
            limit,
        ))
    }

    fn prevention_actions(&mut self, values: &[source::ActionPreventDamage]) -> Result<Program> {
        let mut instructions = Vec::new();
        for (i, value) in values.iter().enumerate() {
            instructions.push(
                self.prevention_action(value)
                    .map_err(|e| e.at(format!("prevention[{i}]")))?,
            );
        }
        Ok(Program { instructions })
    }

    fn prevention_action(&mut self, value: &source::ActionPreventDamage) -> Result<Instruction> {
        use source::ActionPreventDamage as S;
        let change = match value {
            S::CreateValueX(_) | S::RemoveCounters(_) | S::PutCounters(_) => {
                let mut inspected = crate::inspect::value(value)
                    .map_err(|_| invalid("prevention action does not serialize"))?;
                retag(&mut inspected, &|name: &str| match name {
                    "ActionPreventDamage" => Some("Action"),
                    "ActionPreventDamagePutCounters" => Some("PutCountersAction"),
                    "ActionPreventDamageRemoveCounters" => Some("RemoveCountersAction"),
                    _ => None,
                });
                let action: source::Action = crate::pipeline::source_tree::decode(&inspected)
                    .map_err(|_| unsupported(value))?;
                return self.action(&action, &PlayerSet::One(PlayerRef::AbilityController));
            }
            S::PreventThatDamage => EventChange::PreventDamage(DamagePrevention::All),
            S::PreventSomeOfThatDamage(n) => EventChange::PreventDamage(DamagePrevention::UpTo(self.number(n)?)),
            S::PreventAllButSomeOfThatDamage(n) => {
                EventChange::PreventDamage(DamagePrevention::AllBut(self.number(n)?))
            }
            S::If(condition, then) | S::Unless(condition, then) => {
                let mut condition = self.condition(condition)?;
                if matches!(value, S::Unless(..)) {
                    condition = Condition::Not(Box::new(condition));
                }
                return self.conditional(
                    condition,
                    |c| c.prevention_actions(then),
                    |_| Ok(Program::empty()),
                );
            }
            S::IfElse(condition, then, otherwise) => {
                let condition = self.condition(condition)?;
                return self.conditional(
                    condition,
                    |c| c.prevention_actions(then),
                    |c| c.prevention_actions(otherwise),
                );
            }
            S::MayAction(action) => {
                let body = self.prevention_actions(std::slice::from_ref(action.as_ref()))?;
                return Ok(Instruction::Optional {
                    decider: self.player(&source::Player::You)?,
                    body,
                });
            }
            S::MayActions(actions) => {
                let body = self.prevention_actions(actions)?;
                return Ok(Instruction::Optional {
                    decider: self.player(&source::Player::You)?,
                    body,
                });
            }
            S::Reflexive_PreventThatDamage_WhenDamageIsPreventedThisWay(actions) => {
                return self.prevented_reflexive(None, actions)
            }
            S::Reflexive_PreventThatDamage_WhenDamageFromASourceIsPreventedThisWay(s, actions) => {
                let sources = self.damage_sources(s)?;
                return self.prevented_reflexive(Some(sources), actions);
            }
            S::Reflexive_PreventThatDamage_WhenDamageFromAPermanentSourceIsPreventedThisWay(
                p,
                actions,
            ) => {
                let sources = self.filter(p)?;
                let outer = self.state_subject.replace(ObjectRef::Damage(DamageSubject::Source));
                let result = self.prevented_reflexive(Some(sources), actions);
                self.state_subject = outer;
                return result;
            }
            S::Reflexive_RemoveCounters_WhenOneOrMoreAreRemovedThisWay(removals, actions) => {
                let actor = PlayerSet::One(self.player(&source::Player::You)?);
                let base = self.action(&source::Action::RemoveCounters(removals.clone()), &actor)?;
                return self.reflexive_after(vec![base], None, actions);
            }
            S::PermanentDealsDamage(p, n, r) => {
                return Ok(self.effect(Operation::DealDamage {
                    source: self.object(p)?,
                    recipients: self.recipients(r)?,
                    amount: self.number(n)?,
                    rider: None,
                    additional: vec![],
                    preventable: true,
                }))
            }
            S::SpellDealsDamage(s, n, r) | S::HaveSpellDealDamage(s, n, r) => {
                return Ok(self.effect(Operation::DealDamage {
                    source: self.spell(s)?,
                    recipients: self.recipients(r)?,
                    amount: self.number(n)?,
                    rider: None,
                    additional: vec![],
                    preventable: true,
                }))
            }
            S::GainLife(n) => {
                return Ok(self.effect(Operation::GainLife {
                    players: PlayerSet::One(self.player(&source::Player::You)?),
                    amount: self.number(n)?,
                }))
            }
            S::DrawNumberCards(n) => {
                return Ok(self.effect(Operation::Draw {
                    players: PlayerSet::One(self.player(&source::Player::You)?),
                    amount: self.number(n)?,
                }))
            }
            _ => {
                let action: source::Action = as_family(value, "Action")
                    .or_else(|| {
                        cast(
                            value,
                            &[
                                ("ActionPreventDamage", "Action"),
                                ("ActionPreventDamageCost", "Cost"),
                                ("ExilableCost", "Exilable"),
                                ("ReplacementActionWouldDealDamage", "Action"),
                            ],
                        )
                    })
                    .ok_or_else(|| unsupported(value))?;
                let actor = PlayerSet::One(self.player(&source::Player::You)?);
                return self.action(&action, &actor);
            }
        };
        Ok(self.effect(Operation::ModifyEvent { change }))
    }

    /// "Prevent that damage. When damage is prevented this way, ...".
    fn prevented_reflexive(
        &mut self,
        sources: Option<ObjectFilter>,
        actions: &source::Actions,
    ) -> Result<Instruction> {
        let prevent = self.effect(Operation::ModifyEvent {
            change: EventChange::PreventDamage(DamagePrevention::All),
        });
        let condition = sources.map(|s| self.prevented_from(s)).transpose()?;
        self.reflexive_after(vec![prevent], condition, actions)
    }

    fn prevention_body(
        &mut self,
        event: &ReplacementEvent,
        actions: &[source::ActionPreventDamage],
    ) -> Result<Program> {
        let mut child = self.clone();
        child.event = crate::semantics::replacement_bindings(event);
        child.ambiguous_damage_permanent = false;
        child.damage_permanent_recipient = false;
        child.state_subject = None;
        let body = child.prevention_actions(actions)?;
        self.result = child.result;
        Ok(body)
    }
}
