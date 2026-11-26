// Included in the typed source adapter so token bodies share ordinary ability,
// query, cost, and expression lowering, rather than a second semantic language.
fn predefined_tokens() -> std::result::Result<
    &'static std::collections::BTreeMap<String, source::CreatableToken>,
    Diagnostic,
> {
    static RECIPES: std::sync::OnceLock<
        std::result::Result<std::collections::BTreeMap<String, source::CreatableToken>, String>,
    > = std::sync::OnceLock::new();
    RECIPES
        .get_or_init(|| {
            let mut tokens = std::collections::BTreeMap::new();
            for (i, line) in include_str!(concat!(env!("OUT_DIR"), "/token_definitions.ronl"))
                .lines()
                .enumerate()
            {
                let source::OracleCard::TokenDefinition { name, token } = ron::from_str(line)
                    .map_err(|e| format!("predefined-token record {}: {e}", i + 1))?
                else {
                    return Err("predefined-token catalog contains another record layout".into());
                };
                if tokens.insert(name, token).is_some() {
                    return Err("duplicate predefined-token definition".into());
                }
            }
            Ok(tokens)
        })
        .as_ref()
        .map_err(|message| invalid(message))
}

impl Context {
    fn copy_exceptions(&self, effects: &source::TokenCopyEffects) -> Result<Vec<CopyException>> {
        let inspected = crate::inspect::value(effects)
            .map_err(|_| invalid("copy exceptions do not serialize"))?;
        match self.term("TokenCopyEffects", &inspected) {
            Some(term) => crate::copying::from_source(&[term]).map_err(|e| invalid(&e)),
            None => Err(unsupported(effects)),
        }
    }

