/// A replacement body spells ordinary actions in its own enums, one family per
/// event. Mapping those enums back lets one action path serve every family.
fn ordinary_enum(name: &str) -> Option<&'static str> {
    let family = name.strip_prefix("ReplacementAction")?;
    Some(if family.ends_with("RemoveCounters") {
        "RemoveCountersAction"
    } else if family.ends_with("PutCounters") && family != "WouldPutCounters" {
        "PutCountersAction"
    } else if family.ends_with("LookAtTheTopNumberCardsOfLibraryAction") {
        "LookAtTopOfLibraryAction"
    } else if family.ends_with("Cost") {
        "Cost"
    } else {
        "Action"
    })
}

fn retag(value: &mut serde_json::Value, rename: &impl Fn(&str) -> Option<&'static str>) {
    match value {
        serde_json::Value::Array(items) => items.iter_mut().for_each(|v| retag(v, rename)),
        serde_json::Value::Object(fields) => {
            if let Some(name) = fields.get("enum").and_then(|n| n.as_str()).and_then(rename) {
                fields.insert("enum".into(), name.into());
            }
            fields.values_mut().for_each(|v| retag(v, rename));
        }
        _ => {}
    }
}

/// Forms that say what becomes of the event, so a body using one is explicit.
/// A regeneration shield belongs here because it applies to the event itself.
const EVENT_FORMS: &[&str] = &[
    "SkipThisTurn",
    "SkipThisDrawStep",
    "EntersTapped",
    "EntersWithACounter",
    "EntersUnderPlayersControl",
    "ShuffleItIntoLibraryInstead",
    "RevealItAndShuffleItIntoLibraryInstead",
    "ContinueDealingDamage",
    "CancelThatDamage",
    "SkipThatDraw",
    "SkipTurn",
    "CancelDestroy",
    "GainNoLifeInstead",
    "DealDamageInstead",
    "PutNewAmount",
    "WouldProduceMana_ProduceMultiple",
    "WouldProduceMana_AddMana",
    "WouldProduceMana_ReplaceType",
    "WouldProduceMana_ReplaceColorWithTheChosenColor",
    "WouldProduceMana_ReplaceColor",
    "WouldProduceMana_ReplaceTypeChoice",
    "EntersWithLayerEffect",
    "EntersWithLayerEffectOfChoice",
    "RollThatManyPlusOneAndIgnoreLowestInstead",
    "RollThatManyPlusOneAndPlayerChoosesOneToIgnore",
    "RollThatManyAndMayExchangeOneWithPermanentsBasePowerOrBaseToughness",
    "CreateTokensInstead",
    "DealToPlayerInstead",
    "DealToCreatureOrPlaneswalkerInstead",
    "DealToAnyTargetInstead",
    "DealToPlayerOrPermanentInstead",
    "ExileItInstead",
    "ExileSpell",
    "CreateTokensUnderPlayersControlInstead",
    "DealSomeDamageToRecipientInstead",
    "PutItInOwnersHandInstead",
    "PutIntoGraveyardInstead",
    "PutItOntoTheBattlefieldInstead",
    "PutItOnTopOfOwnersLibraryInstead",
    "DiscardItToTopOfLibraryInstead",
    "PutItOnBottomOfOwnersLibraryInstead",
    "ExileItWithACounterInstead",
    "ExileItWithNumberCountersInstead",
    "RegeneratePermanent",
];

fn names_event_change(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Array(items) => items.iter().any(names_event_change),
        serde_json::Value::Object(fields) => {
            fields
                .get("variant")
                .and_then(|v| v.as_str())
                .is_some_and(|v| EVENT_FORMS.contains(&v))
                || fields.values().any(names_event_change)
        }
        _ => false,
    }
}

/// A step that only decides whether or by whom its own inner list happens.
fn only_wraps(step: &serde_json::Value) -> bool {
    match step["variant"].as_str().unwrap_or_default() {
        "If" | "Unless" | "IfElse" | "MayAction" | "MayActions" => true,
        "PlayerAction" => only_wraps(&step["args"][1]),
        _ => false,
    }
}

fn unsupported_step(step: &serde_json::Value) -> Diagnostic {
    Diagnostic {
        path: String::new(),
        source_type: step["enum"].as_str().unwrap_or("value").into(),
        form: step["variant"].as_str().unwrap_or("value").into(),
        message: "semantic lowering has not been implemented for this form".into(),
    }
}

fn decode_step<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> Result<T> {
    crate::pipeline::source_tree::decode(value).map_err(|_| unsupported_step(value))
}

/// The same form under the enum another family uses for it.
fn as_family<T: serde::de::DeserializeOwned>(
    value: &(impl Serialize + Sync),
    family: &'static str,
) -> Option<T> {
    let mut inspected = crate::inspect::value(value).ok()?;
    let name = inspected["enum"].as_str()?.to_string();
    retag(&mut inspected, &|n: &str| (n == name).then_some(family));
    crate::pipeline::source_tree::decode(&inspected).ok()
}

/// `as_family` for a form whose operands change family with it.
fn cast<T: serde::de::DeserializeOwned>(
    value: &(impl Serialize + Sync),
    families: &[(&'static str, &'static str)],
) -> Option<T> {
    let mut inspected = crate::inspect::value(value).ok()?;
    retag(&mut inspected, &|n: &str| {
        families
            .iter()
            .find(|(from, _)| *from == n)
            .map(|(_, to)| *to)
    });
    crate::pipeline::source_tree::decode(&inspected).ok()
}

