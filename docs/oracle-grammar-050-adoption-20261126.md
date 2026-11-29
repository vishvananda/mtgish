# Oracle Grammar 0.5.0 adoption and reference triage

The published Grammar 0.5.0 face bundle uses schema 193, with oracle-ir 0.4.0
and oracle-ir-contract 0.4.1. We verified the manifest and all five asset
checksums. The adoption uses the existing 20261001.1 MTGish Oracle input.
The bundle likewise uses the same November 12 Oracle epoch as its predecessor.
[Published face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261112220158-s193-g0.5.0-r1)

## Comparison

The tagged adapter ledger adds 112 amendment groups covering 244 faces. A
schema-aware check migrates the immutable reference and applies its recorded
changes with their original-value checks. It compares fresh MTGish Source
lowering against those amended cards by record and face name. The earlier
amendments are checked in the same run, for 1,224 selected faces.

The updated adapter agrees on all 980 earlier faces and 20 of the 244
newly amended faces. The 224 remaining differences reflect the comparison
against our pinned MTGish input. All 33,529 records in that input export
without lowering diagnostics.

The initial attribution covered all 244 newly amended faces. It attributed
160 faces to upstream Source and identified 41 with adapter work still open.
The upstream Source checked in that audit agreed on 21 faces and fixed at
least one amended clause on 13, including some of those full agreements. The
[per-face results](oracle-grammar-050-adoption-20261126.proof.json) include
the comparison state and ledger IDs.