    fn token(&self, value: &source::CreatableToken, depth: usize) -> Result<TokenSpec> {
        use source::CreatableToken as S;
        if depth > 64 {
            return Err(invalid("recursive token definition"));
        }
        let named_recipe = match value {
            S::BloodToken => Some("Blood Token"),
            S::ClueToken => Some("Clue Token"),
            S::FishToken => Some("Fish Token"),
            S::FoodToken => Some("Food Token"),
            S::GoldToken => Some("Gold Token"),
            S::JunkToken => Some("Junk Token"),
            S::LanderToken => Some("Lander Token"),
            S::MapToken => Some("Map Token"),
            S::MutagenToken => Some("Mutagen Token"),
            S::OctopusToken => Some("Octopus Token"),
            S::PowerstoneToken => Some("Powerstone Token"),
            S::IncubatorToken => Some("Incubator Token"),
            S::ShardToken => Some("Shard Token"),
            S::TreasureToken => Some("Treasure Token"),
            S::VibraniumToken => Some("Vibranium Token"),
            S::WalkerToken => Some("Walker Token"),
            S::HeartwoodToken => Some("Heartwood Token"),
            S::VirtuousRoleToken => Some("Virtuous Role Token"),
            S::WickedRoleToken => Some("Wicked Role Token"),
            S::YoungHeroRoleToken => Some("Young Hero Role Token"),
            S::CursedRoleToken => Some("Cursed Role Token"),
            S::MonsterRoleToken => Some("Monster Role Token"),
            S::RoyalRoleToken => Some("Royal Role Token"),
            S::SorcererRoleToken => Some("Sorcerer Role Token"),
            S::OracleToken(name) => Some(name.as_str()),
            _ => None,
        };
        let copy = |recipe| TokenSpec {
            amount: Expr::Constant(1),
            words: TokenWords::CreatingEffect,
            recipe,
        };
        match value {
            S::TokenFromCopy => {
                self.primitive("CreatableToken", value)
                    .ok_or_else(|| unsupported(value))?;
                return Ok(copy(TokenRecipe::Copy {
                    object: ObjectRef::Earlier {
                        what: EarlierObjects::CopiedSpell,
                        by: None,
                    },
                    exceptions: vec![],
                }));
            }
            S::TokenCopyOfCommander(effects) => {
                let you = self.player(&source::Player::You)?;
                return Ok(copy(TokenRecipe::CopyOne {
                    objects: ObjectSet::AnyZone(ObjectFilter::AllOf(vec![
                        ObjectFilter::State(ObjectState::Commander),
                        ObjectFilter::OwnedBy(PlayerSet::One(you)),
                    ])),
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfEachCardInLibrary(cards, effects) => {
                return Ok(copy(TokenRecipe::CopyEach {
                    objects: self.private_cards(
                        EventZone::Library,
                        PlayerSet::All,
                        self.library_filter(cards)?,
                    ),
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfPermanent(object, effects) => {
                return Ok(copy(TokenRecipe::Copy {
                    object: self.object(object)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfExiledCard(card, effects) => {
                return Ok(copy(TokenRecipe::Copy {
                    object: self.exiled_card(card)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfGraveyardCard(card, effects) => {
                return Ok(copy(TokenRecipe::Copy {
                    object: self.grave_card(card)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfDiscardedCard(card, effects) => {
                return Ok(copy(TokenRecipe::Copy {
                    object: self.hand_card(card)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfSpell(spell, effects) => {
                return Ok(copy(TokenRecipe::Copy {
                    object: self.spell(spell)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfEachPermanent(objects, effects) => {
                return Ok(copy(TokenRecipe::CopyEach {
                    objects: self.objects(objects)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfEachExiledCard(cards, effects) => {
                return Ok(copy(TokenRecipe::CopyEach {
                    objects: self.exile_cards(cards)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfEachGraveyardCard(cards, effects) => {
                return Ok(copy(TokenRecipe::CopyEach {
                    objects: self.grave_cards(cards)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfAPermanent(objects, effects) => {
                return Ok(copy(TokenRecipe::CopyOne {
                    objects: self.objects(objects)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfAnExiledCard(cards, effects) => {
                return Ok(copy(TokenRecipe::CopyOne {
                    objects: self.exile_cards(cards)?,
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfNamedCard(name, effects) => {
                return Ok(copy(TokenRecipe::CopyNamed {
                    name: name.clone(),
                    exceptions: self.copy_exceptions(effects)?,
                }))
            }
            S::TokenCopyOfACardAtRandom(cards) => {
                let inspected = crate::inspect::value(cards)
                    .map_err(|_| invalid("oracle filter does not serialize"))?;
                let Some(cards) = self.term("CardsInOracle", &inspected) else {
                    return Err(unsupported(value));
                };
                return Ok(copy(TokenRecipe::CopyAtRandom { cards }));
            }
            _ => {}
        }
        if let S::OracleToken(name) = value {
            if !predefined_tokens()?.contains_key(name) {
                return Ok(TokenSpec {
                    amount: Expr::Constant(1),
                    words: TokenWords::Rules,
                    recipe: TokenRecipe::Named(name.clone()),
                });
            }
        }
        if let Some(name) = named_recipe {
            let recipe = predefined_tokens()?
                .get(name)
                .ok_or_else(|| invalid("missing parsed predefined-token recipe"))?;
            let mut token = self
                .token(recipe, depth + 1)
                .map_err(|e| e.at(format!("predefined[{name:?}]")))?;
            token.words = TokenWords::Rules;
            return Ok(token);
        }
        match value {
            S::NumberTokens(n, inner) | S::NumberTokensForEach(n, _, inner) => {
                let mut token = self.token(inner, depth + 1)?;
                let mut amount = self.number(n)?;
                if let S::NumberTokensForEach(_, each, _) = value {
                    amount = Expr::multiply(amount, self.number(each)?);
                }
                token.amount = Expr::multiply(amount, token.amount);
                return Ok(token);
            }
            _ => {}
        }
        let (name, pt, colors, supertypes, card_types, subtypes, rules) = match value {
            S::Token(c, s, t, sub, rules) => (TokenName::FromSubtypes, None, c, s, t, sub, rules),
            S::TokenWithPT(pt, c, s, t, sub, rules) => {
                (TokenName::FromSubtypes, Some(pt), c, s, t, sub, rules)
            }
            S::NamedToken(name, c, s, t, sub, rules) => {
                (TokenName::Explicit(name.clone()), None, c, s, t, sub, rules)
            }
            S::NamedTokenWithPT(name, pt, c, s, t, sub, rules)
            | S::NamedTokenWithPTAndWithCopyEffects(name, pt, c, s, t, sub, rules, _) => (
                TokenName::Explicit(name.clone()),
                Some(pt),
                c,
                s,
                t,
                sub,
                rules,
            ),
            _ => return Err(unsupported(value)),
        };
        let chosen_color = matches!(colors, source::TokenColorList::TheChosenColor);
        let chosen_creature_type = matches!(subtypes, source::TokenSubtypes::TheChosenCreatureType);
        let colors = match colors {
            source::TokenColorList::Colorless | source::TokenColorList::TheChosenColor => {
                Vec::new()
            }
            source::TokenColorList::AllColors => vec![
                ManaColor::White,
                ManaColor::Blue,
                ManaColor::Black,
                ManaColor::Red,
                ManaColor::Green,
            ],
            source::TokenColorList::Colors(colors) => colors
                .iter()
                .map(|c| match c {
                    source::SimpleColor::White => ManaColor::White,
                    source::SimpleColor::Blue => ManaColor::Blue,
                    source::SimpleColor::Black => ManaColor::Black,
                    source::SimpleColor::Red => ManaColor::Red,
                    source::SimpleColor::Green => ManaColor::Green,
                })
                .collect(),
            source::TokenColorList::ColorsOfPermanent(_) => return Err(unsupported(colors)),
        };
        let subtypes = match subtypes {
            source::TokenSubtypes::SubtypesList(subtypes) => subtypes.clone(),
            source::TokenSubtypes::TheChosenCreatureType => vec![],
            source::TokenSubtypes::AllBasicLandTypes => vec![
                source::SubType::Plains,
                source::SubType::Island,
                source::SubType::Swamp,
                source::SubType::Mountain,
                source::SubType::Forest,
            ],
        };
        let power_toughness = pt
            .map(|pt| -> Result<_> {
                Ok(match pt {
                    source::PT::PT(p, t) => {
                        (Expr::Constant((*p).into()), Expr::Constant((*t).into()))
                    }
                    source::PT::ManualPT(p, t) => (self.number(p)?, self.number(t)?),
                    source::PT::PTX(p, t, n) => {
                        let n = self.number(n)?;
                        let component = |v: &source::PTXValue| match v {
                            source::PTXValue::Integer(n) => Expr::Constant((*n).into()),
                            source::PTXValue::X => n.clone(),
                        };
                        (component(p), component(t))
                    }
                })
            })
            .transpose()?;
        let mut abilities: Vec<Ability> = rules
            .iter()
            .enumerate()
            .map(|(i, rule)| {
                self.fresh()
                    .ability(rule)
                    .map_err(|e| e.at(format!("definition.abilities[{i}]")))
            })
            .collect::<Result<_>>()?;
        // What the token copies is read from the cards as it is made, in this scope.
        let mut abilities_of = None;
        if let S::NamedTokenWithPTAndWithCopyEffects(.., effects) = value {
            if !matches!(effects, source::TokenCopyEffects::NoTokenCopyEffects) {
                let (name, operands) = self
                    .primitive("TokenCopyEffects", effects)
                    .ok_or_else(|| unsupported(value))?;
                abilities_of = crate::semantics::reduce_token_abilities(&operands);
                if abilities_of.is_none() {
                    abilities.push(Ability::Primitive { name, operands });
                }
            }
        }
        Ok(TokenSpec {
            amount: Expr::Constant(1),
            words: TokenWords::CreatingEffect,
            recipe: TokenRecipe::Defined(TokenDefinition {
                name,
                colors,
                chosen_color,
                chosen_creature_type,
                supertypes: supertypes.clone(),
                card_types: card_types.clone(),
                subtypes,
                power_toughness,
                abilities,
                abilities_of,
            }),
        })
    }

    /// The dedicated Source action in the quoted ability implies a link to
    /// this creation's exiled card. Capture it outside the fresh ability scope;
    /// an outer payment/result must never appear in the quoted program.
    fn linked_token_arrival(&self, tokens: &[TokenSpec], mut entry: BattlefieldArrival) -> Result<BattlefieldArrival> {
        use crate::visit::{Walk, Visitor};
        #[derive(Default)]
        struct Link(bool);
        impl Visitor for Link {
            fn object_set(&mut self, objects: &ObjectSet) -> bool {
                self.0 |= matches!(objects, ObjectSet::CreationLinkedCards(ObjectRef::Source));
                true
            }
        }
        let needs: Vec<_> = tokens.iter().map(|token| {
            let mut link=Link::default(); token.walk(&mut link); link.0
        }).collect();
        if needs.iter().any(|v| *v) {
            if !needs.iter().all(|v| *v) {
                return Err(invalid("mixed linked and unlinked token recipes require separate creation batches"));
            }
            let card = self.exiled_card(&source::CardInExile::TheCardExiledThisWay)?;
            entry.states.push(BattlefieldState::LinkExiledCards(ObjectSet::InZone {
                objects: Box::new(ObjectSet::One(card)), zone: EventZone::Exile,
            }));
        }
        Ok(entry)
    }

    fn token_entry(&self, flags: &[source::TokenFlag]) -> Result<EntrySpec> {
        let mut entry = EntrySpec::default();
        for (i, flag) in flags.iter().enumerate() {
            match flag {
                source::TokenFlag::EntersTapped => entry.tapped = true,
                source::TokenFlag::EntersWithACounter(kind) => entry
                    .counters
                    .push((crate::counter::lower(kind)?, Expr::Constant(1))),
                source::TokenFlag::EntersWithNumberCounters(amount, kind) => entry
                    .counters
                    .push((crate::counter::lower(kind)?, self.number(amount)?)),
                source::TokenFlag::EntersAttacking => entry.states.push(EntryState::Attacking {
                    player: None,
                    or_planeswalker: false,
                }),
                source::TokenFlag::EntersAttackingPlayer(p) => {
                    entry.states.push(EntryState::Attacking {
                        player: Some(self.player(p)?),
                        or_planeswalker: false,
                    })
                }
                source::TokenFlag::EntersAttackingPlayerOrPlaneswalkerControlledBy(p) => {
                    entry.states.push(EntryState::Attacking {
                        player: Some(self.player(p)?),
                        or_planeswalker: true,
                    })
                }
                source::TokenFlag::EntersBlockingAttacker(p) => {
                    entry.states.push(EntryState::Blocking(self.object(p)?))
                }
                source::TokenFlag::EntersAttachedToPermanent(p) => {
                    entry.states.push(EntryState::AttachedTo(self.object(p)?))
                }
                source::TokenFlag::EntersAttachedToAPermanent(p) => entry
                    .states
                    .push(EntryState::AttachedToChosen(self.filter(p)?)),
                source::TokenFlag::EntersAttachedToPlayer(p) => entry
                    .states
                    .push(EntryState::AttachedToPlayer(self.player(p)?)),
                _ => {
                    let (name, operands) = self
                        .primitive("TokenFlag", flag)
                        .ok_or_else(|| unsupported(flag).at(format!("entry[{i}]")))?;
                    entry.states.push(crate::semantics::reduce_entry_flag(name, operands));
                }
            }
        }
        Ok(entry)
    }
}