impl Context {
    fn damage_replacement(
        &self,
        value: &source::ReplacableEventWouldDealDamage,
    ) -> Result<ReplacementEvent> {
        use source::ReplacableEventWouldDealDamage as S;
        match value {
            S::NoncombatDamageWouldBeDealtByASourceToARecipient(sources, recipients) => self
                .damage_shape(
                    DamageFrom::Sources(sources),
                    DamageTo::List(recipients),
                    DamageKind::Noncombat,
                )
                .map(ReplacementEvent::Damage),
            S::NoncombatDamageWouldBeDealtBySpellToARecipient(spell, recipients) => self
                .damage_shape(
                    DamageFrom::Spell(spell),
                    DamageTo::List(recipients),
                    DamageKind::Noncombat,
                )
                .map(ReplacementEvent::Damage),
            S::AnAmountOfDamageWouldBeDealtByASourceToARecipient(
                comparison,
                sources,
                recipients,
            ) => {
                let shape = self.damage_shape(
                    DamageFrom::Sources(sources),
                    DamageTo::List(recipients),
                    DamageKind::Any,
                )?;
                self.measured(ReplacementEvent::Damage(shape), comparison)
            }
            S::AnAmountOfNonCombatDamageWouldBeDealtByASourceToARecipient(
                comparison,
                sources,
                recipients,
            ) => {
                let shape = self.damage_shape(
                    DamageFrom::Sources(sources),
                    DamageTo::List(recipients),
                    DamageKind::Noncombat,
                )?;
                self.measured(ReplacementEvent::Damage(shape), comparison)
            }
            S::CombatDamageWouldBeDealtByCreatureToRecipient(creature, recipient) => self
                .damage_shape(
                    DamageFrom::Permanent(creature),
                    DamageTo::One(recipient),
                    DamageKind::Combat,
                )
                .map(ReplacementEvent::Damage),
            // The prevention family spells the same events.
            _ => as_family(value, "EventPreventDamage")
                .ok_or_else(|| unsupported(value))
                .and_then(|event| self.prevented_event(&event)),
        }
    }

    fn graveyard_replacement(
        &self,
        value: &source::ReplacableEventWouldPutIntoGraveyard,
    ) -> Result<ReplacementEvent> {
        use source::ReplacableEventWouldPutIntoGraveyard as S;
        let owned = |objects: ObjectFilter, owners: PlayerSet| {
            ObjectFilter::AllOf(vec![objects, ObjectFilter::OwnedBy(owners)])
        };
        // "A card" excludes tokens and cardless spell copies.
        let card = |objects: ObjectFilter, owners: PlayerSet| {
            ObjectFilter::AllOf(vec![
                objects,
                ObjectFilter::OwnedBy(owners),
                ObjectFilter::IsCard,
            ])
        };
        let (objects, from) = match value {
            S::Or(items) => {
                return Ok(ReplacementEvent::Either(
                    items
                        .iter()
                        .map(|item| {
                            self.graveyard_replacement(item).or_else(|error| {
                                let (name, operands) = self.rescue(error, || {
                                    self.primitive("ReplacableEventWouldPutIntoGraveyard", item)
                                })?;
                                Ok(crate::semantics::reduce_replacement(name, operands))
                            })
                        })
                        .collect::<Result<_>>()?,
                ))
            }
            S::APermanentWouldDie(objects) | S::APermanentWouldBePutIntoAGraveyard(objects) => {
                (self.filter(objects)?, Some(EventZone::Battlefield))
            }
            S::WouldPutAPermanentIntoAPlayersGraveyard(objects, owners) => (
                owned(self.filter(objects)?, self.players(owners)?),
                Some(EventZone::Battlefield),
            ),
            S::WouldPutAPermanentIntoPlayersGraveyard(objects, owner) => (
                owned(self.filter(objects)?, PlayerSet::One(self.player(owner)?)),
                Some(EventZone::Battlefield),
            ),
            S::WouldPutACardOrTokenInAPlayersGraveyardFromAnywhere(cards, owners) => {
                let category = ObjectFilter::AnyOf(vec![ObjectFilter::IsCard, ObjectFilter::Token]);
                let filter = match self.card_filter(cards)? {
                    ObjectFilter::Any => category,
                    filter => ObjectFilter::AllOf(vec![filter, category]),
                };
                (owned(filter, self.players(owners)?), None)
            }
            S::WouldPutACardInAPlayersGraveyardFromAnywhere(cards, owners) => {
                (card(self.card_filter(cards)?, self.players(owners)?), None)
            }
            S::WouldPutACardInPlayersGraveyardFromAnywhere(cards, owner) => (
                card(
                    self.card_filter(cards)?,
                    PlayerSet::One(self.player(owner)?),
                ),
                None,
            ),
            _ => return Err(unsupported(value)),
        };
        Ok(ReplacementEvent::ZoneChange {
            objects,
            from,
            to: EventZone::Graveyard,
        })
    }

    fn replacement_event(&self, event: &serde_json::Value) -> Result<ReplacementEvent> {
        let family = event["enum"].as_str().unwrap_or_default();
        match family {
            "ReplacableEventWouldDealDamage" => self
                .damage_replacement(&decode_step(event)?)
                .or_else(|error| self.rescue(error, || self.replacement_row(family, event))),
            "ReplacableEventWouldPutIntoGraveyard" => self
                .graveyard_replacement(&decode_step(event)?)
                .or_else(|error| self.rescue(error, || self.replacement_row(family, event))),
            "ReplacableEventWouldDraw" => self
                .first_draw_replacement(&decode_step(event)?)
                .map_or_else(
                    || {
                        self.replacement_row(family, event)
                            .ok_or_else(|| unsupported_step(event))
                    },
                    Ok,
                ),
            _ => self
                .replacement_row(family, event)
                .ok_or_else(|| unsupported_step(event)),
        }
    }