The release also has 164 unique, 57 refused, and 23 ambiguous outcomes for
those same 244 identities. Its duplicate-name art-series faces have distinct
record identities. Refused and ambiguous outcomes supply no expected
unique IR. The explicitly reviewed amendment ledger supplies the expected
values for this audit. [Adapter ledger](https://github.com/vishvananda/oracle-grammar/blob/ccfcb8487a84df790f0177fcdf939f0721fefbdd/adapters/mtgish/updates.json)

## MTGish lowering

- **Earnest Fellowship and Tam, Mindful First-Year.** Resolve “its own colors”
  against the object receiving the granted ability.
- **Bludgeon Brawl.** Within the granted Equipment ability, the referenced
  artifact is the source of that ability. The equipped creature remains the
  recipient of its pump.
- **Glyph of Reincarnation.** Filter the destruction receipt to actual
  battlefield-to-graveyard transitions and use the departing incarnation to
  find the historical controller. Gather distinct legal returns and move all
  chosen cards together.
- **Kadena’s Silencer and Summary Dismissal.** “Counter each ability” uses an
  ability population on the stack.
- **The Argent Etchings, Glistening Dawn, and Progenitor Exarch.** The Source
  constructor gives the repetition count before the amount to incubate.
- **Mordenkainen.** Emit the hand/library exchange and subsequent shuffle as
  ordered instructions.
- **Dead Ringers.** “Either one is a color the other isn’t” compares the two
  complete color sets. Having at least one color in common is insufficient.
- **Teferi, Hero of Dominaria.** “Under two cards” lowers to the constant
  position three from the top.

For Sacred Boon and Scars of the Veteran, upstream already moved the delayed
trigger to the correct resolution scope. The fork imports those two Source
changes and lowers the delayed count to the accumulated receipt from the
exact shield it installed. This preserves the trigger when zero damage is
prevented and accumulates multiple prevention events. [MTGish #144](https://github.com/i5jb/mtgish/issues/144)

After the initial audit, upstream clarified that `ControlsMorePermanentsThanEachPlayer`
selects the unique leader from its player population. The comparison operand
in Oracle IR excludes the candidate when computing the maximum. Lowering applies
this to Damping Engine, Thoughtbound Primoc, and Wild Mammoth, and accepts the
older explicit exclusion used by Peer Pressure. [MTGish #310](https://github.com/i5jb/mtgish/issues/310#issuecomment-7263858045)

## Confirmed Source changes to report

The following cases were checked against the actual Source exported by current
upstream MTGish at commit 4f6512cf. Each row states the change at the
Source boundary.

| Ledger | Card | Current Source and required change |
| --- | --- | --- |
| U0077 | Lizard, Connors’s Curse | The type change adds Creature and keeps existing card types. Set the card type to Creature, as the effect is worded. |
| U0078 | Blinkmoth Urn | The trigger uses the artifact controller's first main phase. Use each player's first main phase. |
| U0078 | Cheering Crowd | The counter offer names the phase player, but the resulting mana is given by an unqualified AddManaRepeated. Give the mana to that phase player. |
| U0078 | Cruel Reality | The sacrifice payer is the enchanted player, but the fallback loss of life has no player operand. Apply it to the same enchanted player. |
| U0078 | Sleep | The untap restriction uses each object's controller and a tap receipt. Apply it during the targeted player's next untap step, to the creatures named by the tap instruction even if they were already tapped. |
| U0079 | Anya, Merciless Angel | The indestructible condition compares against half that opponent's current life total. Use their starting life total, as the pump condition now does following #94. |
| U0079 | Endless Detour | The graveyard mode targets only a card in the caster's graveyard. Allow a card in any graveyard and retain the owner's choice of destination. |
| U0080 | Not Forgotten | The graveyard-to-library action is also used when the owner picks top or bottom. Supply the spell's controller as the chooser for this card and keep the destination as the owner's library. |
| U0080 | The Cyber-Controller | The milled-card move has no controller operand. Set the face-down creatures' battlefield controller to the ability controller. |
| U0082 | Oko, the Trickster | The prevention shield protects the target creature that Oko copied. Put the shield on Oko itself. |
| U0085 | Menagerie Curator | The trigger compares names against cards in your library. Compare creature types against creature cards in that library. |
| U0083 | Decree of Annihilation | The battlefield exile intersects Artifact, Creature, and Land. Exile the union of those three card types. |
| U0083 | Jackdaw Savior | The graveyard target allows a mana value equal to the dying creature's. Require a strictly lesser mana value. |
| U0083 | Katsumasa, the Animator | The 1/1 effect applies when the target is a Vehicle. Apply it when the target is not a Vehicle. |
| U0083 | Mentor’s Guidance | The copy condition requires all six qualifying classes of permanent. Require any of the six. |
| U0083 | Slime Against Humanity | Both counts intersect the Ooze subtype with the card name. Count each owned card that is an Ooze or has the specified name. |
| U0084 | Elder Brain | The exile permission uses a free cast. Keep ordinary casting costs and allow mana of any color to be spent on them. |
| U0084 | Expensive Taste | The exile action has an empty flag list. Exile both cards face down, as the subsequent look permission already assumes. |
| U0084 | Sheoldred’s Assimilator | Conjuring the duplicate is mandatory after a successful exile. Let the ability controller decline the conjure. |
| U0084 | Wheel of Misfortune | SecretlyChooseANumber lacks the nonnegative bound. Restrict each choice to zero or greater. |
| U0084 | Whispersteel Dagger | The casting permission adds an exile replacement. Keep the graveyard cast and any-color spending permission without that replacement. |
| U0085 | Evolving Adaptive | The entering creature's toughness is compared to the Adaptive's power. Compare toughness to toughness. |
| U0086 | Benevolent Blessing | The retained attachments can be controlled by anyone. Restrict the already-attached Aura and Equipment exception to the Aura ability's controller. |
| U0086 | Grand Ossuary | The distributed-counter target filter accepts creatures controlled by anyone. Restrict it to creatures controlled by the player distributing the counters, who last controlled the creature that died. |
| U0086 | Mirror of the Forebears | The copy target has the chosen creature type but can be controlled by anyone. Require the activating player to control it. |
| U0086 | Olag, Ludevic’s Hubris | The counter count uses TheExiledCards without the card-type conjunct. Count only creature cards exiled with this permanent. |
| U0086 | Purging Scythe | The minimum is calculated among creatures, but the permanent choice only tests toughness. Require a creature in the choice too. |
| U0086 | Tamanoa | The damage trigger accepts any noncreature source. Require one controlled by the ability controller. |
| U0086 | Trial of Agony | The pair may be controlled by any single player. Require that common controller to be an opponent. |
| U0087 | Boltbender | The ability's target-changing population includes itself. Exclude the resolving ability from the eligible spells and abilities. |
| U0087 | Harsh Mentor | The ability source is filtered by card type. Also restrict it to permanents on the battlefield. |
| U0087 | Molten Lavamancer | Noncombat damage can trigger on any turn. Require the ability controller's turn. |
| U0087 | Psychic Battle | The event excludes abilities from all permanents named Psychic Battle. Exclude target changes made by Psychic Battle's effect, regardless of the original spell or ability whose targets change. |
| U0087 | Seshiro the Anointed Avatar | The owned-card effect uses the same CardEffect form as text that excludes only the battlefield. Encode the stack exclusion explicitly so spells use only the separately scoped controller effect. |
| U0087 | Nicol Bolas, Dragon-God | The copied loyalty-ability population includes Nicol Bolas. Exclude the source from the planeswalkers that contribute abilities. |
| U0088 | Emissary of Grudges | The retarget condition checks only for targets that are permanents you control. Also accept a spell or ability that targets you. |
| U0088 | Holy Frazzle-Cannon | The second counter placement includes the equipped creature if it shares a type with itself. Exclude that creature from the second placement. |
| U0088 | Noble Banneret | The pump branch covers all creatures with the noted name. Apply that part of the pump to the creatures the Banneret's controller controls. |
| U0088 | Orzhov Advokist | The counter recipient only has a creature filter. Restrict each participating player's choice to a creature that player controls. |
| U0088 | Penregon Besieged | The value comparison uses opponents' creatures, but the choice itself only tests toughness. Require an opponent-controlled creature in the choice too. |
| U0088 | The Muckslinger Gang | The battlefield effect omits control by the Gang's controller. The owned-card effect also needs an explicit stack exclusion, as on Seshiro the Anointed Avatar. |
| U0088 | This Is How It Ends | The villainous-choice shuffle filter omits “another.” Exclude the original target. |
| U0089 | Coveted Falcon | The attack trigger joins ownership and lack of control with Or. Require both. |
| U0089 | Focus Fire | X counts objects that are both creatures and Spacecraft. Count the union of the two types among objects the caster controls. |
| U0089 | Providence of Night | The spell filter requires multicolored in addition to hybrid mana. Copy spells with hybrid mana regardless of how many colors the spell has. |
| U0091 | Scrap Trawler | The return filter allows equal mana values. Require a strictly lesser mana value. |
| U0091 | Vraska, Betrayal’s Sting | The poison guard includes players already at nine. Use strict less-than to preserve the printed condition. |
| U0092 | Blood Clock | The trigger player pays life and their permanents are eligible for return, but the action leaves the chooser implicit. Have the trigger player choose the permanent. |
| U0092 | Fraying Line | The rope recipient is restricted to the upkeep player's creatures, but the placement leaves the chooser implicit. Give the choice to that player. |
| U0092 | Glimmervoid Basin | The spell-copy action leaves its actor implicit. Have the player who cast the original spell make the copies. |
| U0092 | Infernal Genesis | The upkeep trigger accepts each player, but the mill and token actions are unqualified. Give both actions to the player whose upkeep triggered it. |
| U0093 | Coin of Fate | The battlefield return selects both cards exiled by the cost. Return only the one the opponent did not choose for the library. |
| U0093 | Cultural Exchange | The exchange reads only the most recent creature selection. Pass both separately chosen sets into the exchange. |
| U0093 | Jilt | The kicked damage source is the bounced creature. Deal the damage from Jilt. |
| U0093 | Orim’s Thunder | The kicked damage source is the destroyed permanent. Keep its mana value for the amount and deal the damage from Orim's Thunder. |
| U0094 | Canyon Vaulter | Both saddle and crew events can trigger outside the controller's main phase. Require that main phase for either event. |
| U0094 | Reckless Velocitaur | Both saddle and crew events can trigger outside the controller's main phase. Require that main phase for either event. |
| U0094 | Ria Ivor, Bane of Bladehold | The prevention shield lasts through the turn and can apply in a later combat. Limit it to the combat in which it was created. |
| U0094 | Valiant Farewell | The delayed leaves-the-battlefield trigger has no turn limit. Expire the trigger at the end of this turn. |
| U0095 | Expedited Inheritance | Exiling from the damaged creature's controller's library is mandatory. Let that controller decline the exile. |
| U0095 | Expose the Culprit | The second mode exiles every qualifying face-up creature. Let the caster choose any number of them. |
| U0095 | Taigam, Master Opportunist | The exiled card gains suspend unconditionally. Grant it only if the card lacks suspend. |
| U0095 | Trade Secrets | The spell controller must draw four cards. Let that player draw up to four each time the sequence runs. |
| U0096 | Arvinox, the Mind Flail | The permission to cast permanent spells from exile lacks the any-color mana permission. Apply that permission to casts made through this effect. |
| U0096 | Opal-Eye, Konda’s Yojimbo | The first activated ability prevents the selected source's damage. Redirect that damage to Opal-Eye instead. |
| U0096 | Soundwave, Superior Captain | The named token recipes omit the Legendary supertype. Include it on both Ravage and Laserbeak. |
| U0097 | Desynchronization | The return filter uses IsHistoric. Negate it while keeping the nonland restriction. |
| U0097 | Karakyk Guardian | Hexproof is granted when the creature has dealt damage. Grant it while the creature has yet to deal damage. |
| U0097 | Oyaminartok, Polar Werebear | Hexproof is granted when Oyaminartok has dealt damage. Grant it while Oyaminartok has yet to deal damage. |
| U0097 | Palladia-Mors, the Ruiner | Hexproof is granted after Palladia-Mors has dealt damage. Grant it while Palladia-Mors has yet to deal damage. |
| U0098 | Dispersal | The greatest mana value is chosen from nonland permanents. Compare against all permanents that opponent controls while retaining a nonland restriction on the object returned. |
| U0098 | Lethal Throwdown | Both additional cost options sacrifice any creature. Require a modified creature for the option that draws a card. |
| U0098 | Might Makes Right | The maximum is computed among creatures, but the control test includes noncreatures with that power. Use the qualifying creatures for both. |
| U0098 | Monument to Perfection | The land-type/name condition lacks the explicit Land conjunct on the nine-name count. Keep that predicate as in the search rule. |
| U0098 | The Peregrine Dynamo | The targeted ability can be from the Dynamo itself. Require another legendary noncommander source. |
| U0098 | Tidus, Yuna’s Guardian | The second target can be the first creature again. Require a distinct creature as the counter recipient. |
| U0098 | Zinnia, Valley’s Voice | SpellsCastGainAbility uses AnySpell. Limit the offspring grant to creature spells. |
| U0100 | Barroom Brawl | The copy goes to the second target's controller. Bind the copy to the opponent to the spell controller's left, even if that target is now illegal. |
| U0100 | Jhoira, Weatherlight Corsair | The life loss sits in the opponent's reveal action. Assign the life loss to Jhoira's ability controller and keep the other revealed cards in the opponent's library. |
| U0100 | Kynaios and Tiro of Meletis | The final draw tests only whether the player took the land action. Restrict the draw to opponents who declined. |
| U0100 | Okaun, Eye of Chaos | The coin-win trigger watches only its controller's wins. Trigger when any player wins a coin flip. |
| U0100 | Reality Shift | The manifest library operand is You, even though the performer is the exiled creature's controller. Use that creature's last controller for the library owner too. |
| U0100 | Zndrsplt, Eye of Wisdom | The coin-win trigger watches only its controller's wins. Trigger when any player wins a coin flip. |
| U0101 | Hama, the Bloodbender | The exile filter joins noncreature and nonland with Or. Require both. |
| U0103 | Amy’s Home | The exiled card gains suspend unconditionally. Grant it only if the card lacks suspend. |
| U0103 | Bre of Clan Stoutarm | The move to hand is outside the conditional and runs even when casting was available. Put the move inside the otherwise branch. |
| U0103 | Guidelight Pathmaker | The move to hand follows the low-mana-value conditional. Put the move to hand in the otherwise branch and keep the shuffle after both branches. |
| U0104 | Sleuth Instructor | The self and other-permanent events become separate abilities, and the second has no lifetime limit. Combine the events in one trigger with a shared once-only limit. |
| U0104 | Volo, Guide to Monsters | The two matching clauses compare colors. Compare creature types in both clauses. |
| U0105 | Aegis Angel | The indestructible effect ends only when the Angel leaves. End it when the resolving player ceases to control the Angel. |
| U0105 | Kyodai, Soul of Kamigawa | The indestructible effect ends only when Kyodai leaves. End it when the resolving player ceases to control Kyodai. |
| U0105 | Thancred Waters | The indestructible effect ends only when Thancred leaves. End it when the resolving player ceases to control Thancred. |
| U0106 | Dispatch | Source chooses between exile and tap. Tap the target first on every resolution, then exile it if metalcraft applies. |
| U0107 | Mordant Dragon | The trigger's target filter accepts any creature. Restrict it to creatures controlled by the player dealt combat damage. |
| U0108 | Nephilim Epochal | The pump count excludes Nephilim Epochal from every affected creature's count. Exclude each creature from its own count. |
| U0111 | Court of Vantress | The nonmonarch branch uses NoCopyEffects. Retain the current triggered ability on the copy. |
| U0112 | Legion’s End | Other battlefield creatures are selected by controller and type. Also require that they share the original target’s name. |
| U0114 | Malik, Grim Manipulator | SecretlyChooseAPermanent restricts the controller only. Restrict the choices to creatures. |
| U0115 | Tunnel Ignus | The intervening condition counts any previously entering permanent. Require another land entering under that player’s control. |
| U0116 | Chandra’s Phoenix | The red planeswalker branch accepts AnyPlayer. Restrict recipients to opponents, as in the red spell branch. |
| U0117 | Thirsting Axe | The intervening condition is true when the equipped creature dealt combat damage to a creature. Negate that condition. |
| U0118 | Vhati il-Dal | The same effect applies both SetPower and SetToughness. Offer one choice at resolution and apply its corresponding change. |
| U0119 | Gilded Ambusher | The damage follows the entire opponent loop and uses an out-of-scope opponent. Deal damage separately inside each opponent's iteration, using only the cards that opponent exiled. |
| U0120 | Urge to Feed | Counters are placed on the spell’s original target in proportion to the number tapped. Put one +1/+1 counter on each Vampire tapped this way. |
| U0121 | Urza, Lord Protector | The meld requirement tests for a creature named The Mightstone and Weakstone. Use artifact in the ownership and control test. |
| U0122 | Hex, Kellan’s Companion | The battlefield check for exile is nested inside the branch where Hex is in exile. Run that check after the perpetual pump. |
| U0123 | Yuna’s Decision | A single choice with an “or” filter permits at most one card total. Permit up to one creature card and up to one land card from hand in the same resolution. |
| U0127 | Enigma Sphinx Avatar | The library-bottom move follows the optional play unconditionally. Guard the move on declining or being unable to play the found card. |
| U0129 | Highcliff Felidar | The maximum power is calculated among the opponent’s creatures, but choice membership is tested only by power. Require a creature controlled by that opponent in the choice filter too. |
| U0133 | Retribution | The counter placement still addresses both original targets. Exclude the creature sacrificed by the preceding action. |
| U0135 | Sinister Concierge | The suspend grant follows only the target exile. Include the source exiled as the cost and restrict both cards to those without suspend. |
| U0136 | Systems Override | The delayed counter removal is registered whenever the target is a Spacecraft. Also require that the preceding counter placement happened. |
| U0137 | Thunderous Debut | In the bargained branch the creature cards go onto the battlefield without a reveal step. Reveal the selected cards before the bargain-dependent destination. |
| U0139 | Unlucky Cabbage Merchant | Putting the Merchant on the bottom and shuffling happen even when the search is declined. Put both instructions inside the successful search branch. |
| U0141 | Glen Elendra | The second target's controller filter uses any damage this combat. Qualify it with combat damage, matching the first target condition. |
| U0144 | Lucy MacLean, Positively Armed | The draw tests whether the copy action happened. Also require the player who created the copy to be an opponent. |
| U0148 | Breeches, the Blastmaker | The coin flip follows MayCost unconditionally. Guard the flip and its reflexive outcomes on payment of the optional artifact sacrifice. |
| U0149 | Turf War | The chooser is the attacking creature's controller, and the land filter uses that same player. Keep that chooser and select among the damaged player's contested lands. |
| U0150 | Unexpected Results | Returning the resolving spell is unconditional within the land branch. Include the return in the same optional action as putting the revealed land onto the battlefield. |
| U0152 | Animate Dead | The lost ability is ordinary creature enchant, even though the original granted permission is for creature cards in graveyards. Use the graveyard-card domain for the removed ability as well. |
| U0154 | Cybership | The face-down move has no input for the library owner or destination controller. Name the damaged player’s library and the Vehicle ability controller as the battlefield controller. |
| U0156 | Ertai Resurrected | The destroy mode uses ControllerOfDestroyedPermanent. Read the original target’s controller independently of whether destruction succeeds. This is separate from the up-to-one correction in #40. |
| U0157 | Death in Heaven | The final chapter's battlefield move lacks the controller operand. Put the creatures onto the battlefield under the Saga ability controller's control. |
| U0157 | Great Intelligence’s Plan | The villainous choice belongs to the target opponent, but the second option also inherits that actor. Let the spell's controller cast a spell from their own hand in that option. |
| U0158 | Angelic Aberration | The sacrifice condition reads current power and toughness. Use base power and base toughness. |
| U0158 | Iridian Maelstrom | The destroy filter selects creatures that are all colors. Select creatures that are missing at least one color. |
| U0159 | High Score | The controller's qualifying permanent is filtered by its power alone. Require that permanent to be a creature. |
| U0159 | Disciples of the Inferno | The replacement effect checks the source is noncreature but omits “you control.” Add the damage source's controller condition. |
| U0159 | Minas Tirith Garrison | The untapped Human tap offer can select another player's permanent. Require Humans controlled by the ability controller. |
| U0159 | Primal Empathy | The controller's qualifying permanent is filtered by its power alone. Require that permanent to be a creature. |
| U0159 | Shaun, Father of Synths | The copy target's controller is filtered as Other(You). Require a creature you control, with the existing exclusion for Shaun. |
| U0159 | Szat’s Will | The Thrull count asks for the greatest power among exiled permanents. Take that maximum among the creature cards actually exiled from opponents' graveyards. |
| U0159 | Éomer of the Riddermark | The controller's qualifying permanent is filtered by its power alone. Require that permanent to be a creature. |
| U0160 | Hope-Ender Coatl | After offering payment, Source counters the spell unconditionally. Counter it only if the spell’s controller declines or cannot pay. |
| U0160 | Essence Leak | The granted ability reads the mana cost of HostPermanent. Use ThisPermanent, the permanent that gained the ability and that the same ability can sacrifice. |
| U0160 | Ogre Geargrabber | AttachPermanentToPermanent takes the attacker first and the Equipment second. Reverse those operands to attach the Equipment to the attacker. |
| U0161 | Katara, Water Tribe’s Hope | The activated ability preserves the nonzero-X restriction only. Also require the activating player to be the active player. |
| U0161 | Tifa, Martial Artist | The extra-combat guard tests for the first combat of the current turn. Also require it to be the ability controller's turn. |
| U0162 | Fumble | The attachment filter tests what is attached after the bounce. Test what was attached to the target before it moved. |
| U0162 | Murderous Spoils | The Equipment filter tests what is attached after the destruction attempt. Read the historical attachment relation to that target. |
| U0164 | Radagast the Brown | Both library-inspection branches require the revealed card to share a creature type. Negate that filter. |
| U0165 | Amped Raptor | WasCastFromTheirHand permits any caster’s own hand. Require the triggered ability’s controller as both the caster and the hand owner. |
| U0166 | Swine Rebellion | The branch predicates count Boar permanents. Count the distinct names among those Boars. |
| U0167 | Gyrus, Waker of Corpses | The graveyard target power comparison allows equality. Use a strict less-than comparison. |
| U0168 | Faith’s Shield | Fateful hour grants protection to the player's permanents only. Also grant that player protection from the chosen color until end of turn. |
| U0169 | Jeweled Bird | The ante-to-graveyard move also selects Jeweled Bird itself. Exclude the source from the player's other ante cards. |
| U0170 | Haktos the Unscarred | FromManaValue uses EqualTo(TheChosenNumber). Use NotEqual to represent protection from every other mana value. |
| U0171 | Orcish Mine | The damage recipient is ControllerOfDestroyedPermanent. Capture the enchanted land’s controller independently of whether destroying the land succeeds. |
| U0172 | Jasmine Boreal of the Seven | The blocker predicate applies only to creatures controlled by Jasmine’s controller. Apply it to any potential blocker with abilities. |
| U0175 | Wilhelt, the Rotcleaver | The death trigger tests HasAbility(Decayed). Negate that condition. |
| U0176 | Ent’s Fury | The pump uses Ref_TargetPermanent2. Use Ref_TargetPermanent1, the creature controlled by the caster. |
| U0177 | Richlau, Headmaster | The target is selected before the optional payment. Make the artifact target part of a reflexive trigger created by the payment. |
| U0178 | Summoner’s Sending | The counter condition tests whether any qualifying card was exiled this turn. Check the mana value of the creature card exiled by this payment. |
| U0179 | Guild Summit | The tap population includes all untapped Gates. Restrict it to Gates controlled by the ability controller. |
| U0180 | Coalition Construct | The battlefield perpetual effect includes the source. Exclude the source from the “other creatures” population. |
| U0181 | Berserker’s Frenzy | The high-roll branch encodes choosing how creatures block. Use the existing form for choosing both which creatures block and how they block. |
| U0188 | North Star | The once-limited effect contains a CastASpell action. Encode one optional use of a mana-spending substitution, limited to the spell’s mana cost. Casting timing, eligibility and additional costs stay ordinary. The type/color wording was previously addressed in #64. |

Some remaining differences have already been addressed in upstream Source.
Sarulf now uses “less than or equal,” Artificial Evolution now names creature
type words, and Dreamshackle Geist, Hullbreaker Horror, Ravager Wurm, Satsuki
and Ertai now use Modal_ChooseUptoOne. Viewpoint Synchronization now places
two of the found cards on the battlefield, Whiskervale Forerunner now
includes the off-turn move into hand, Dose of Dawnglow negates the main-phase
condition, Volcano Hellion uses the unpreventable damage action, and
Technomancer now selects from the controller's graveyard. These changes
belong in the upstream refresh, with remaining lowering differences checked
separately.
[Current upstream Source](https://github.com/i5jb/mtgish/blob/4f6512cfb08500617b6304ae1b5baf131f158a12/data/mtgish.lines.ron)

Anya's indestructible condition still needs the correction made to its pump.
Earlier reports on Animate Dead, Hama, Harsh Mentor, and Summoner's Sending
concern other clauses on those cards. [MTGish #94](https://github.com/i5jb/mtgish/issues/94)

## Remaining adapter work with a correct Source operand

This table records the starting audit. The [lowering follow-up](oracle-grammar-050-lowering-20261126.md)
resolves these cases and records the Source corrections.

| Ledger | Card | Lowering to revisit |
| --- | --- | --- |
| U0078 | Bamboozle | The reveal names the target player's library and the next two steps name the chooser. Retain that library owner for the graveyard and library destinations. |
| U0078 | Paradox Haze | The trigger names the enchanted player's first upkeep. The extra upkeep should remain in that turn, even when the Aura's controller differs. |
| U0079 | Lord of the Forsaken | The Source graveyard-mana constructor is emitted for “from your graveyard.” Retain that owner in the spending restriction. |
| U0079 | The Council of Four | WhenAPlayerDrawsTheirNthCardDuringTheirTurn names a draw during the drawing player's own turn. Restrict it to the active player. |
| U0079 | Underworld Cerberus | The return is wrapped in a per-player Source action. Read the graveyard belonging to that iteration's player. |
| U0080 | Hinder | The distinct counter action preserves the library owner, but lowering gives that player the top-or-bottom choice. Give the choice to Hinder's controller. |
| U0082 | Flames of Moradin | The conjure action refers to the nontoken artifacts actually destroyed. Read those departures from the destroy receipt. |
| U0082 | Karona, False God Avatar | The Source explicitly distinguishes the first and second random choices. Preserve both references in the exchange. |
| U0082 | Keen Duelist | Source identifies the player associated with each reveal. Bind each life-loss amount to the other player's reveal receipt. |
| U0082 | Technomancer | Current Source supplies an explicit graveyard owner and total-mana-value constraint. Lower that constrained selection and move instead of relying on the earlier mill receipt. |
| U0082 | Three Tree Battalion | The Source pump specifically names the card conjured onto the battlefield. Read the duplicate's receipt and retain the selected original separately. |
| U0084 | Cunning Azurescale | SecretlyChooseLibraryFilter names a secret choice. Preserve the secret flag. |
| U0084 | Divining Dive | SecretlyChooseLibraryFilter names a secret choice. Preserve the secret flag in the Omen ability too. |
| U0084 | Torment of Hailfire | The cost constructor supplies two alternatives. Lower them as alternatives in each iteration. |
| U0087 | Corpse Appraiser | ACardWasExiledThisWay describes an actual move into exile. Read the exile outcome rather than assuming the targeted card moved. |
| U0087 | Ever-Watching Threshold | AttackingPlayerPassesFilter narrows the check to the opponent who triggered the ability. Preserve that attacking-player binding. |
| U0088 | Chef’s Kiss | TargetsOnlyASinglePermanentOrPlayer distinguishes this spell from one targeting a single stack object or graveyard card. Retain that target-kind restriction. |
| U0094 | Elesh Norn, Mother of Machines | Source supplies the set of abilities controlled by opponents. Lower that set through the suppress-trigger replacement rather than losing its filter. |
| U0095 | Hag of Ceaseless Torment | EachPlayerMayCostOrFallback supplies alternative costs. Keep the alternatives as a choice rather than a combined cost. |
| U0095 | Heroes’ Hangout | The first mode uses its choice action to identify one exiled card. Emit the choice and linked play permission without a second empty cost. |
| U0098 | Spy Network | LookAtEachFaceDownPermanent explicitly requires face-down objects. Preserve that state predicate on the inspection population. |
| U0100 | Otaria | EachCardInGraveyardEffect names You as the graveyard owner. Keep that owner in the scope of the granted flashback. |
| U0102 | Emissary’s Ploy | The Source choice is the numeric range from one through three. Include the interior option, two. |
| U0102 | Michelangelo, Improviser | PutACardAndOrACardFromHandOnBattlefield names two category-specific choices. Preserve both category limits. |
| U0102 | Perforating Artist | The Source cost alternatives are choices. Preserve the choice between sacrificing and discarding. |
| U0102 | Polygraph Orb | The Source cost alternatives are choices. Preserve the choice between discarding and sacrificing. |
| U0125 | Break Expectations | RevealTheCardPutInHandThisWay follows a spellbook draft. Bind the reveal to the draft result. |
| U0126 | Eivor, Wolf-Kissed | The named Source action explicitly accepts one of either or both card types. Enforce one Saga and one land maximum, instead of treating both filters as a single population. |
| U0128 | Gruesome Menagerie | Source supplies three mana-value filters. Preserve a separate choice in each named group. |
| U0130 | Mind Spike | NoCardsWereRevealedThisWay reads the original observation. Lower it using the observation receipt. |
| U0131 | Nature Demands an Offering | OwnedAPermanentChosenThisWay follows the four-type loop. Collect the chosen objects from every iteration. |
| U0132 | Rally the Horde | Source repeats three exile steps and asks for all nonlands exiled this way. Count the receipts of all three steps across repetitions. |
| U0134 | Share the Spoils | The top-of-library exile belongs to the player whose play permission is used. Preserve the affected player through the nested permission body. |
| U0138 | Two Streams Facility | SwapWordChoice is distinct from the opening unrestricted choice. Branch on each player's previous word and set it to the other one. |
| U0142 | Green Slime | Source checks that a permanent’s ability was countered and names that permanent. Preserve the source-of-ability check and receipt. |
| U0143 | Itazura, Lingering Wick | PutAnExiledCardIntoOwnersHand selects an exiled card. Limit the choice to cards still in exile after the optional cast. |
| U0145 | Mindclaw Shaman | RevealHandAndPlayerMayCastASpellFromAmongThemWithoutPaying names an explicit reveal before the casting permission. Emit the reveal first. |
| U0146 | Oversimplify | Both actions name the same per-player scope, with the counter action selecting that player's token. Lower them together to preserve the binding between each player, their token, and the permanents they controlled. |
| U0151 | Nicol Bolas, God-Pharaoh | The exile template names the first matching nonland. Use that stopping card for the free cast. |
| U0151 | Stolen Goods | The exile template names the first matching nonland. Use that stopping card for the free cast. |
| U0157 | Rootcoil Creeper | The Source graveyard-mana constructor is emitted for “from your graveyard.” Retain that owner in the spending restriction. |

A mismatch in the prepared comparison can reflect another part of the card
than the amendment being reviewed. Attribution follows the printed rule,
current Source, and lowering at the amended operand. Counts are by face,
and a face can appear in more than one group.