    fn first_draw_replacement(
        &self,
        value: &source::ReplacableEventWouldDraw,
    ) -> Option<ReplacementEvent> {
        use source::ReplacableEventWouldDraw as S;
        let (player, event) = match value {
            S::PlayerWouldDrawACardForTheFirstTimeEachPlayersTurn(player, _) => {
                (player, ReplacedPlayerEvent::Draw)
            }
            S::PlayerWouldDrawACardForTheFirstTimeEachPlayersTurnExceptFirstDrawStepDraw(
                player,
            ) => (player, ReplacedPlayerEvent::DrawExceptFirstInDrawStep),
            _ => return None,
        };
        let players = PlayerSet::One(self.player(player).ok()?);
        Some(ReplacementEvent::FirstEachTurn(Box::new(
            ReplacementEvent::Player { event, players },
        )))
    }

    fn replacement_row(&self, family: &str, event: &serde_json::Value) -> Option<ReplacementEvent> {
        self.primitive_inspected(family, event)
            .map(|(name, operands)| crate::semantics::reduce_replacement(name, operands))
    }

    fn replacement_steps(
        &mut self,
        steps: &[serde_json::Value],
        actor: &PlayerRef,
    ) -> Result<Program> {
        let mut instructions = Vec::new();
        // Outside damage and zone changes, a body's actions happen instead of
        // the event unless the body says otherwise.
        if self.body_replaces
            && !steps.iter().all(only_wraps)
            && !steps.iter().any(names_event_change)
        {
            instructions.push(self.effect(Operation::ModifyEvent {
                change: EventChange::Cancel,
            }));
        }
        for (i, step) in steps.iter().enumerate() {
            // The event goes ahead, and what is left of the body waits for it.
            if step["variant"] == "WouldPutPermanentOnBattlefield_PutPermanentOnBattlefield" {
                let then = self.replacement_child(&steps[i + 1..], actor)?;
                instructions.push(self.effect(Operation::ModifyEvent {
                    change: EventChange::Then(then),
                }));
                break;
            }
            let step = self
                .replacement_step(step, actor)
                .map_err(|e| e.at(format!("replacement[{i}]")))?;
            instructions.extend(step);
        }
        Ok(Program { instructions })
    }

    fn replacement_child(
        &mut self,
        steps: &[serde_json::Value],
        actor: &PlayerRef,
    ) -> Result<Program> {
        let mut child = self.clone();
        let program = child.replacement_steps(steps, actor)?;
        self.result = child.result;
        self.invalidate_child_bindings(&child);
        Ok(program)
    }

    /// A step that changes the pending event, or `None` if this form is not one.
    fn event_change(
        &mut self,
        variant: &str,
        args: &serde_json::Value,
    ) -> Result<Option<Vec<EventChange>>> {
        let exile = EventChange::SetDestination(Destination::Exile);
        Ok(Some(match variant {
            "ContinueDealingDamage" => vec![],
            "LeaveLoyaltyCounters" => vec![EventChange::LeaveLoyalty(self.number(&decode_step::<source::GameNumber>(args)?)?)],
            "ShuffleItIntoLibraryInstead" => {
                vec![EventChange::SetDestination(
                    Destination::OwnersLibraryShuffled,
                )]
            }
            "CancelThatDamage" | "SkipThatDraw" | "SkipTurn" | "CancelDestroy"
            | "GainNoLifeInstead" => vec![EventChange::Cancel],
            "DealDamageInstead" | "PutNewAmount" => {
                vec![EventChange::SetAmount(self.number(&decode_step::<
                    source::GameNumber,
                >(
                    args
                )?)?)]
            }
            "WouldProduceMana_ProduceMultiple" => vec![EventChange::SetAmount(Expr::multiply(
                self.number(&decode_step::<source::GameNumber>(args)?)?,
                Expr::EventAmount,
            ))],
            "WouldProduceMana_AddMana" => vec![EventChange::AddMana(
                self.mana_production(&decode_step(args)?)?,
            )],
            "WouldProduceMana_ReplaceType" => vec![EventChange::ReplaceMana { units: ManaUnitFilter::All, replacement: ManaUnitReplacement::Production(
                self.mana_production(&decode_step(args)?)?) }],
            "SearchTopNumberCardsOfLibraryInstead" => {
                let amount: source::GameNumber = decode_step(args)?;
                vec![EventChange::SearchTop(self.number(&amount)?)]
            }
            "WouldSetASchemeInMotion_SetNumberSchemesInMotionInstead" => {
                let amount: source::GameNumber = decode_step(args)?;
                vec![EventChange::Repeats(self.number(&amount)?)]
            }
            "WouldCopyASpell_CopyAnAdditionalTimeAndMayChooseNewTargets" => {
                vec![EventChange::AddCopy { new_targets: true }]
            }
            "FlipTwoCoinsAndIgnoreOne" => vec![EventChange::FlipExtraCoin],
            "DealDamageAsThoughItHadInfect" => vec![EventChange::DamageAsInfect],
            "WouldRollDice_RollThatManyPlusOneAndIgnoreOne" => {
                vec![EventChange::RollExtraDie(DiceIgnore::ChosenBy(
                    PlayerRef::EventSubject,
                ))]
            }
            "AdaptAsThoughtItHadNoCounters" => {
                let kind: source::CounterType = decode_step(args)?;
                vec![EventChange::IgnoreCounters(crate::counter::lower(&kind)?)]
            }
            "WouldProduceMana_ReplaceColorWithTheChosenColor" => {
                vec![EventChange::ReplaceMana { units: ManaUnitFilter::Colored, replacement: ManaUnitReplacement::Production(self.mana_production(
                    &source::ManaProduce::ManaOfTheChosenColor,
                )?) }]
            }
            "WouldProduceMana_ReplaceColor" => {
                let color: source::Color = decode_step(args)?;
                let mana = if matches!(color, source::Color::TheChosenColor) {
                    self.mana_production(&source::ManaProduce::ManaOfTheChosenColor)?
                } else {
                    ManaProduction::Amount {
                        color: casting_color(&color)?,
                        amount: Expr::Constant(1),
                    }
                };
                vec![EventChange::ReplaceMana { units: ManaUnitFilter::Colored, replacement: ManaUnitReplacement::Production(mana) }]
            }
            "WouldProduceMana_ReplaceTypeChoice" => {
                let choices: Vec<source::TypeChoice> = decode_step(args)?;
                let options = choices.iter().map(|source::TypeChoice::TypeChoice(sources, mana)| {
                    self.mana_replacement_choice(sources, mana)
                }).collect::<Result<Vec<_>>>()?;
                vec![EventChange::ReplaceManaChoices(options)]
            }
            "EntersWithLayerEffect" => {
                let effects = args
                    .as_array()
                    .map_or(&[][..], |a| a)
                    .iter()
                    .map(decode_step)
                    .collect::<Result<Vec<source::LayerEffect>>>()?;
                vec![EventChange::Entry(BattlefieldState::Changes(
                    self.changes(&effects)?,
                ))]
            }
            "RollThatManyPlusOneAndIgnoreLowestInstead" => {
                vec![EventChange::RollExtraDie(DiceIgnore::Lowest)]
            }
            "RollThatManyPlusOneAndPlayerChoosesOneToIgnore" => {
                vec![EventChange::RollExtraDie(DiceIgnore::ChosenBy(
                    self.player(&decode_step(args)?)?,
                ))]
            }
            "EntersWithLayerEffectOfChoice" => {
                let options = args
                    .as_array()
                    .map_or(&[][..], |a| a)
                    .iter()
                    .map(|option| {
                        let effects = option
                            .as_array()
                            .map_or(&[][..], |a| a)
                            .iter()
                            .map(decode_step)
                            .collect::<Result<Vec<source::LayerEffect>>>()?;
                        self.changes(&effects)
                    })
                    .collect::<Result<_>>()?;
                vec![EventChange::Entry(BattlefieldState::ChooseChanges(options))]
            }
            "CreateTokensInstead" => {
                let mut copies = 0;
                let mut tokens = Vec::new();
                for token in args.as_array().map_or(&[][..], |a| a) {
                    if token["variant"] == "ThoseTokens" {
                        copies += 1;
                    } else {
                        tokens.push(self.token(&decode_step(token)?, 0)?);
                    }
                }
                vec![EventChange::ReplaceTokens { copies, tokens }]
            }
            "DealToPlayerInstead" => vec![EventChange::RedirectDamage { recipients: Recipients::Players(
                PlayerSet::One(self.player(&decode_step::<source::Player>(args)?)?),
            ), amount: DamageRedirectAmount::All }],
            "DealToCreatureOrPlaneswalkerInstead" => {
                vec![EventChange::RedirectDamage { recipients: Recipients::Objects(
                    ObjectSet::One(self.object(&decode_step::<source::Permanent>(args)?)?),
                ), amount: DamageRedirectAmount::All }]
            }
            "DealToAnyTargetInstead" | "DealToPlayerOrPermanentInstead" => {
                use source::SingleDamageRecipient as S;
                let recipient = decode_step::<S>(args)?;
                vec![EventChange::RedirectDamage { recipients: match &recipient {
                    S::Player(p) => Recipients::Players(PlayerSet::One(self.player(p)?)),
                    S::Permanent(p) => Recipients::Objects(ObjectSet::One(self.object(p)?)),
                    S::Ref_AnyTarget | S::Ref_TargetPlayerOrPermanent => {
                        Recipients::Targets(self.target(TargetKind::DamageRecipient, 0, 0)?)
                    }
                    S::Ref_TargetPlayerOrPermanent1 | S::Ref_TargetPlayerOrPermanent2 => {
                        let position = usize::from(matches!(recipient, S::Ref_TargetPlayerOrPermanent2));
                        let (slot, index) = self.numbered_damage_target(position)?;
                        Recipients::Target { slot, index }
                    }
                    S::Ref_AnyTargets_2 => Recipients::Target {
                        slot: self.target(TargetKind::DamageRecipient, 0, 1)?,
                        index: 1,
                    },
                    _ => return Err(unsupported(&recipient)),
                }, amount: DamageRedirectAmount::All }]
            }
            "CreateTokensUnderPlayersControlInstead" => {
                vec![EventChange::SetController(self.player(&decode_step::<
                    source::Player,
                >(
                    &args[1]
                )?)?)]
            }
            "ExileItInstead" | "ExileSpell" => {
                self.replaced_exile = true;
                vec![exile]
            }
            "DealSomeDamageToRecipientInstead" => {
                let recipients: source::DamageRecipients = decode_step(&args[1])?;
                let source::DamageRecipients::Ref_AnyTarget = recipients else {
                    return Err(unsupported(&recipients));
                };
                vec![EventChange::RedirectDamage {
                    recipients: Recipients::Targets(self.target(TargetKind::DamageRecipient, 0, 0)?),
                    amount: DamageRedirectAmount::UpTo(
                        self.number(&decode_step::<source::GameNumber>(&args[0])?)?,
                    ),
                }]
            }
            "PutItInOwnersHandInstead" => {
                self.replaced_hand = true;
                vec![EventChange::SetDestination(Destination::OwnersHand)]
            }
            "PutIntoGraveyardInstead" => {
                vec![EventChange::SetDestination(Destination::OwnersGraveyard)]
            }
            "PutItOntoTheBattlefieldInstead" => {
                let flags = args
                    .as_array()
                    .map_or(&[][..], |a| a)
                    .iter()
                    .map(decode_step)
                    .collect::<Result<Vec<source::EnterFlag>>>()?;
                let you = self.player(&source::Player::You)?;
                let (_, entry) = self.move_entry(&flags, you)?;
                let entry = crate::movement::battlefield_from_parts(&entry)
                    .map_err(|message| invalid(&message))?;
                let mut changes = vec![EventChange::SetDestination(Destination::OwnersBattlefield)];
                if entry.tapped {
                    changes.push(EventChange::SetTapped(true));
                }
                changes.extend(
                    entry
                        .counters
                        .into_iter()
                        .map(|(kind, amount)| EventChange::AddCounters { kind, amount }),
                );
                changes.extend(entry.states.into_iter().map(EventChange::Entry));
                changes
            }
            "PutItOnTopOfOwnersLibraryInstead" | "DiscardItToTopOfLibraryInstead" => {
                vec![EventChange::SetDestination(Destination::OwnersLibraryTop)]
            }
            "PutItOnBottomOfOwnersLibraryInstead" => {
                vec![EventChange::SetDestination(
                    Destination::OwnersLibraryBottom,
                )]
            }
            "ExileItWithACounterInstead" => vec![
                exile,
                EventChange::AddCounters {
                    kind: crate::counter::lower(&decode_step(args)?)?,
                    amount: Expr::Constant(1),
                },
            ],
            "ExileItWithNumberCountersInstead" => vec![
                exile,
                EventChange::AddCounters {
                    kind: crate::counter::lower(&decode_step(&args[1])?)?,
                    amount: self.number(&decode_step::<source::GameNumber>(&args[0])?)?,
                },
            ],
            _ => return Ok(None),
        }))
    }

    /// One step of a replacement body. Forms shared by every family are
    /// structural; anything else that isn't an event change is an ordinary action.
    fn replacement_step(
        &mut self,
        step: &serde_json::Value,
        actor: &PlayerRef,
    ) -> Result<Option<Instruction>> {
        let variant = step["variant"].as_str().unwrap_or_default();
        let args = &step["args"];
        if variant == "LookAtTheTopNumberCardsOfLibrary" && step["enum"] == "ReplacementActionWouldDraw" {
            let look: source::ReplacementActionWouldDraw = decode_step(step)?;
            if let source::ReplacementActionWouldDraw::LookAtTheTopNumberCardsOfLibrary(amount, actions) = look {
                use source::ReplacementActionWouldDrawLookAtTheTopNumberCardsOfLibraryAction as S;
                if matches!(actions.as_slice(), [S::PutAGenericCardOnTopOfLibrary, S::PutTheRemainingCardsOnTheBottomOfLibraryInARandomOrder]) {
                    // #290: this complete partition reserves one inspected card
                    // and bottoms all others. The first member is not an extra
                    // put/reorder instruction. Keep the family's context before
                    // the ordinary-action retagging below discards it.
                    return self.inspect_library(actor.clone(), actor.clone(), self.number(&amount)?, &[
                        source::LookAtTopOfLibraryAction::PutAGenericCardOnTopOfLibrary,
                        source::LookAtTopOfLibraryAction::PutTheRemainingCardsOnTheBottomOfLibraryInARandomOrder,
                    ], true).map(Some);
                }
            }
        }
        if variant == "LookAtTheTopNumberCardsOfPlanarDeck" {
            let look: source::ReplacementActionWouldPlaneswalk = decode_step(step)?;
            let source::ReplacementActionWouldPlaneswalk::LookAtTheTopNumberCardsOfPlanarDeck(
                amount,
                actions,
            ) = look
            else {
                return Err(unsupported_step(step));
            };
            return self.inspect_planar_deck(&amount, &actions, actor).map(Some);
        }
        if variant == "MayCost" && names_event_change(step) {
            // Skipping is the replacement; what follows it adds to that.
            self.body_replaces = false;
            // Nothing outside a cost reads what happens inside it.
            let mut child = self.clone();
            child.result = self.result.saturating_add(1 << 20);
            let skip = child.effect(Operation::ModifyEvent {
                change: EventChange::Cancel,
            });
            let cost = Cost {
                parts: vec![CostPart::PlayerAction {
                    player: actor.clone(),
                    body: Program {
                        instructions: vec![skip],
                    },
                }],
            };
            return Ok(Some(self.effect(Operation::PayCost {
                player: actor.clone(),
                cost,
                optional: true,
            })));
        }
        if let Some(destination) = match variant {
            "RevealItAndShuffleItIntoLibraryInstead" => Some(Destination::OwnersLibraryShuffled),
            "RevealItAndPutItOnTopOfLibraryInstead" => Some(Destination::OwnersLibraryTop),
            "RevealItAndPutItOnBottomOfOwnersLibraryInstead" => {
                Some(Destination::OwnersLibraryBottom)
            }
            _ => None,
        } {
            let instructions = vec![
                self.effect(Operation::Reveal {
                    objects: ObjectSet::One(if variant.contains("OnTopOfLibrary") {
                        ObjectRef::Discarded
                    } else {
                        ObjectRef::EventSubject
                    }),
                }),
                self.effect(Operation::ModifyEvent {
                    change: EventChange::SetDestination(destination),
                }),
            ];
            return Ok(Some(Instruction::Group(Program { instructions })));
        }
        // A timed entry replacement says what an "as this enters" one says.
        if step["enum"] == "ReplacementActionWouldEnter"
            && matches!(
                variant,
                "EntersTapped"
                    | "EntersWithACounter"
                    | "EntersUnderPlayersControl"
                    | "EntersWithNumberCounters"
                    | "EnterAsACopyOfPermanent"
            )
        {
            let value: source::ReplacementActionWouldEnter = decode_step(step)?;
            return self.entry_action(&value).map(Some);
        }
        if let Some(mut changes) = self.event_change(variant, args)? {
            let mut instructions: Vec<_> = changes
                .drain(..)
                .map(|change| self.effect(Operation::ModifyEvent { change }))
                .collect();
            return Ok(match instructions.len() {
                0 => None,
                1 => instructions.pop(),
                _ => Some(Instruction::Group(Program { instructions })),
            });
        }
        let list = |value: &'_ serde_json::Value| -> Vec<serde_json::Value> {
            value.as_array().cloned().unwrap_or_default()
        };
        Ok(Some(match variant {
            "If" | "Unless" => {
                let mut condition = self.condition(&decode_step::<source::Condition>(&args[0])?)?;
                if variant == "Unless" {
                    condition = Condition::Not(Box::new(condition));
                }
                let then = list(&args[1]);
                self.conditional(
                    condition,
                    |c| c.replacement_steps(&then, actor),
                    |_| Ok(Program::empty()),
                )?
            }
            "IfElse" => {
                let condition = self.condition(&decode_step::<source::Condition>(&args[0])?)?;
                let (then, otherwise) = (list(&args[1]), list(&args[2]));
                self.conditional(
                    condition,
                    |c| c.replacement_steps(&then, actor),
                    |c| c.replacement_steps(&otherwise, actor),
                )?
            }
            "ItExplores" => self.effect(crate::semantics::reduce_action(
                PlayerSet::One(actor.clone()),
                "Action::ExploreWithPermanent".into(),
                vec![Operand::Object(ObjectRef::EventSubject)],
            )),
            "ChooseAnAction" => {
                let options = list(args)
                    .iter()
                    .map(|option| {
                        self.replacement_child(&list(option), actor)
                            .map(Operand::Program)
                    })
                    .collect::<Result<_>>()?;
                self.effect(Operation::ChooseAction {
                    actor: PlayerSet::One(actor.clone()),
                    options,
                    villainous: false,
                })
            }
            "MayAction" => Instruction::Optional {
                decider: actor.clone(),
                body: self.replacement_child(std::slice::from_ref(args), actor)?,
            },
            "MayActions" => Instruction::Optional {
                decider: actor.clone(),
                body: self.replacement_child(&list(args), actor)?,
            },
            "PlayerAction" => {
                let player = self.player(&decode_step::<source::Player>(&args[0])?)?;
                return self.replacement_step(&args[1], &player);
            }
            "PlayerActions" => {
                let player = self.player(&decode_step::<source::Player>(&args[0])?)?;
                Instruction::Group(self.replacement_child(&list(&args[1]), &player)?)
            }
            _ => {
                let mut ordinary = step.clone();
                retag(&mut ordinary, &ordinary_enum);
                match crate::pipeline::source_tree::decode::<source::Action>(&ordinary) {
                    Ok(action) => self.action(&action, &PlayerSet::One(actor.clone()))?,
                    Err(_) if matches!(variant, "MayCost" | "MustCost") => {
                        self.replacement_payment(args, actor, variant == "MayCost")?
                    }
                    Err(_) if variant == "PermanentDealsDamage" => {
                        retag(&mut ordinary, &|name| {
                            (name == "DamageRecipients").then_some("DamageRecipient")
                        });
                        let action =
                            crate::pipeline::source_tree::decode::<source::Action>(&ordinary)
                                .map_err(|_| unsupported_step(step))?;
                        self.action(&action, &PlayerSet::One(actor.clone()))?
                    }
                    Err(_) => {
                        let family = step["enum"].as_str().unwrap_or_default();
                        let (name, operands) = self
                            .primitive_inspected(family, step)
                            .ok_or_else(|| unsupported_step(step))?;
                        self.effect(crate::semantics::reduce_replacement_action(
                            PlayerSet::One(actor.clone()),
                            name,
                            operands,
                        ))
                    }
                }
            }
        }))
    }

    /// A replacement's own cost forms, which are costs or plain actions to perform.
    fn replacement_payment(
        &mut self,
        value: &serde_json::Value,
        actor: &PlayerRef,
        optional: bool,
    ) -> Result<Instruction> {
        let mut cost = value.clone();
        retag(&mut cost, &|name| {
            let family = name.strip_prefix("ReplacementAction")?;
            Some(if family.ends_with("RemoveCounters") {
                "RemoveCountersCost"
            } else {
                "Cost"
            })
        });
        let cost = match crate::pipeline::source_tree::decode::<source::Cost>(&cost) {
            Ok(cost) => self.cost_for(&cost, actor)?,
            Err(_) => {
                let mut action = value.clone();
                retag(&mut action, &|name| {
                    name.starts_with("ReplacementAction").then_some("Action")
                });
                let action = crate::pipeline::source_tree::decode::<source::Action>(&action)
                    .map_err(|_| unsupported_step(value))?;
                // Nothing outside a cost reads what happens inside it.
                let mut child = self.clone();
                child.result = self.result.saturating_add(1 << 20);
                let body = child.action(&action, &PlayerSet::One(actor.clone()))?;
                Cost {
                    parts: vec![CostPart::PlayerAction {
                        player: actor.clone(),
                        body: Program {
                            instructions: vec![body],
                        },
                    }],
                }
            }
        };
        Ok(self.effect(Operation::PayCost {
            player: actor.clone(),
            cost,
            optional,
        }))
    }

    fn replacement_body(
        &mut self,
        event: &ReplacementEvent,
        steps: &[serde_json::Value],
    ) -> Result<Program> {
        let mut child = self.clone();
        child.event = crate::semantics::replacement_bindings(event);
        child.body_replaces = crate::semantics::body_replaces(event);
        // "They lose twice that much": the player who would lose it, not the controller.
        let actor = match event {
            ReplacementEvent::Player {
                event: ReplacedPlayerEvent::LoseLife,
                ..
            } => PlayerRef::EventSubject,
            _ => self.player(&source::Player::You)?,
        };
        let body = child.replacement_steps(steps, &actor)?;
        self.result = child.result;
        Ok(body)
    }

    fn mana_replacement_choice(
        &self,
        sources: &source::Permanents,
        mana: &source::ManaProduce,
    ) -> Result<ManaReplacementOption> {
        let ManaProduction::Amount { color, amount: Expr::Constant(1) } = self.mana_production(mana)? else {
            return Err(invalid("a source-conditioned mana replacement needs a single fixed mana type"));
        };
        Ok(ManaReplacementOption { sources: self.filter(sources)?, color })
    }

    /// Every `Rule::Replace...` over a would-be event has one shape: event and body.
    fn replacement_rule(&mut self, value: &source::Rule) -> Option<Result<Ability>> {
        if let source::Rule::ReplaceWouldEmpowerJace(event, steps) = value {
            return Some(self.empower_replacement(event, steps));
        }
        if let source::Rule::ReplaceWouldProduceManaBySource(options) = value {
            return Some((|| {
                let options = options.iter().map(|(sources, mana)| {
                    self.mana_replacement_choice(sources, mana)
                }).collect::<Result<Vec<_>>>()?;
                Ok(Ability::Replacement {
                    active: ReplacementActive::Battlefield,
                    event: ReplacementEvent::ProduceMana {
                        sources: ObjectFilter::Any,
                        by: None,
                    },
                    body: Program { instructions: vec![self.effect(Operation::ModifyEvent {
                        change: EventChange::ReplaceManaChoices(options),
                    })] },
                })
            })());
        }
        if let source::Rule::AsPutIntoAGraveyardFromAnywhere(card, steps) = value {
            return Some((|| {
                let event = ReplacementEvent::ZoneChange {
                    objects: ObjectFilter::SameObject(self.single_card(card)?),
                    from: None,
                    to: EventZone::Graveyard,
                };
                let steps: Vec<_> = steps
                    .iter()
                    .filter_map(|s| crate::inspect::value(s).ok())
                    .collect();
                let body = self.replacement_body(&event, &steps)?;
                Ok(Ability::Replacement {
                    active: ReplacementActive::Everywhere,
                    event,
                    body,
                })
            })());
        }
        let inspected = crate::inspect::value(value).ok()?;
        let variant = inspected["variant"].as_str()?;
        if !variant.starts_with("Replace") || variant == "ReplaceWouldEnter" {
            return None;
        }
        let [event, steps] = inspected["args"].as_array()?.as_slice() else {
            return None;
        };
        event["enum"].as_str()?.strip_prefix("ReplacableEvent")?;
        // A card replaces its own discard from the hand it is still in.
        let active = if event.to_string().contains("ThisCardInHand") {
            ReplacementActive::Everywhere
        } else {
            ReplacementActive::Battlefield
        };
        Some((|| {
            let event = self.replacement_event(event)?;
            let body = self.replacement_body(&event, steps.as_array().map_or(&[], |s| s))?;
            Ok(Ability::Replacement {
                active,
                event,
                body,
            })
        })())
    }

    fn empower_replacement(
        &mut self,
        event: &source::ReplacableEventWouldEmpowerJace,
        steps: &[source::ReplacementActionWouldEmpowerJace],
    ) -> Result<Ability> {
        use source::{
            GameNumber::WouldEmpowerJace_EmpowerAmount,
            PutCountersAction::NumberCountersOfTypeOnAPermanent,
            ReplacableEventWouldEmpowerJace::APlayerWouldEmpowerJace,
            ReplacementActionWouldEmpowerJace as Step,
        };
        let APlayerWouldEmpowerJace(players) = event;
        let [Step::ChooseAnAction(options)] = steps else {
            return Err(invalid("empower replacement needs the original event and one alternative"));
        };
        let [retain, replace] = options.as_slice() else {
            return Err(invalid("empower replacement needs two choices"));
        };
        let ([Step::EmpowerJace(original)], [Step::PutCounters(placements)]) =
            (retain.as_slice(), replace.as_slice())
        else {
            return Err(invalid("only keeping the empower or placing counters is supported"));
        };
        let [NumberCountersOfTypeOnAPermanent(amount, kind, objects)] = placements.as_slice() else {
            return Err(invalid("empower replacement needs one counter placement"));
        };
        if !matches!(original.as_ref(), WouldEmpowerJace_EmpowerAmount)
            || !matches!(amount.as_ref(), WouldEmpowerJace_EmpowerAmount)
        {
            return Err(invalid("empower replacement needs the original event amount"));
        }

        let player = self.player(&source::Player::You)?;
        let actor = PlayerSet::One(player.clone());
        let objects = self.objects(objects)?;
        let legal = Condition::Compare {
            left: Expr::CountObjects(Box::new(objects.clone())),
            test: NumberTest::Compare { comparison: Comparison::Greater, value: Expr::Constant(0) },
        };
        let (choose, picked) = self.pick(&actor, objects, Count::Exactly(Expr::Constant(1)), vec![])?;
        // Declining has no instructions, so the original event proceeds once.
        let cancel = self.effect(Operation::ModifyEvent { change: EventChange::Cancel });
        let counters = self.effect(Operation::PutCounters {
            placements: vec![CounterPlacement {
                recipients: Recipients::Objects(ObjectSet::Selected(picked)),
                kind: crate::counter::lower(kind)?,
                amount: Expr::EventAmount,
                selection: None,
            }],
        });
        Ok(Ability::Replacement {
            active: ReplacementActive::Battlefield,
            event: ReplacementEvent::Player {
                event: ReplacedPlayerEvent::EmpowerJace,
                players: self.players(players)?,
            },
            body: Program { instructions: vec![Instruction::If {
                condition: legal,
                then: Program { instructions: vec![Instruction::Optional {
                    decider: player,
                    body: Program { instructions: vec![choose, cancel, counters] },
                }] },
                otherwise: Program::empty(),
            }] },
        })
    }

    /// `Action::CreateReplaceWould...Until` and `Action::CreateFutureReplaceWould...`.
    fn replacement_creation(&mut self, value: &source::Action) -> Option<Result<Operation>> {
        if let source::Action::CreateReplaceWouldProduceManaUntil(event, steps, expiration) = value {
            use source::{
                ReplacableEventWouldProduceMana::TappingPermanentWouldProduceMana,
                ReplacementActionWouldProduceMana::WouldProduceMana_ReplaceSpecificColorWith,
            };
            if let (
                TappingPermanentWouldProduceMana(source),
                [WouldProduceMana_ReplaceSpecificColorWith(from, replacement)],
            ) = (event, steps.as_slice())
            {
                return Some((|| {
                    let from = casting_color(from)?;
                    let ManaProduction::Amount {
                        color: to,
                        amount: Expr::Constant(1),
                    } = self.mana_production(replacement)?
                    else {
                        return Err(invalid("a color replacement needs one output mana type"));
                    };
                    let duration = self.duration(expiration)?;
                    let event = ReplacementEvent::ProduceColor {
                        sources: ObjectFilter::SameObject(self.object(source)?),
                        color: from.clone(),
                    };
                    let change = self.effect(Operation::ModifyEvent {
                        change: EventChange::ReplaceMana { units: ManaUnitFilter::Color(from), replacement: ManaUnitReplacement::Color(to) },
                    });
                    Ok(Operation::CreateReplacement {
                        event,
                        limit: ReplacementLimit::UntilExpired,
                        duration,
                        body: Program {
                            instructions: vec![change],
                        },
                    })
                })());
            }
        }
        let inspected = crate::inspect::value(value).ok()?;
        let variant = inspected["variant"].as_str()?;
        let future = variant.starts_with("CreateFutureReplace");
        if !future && !variant.starts_with("CreateReplace") {
            return None;
        }
        let args = inspected["args"].as_array()?;
        args.first()?["enum"]
            .as_str()?
            .contains("ReplacableEvent")
            .then_some(())?;
        Some((|| {
            let (event, limit, duration) = match args.as_slice() {
                [event, _, expiration] if !future => (
                    self.replacement_event(event)?,
                    ReplacementLimit::UntilExpired,
                    self.duration(&decode_step::<source::Expiration>(expiration)?)?,
                ),
                [event, _] if future => {
                    let (event, limit) = self.future_replacement(event)?;
                    (event, limit, Duration::EndOfTurn)
                }
                _ => return Err(unsupported(value)),
            };
            let body = self.replacement_body(&event, args[1].as_array().map_or(&[], |s| s))?;
            Ok(Operation::CreateReplacement {
                event,
                limit,
                duration,
                body,
            })
        })())
    }

    fn future_replacement(
        &self,
        event: &serde_json::Value,
    ) -> Result<(ReplacementEvent, ReplacementLimit)> {
        let family = event["enum"].as_str().unwrap_or_default();
        if family == "FutureReplacableEventWouldDealDamage" {
            use source::FutureReplacableEventWouldDealDamage as S;
            use DamageFrom as F;
            use DamageTo as T;
            let own: Option<S> = crate::pipeline::source_tree::decode(event).ok();
            let next = ReplacementLimit::NextOccurrence;
            let shape = match &own {
                Some(S::NextTimeDamageWouldBeDealtThisTurnByASpellToRecipient(spells, to)) => {
                    Some((F::Spells(spells), T::One(to), next))
                }
                Some(S::NextTimeDamageWouldBeDealtThisTurnToARecipient(to)) => {
                    Some((F::Anything, T::List(to), next))
                }
                Some(S::NextAmountOfDamageThatWouldBeDealtToRecipient(amount, to)) => Some((
                    F::Anything,
                    T::One(to),
                    ReplacementLimit::TotalDamage(self.number(amount)?),
                )),
                _ => None,
            };
            if let Some(S::NextTimeCombatDamageWouldBeDealtThisTurnByPermanentToARecipient(permanent, to)) = &own {
                let shape = self.damage_shape(F::Permanent(permanent), T::List(to), DamageKind::Combat)?;
                return Ok((ReplacementEvent::Damage(shape), ReplacementLimit::NextOccurrence));
            }
            if let Some((from, to, limit)) = shape {
                let shape = self.damage_shape(from, to, DamageKind::Any)?;
                return Ok((ReplacementEvent::Damage(shape), limit));
            }
            let mut prevention = event.clone();
            retag(&mut prevention, &|n: &str| {
                (n == family).then_some("FutureEventPreventDamage")
            });
            if let Ok(prevention) = decode_step(&prevention) {
                return self.future_prevention(&prevention);
            }
        }
        if family == "FutureReplacableEventWouldEnter" {
            let objects: source::Permanents = crate::pipeline::source_tree::decode(&event["args"])
                .map_err(|_| unsupported_step(event))?;
            return Ok((
                ReplacementEvent::Enter {
                    objects: self.filter(&objects)?,
                },
                ReplacementLimit::NextOccurrence,
            ));
        }
        self.primitive_inspected(family, event)
            .map(|(name, operands)| {
                (
                    crate::semantics::reduce_replacement(name, operands),
                    ReplacementLimit::NextOccurrence,
                )
            })
            .ok_or_else(|| unsupported_step(event))
    }
}
