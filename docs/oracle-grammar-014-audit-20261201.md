# Oracle Grammar 0.14.0 adoption

The published grammar uses `oracle-ir` and `oracle-ir-contract` 0.12.0,
schema 235. The face bundle keeps the 2026-11-26 Oracle snapshot. Its revised
population includes Chaos Orb and Falling Star. MTGish's frozen input still
has 33,529 records and the same Oracle JSON and Source RON checksums.

The new model adds custom subtype payloads. The Source bridge continues to
recognize fieldless values in the owned vocabulary. This restores Amass,
behold, copy effects, and other Source operands that would otherwise be lost
when the vocabulary acquires a data-carrying variant. The full frozen corpus
exports with zero lowering diagnostics. Comparing with the 0.9.0 export,
450 records have a different AST after removing the schema version.

The lowering changes include attachment lookups at resolution, counts that
include the named attacker, linked exile returns that can return multiple
cards, positive color-choice minima, and damage-source characteristic
filters. It also reads entry life from the exact object, records the first
optional payment for each land, and tests whether the matched departure
was a sacrifice. Local Source now preserves Darksteel Mutation's type
replacement and Hold for Ransom's draw recipient.

## Changed faces

The releases differ on 436 faces. Of these, 433 match record names in the
frozen inventory and were freshly parsed against that input. One matches
the exported AST exactly, 266 agree after canonicalization, and 109 agree
after ignoring presentation. The other 57 have semantic comparison
differences. The report includes the first semantic difference as well as
the first raw difference. Newly included Chaos Orb and Falling Star and
the revised De-evolve face are outside this matching slice.

Upstream MTGish comparison used fresh Source from
[edf7703](https://github.com/i5jb/mtgish/commit/edf770321d09dddfdb98946728579ceed2ed5d65)
on the same frozen input. Twenty-five affected Source records have changed
upstream since the fork's starting point. The latest Source includes new
turn-trigger variants that the fork's legacy Source reader cannot replay
directly. Individual Source rows remain useful for checking whether the
upstream parser has already corrected a given clause.

## Upstream findings

### MTGish — Hold for Ransom assigns the draw to the wrong player

The granted ability says Hold for Ransom's controller sacrifices it and
draws a card. Fresh upstream Source applies
`PlayerAction(ControllerOfPermanent(ThePermanentThatGrantedThisAbility), …)`
to the sacrifice, then emits an unqualified `DrawACard`. If Alice controls
the Aura and Bob controls the enchanted creature, Bob activates the ability
and Alice performs both actions. Apply the same `PlayerAction` to the draw.
The local template makes that change and the fresh face agrees with the
published AST.

### MTGish — Forcefield drops the damage-time unblocked condition

The next combat damage must come from the chosen creature while it is
unblocked. Fresh upstream Source chooses a creature using
`And([IsUnblocked, IsCardtype(Creature)])`, then emits
`NextTimeCombatDamageWouldBeDealtThisTurnByCreatureToRecipient(TheChosenPermanent, Player(You))`.
That replacement checks the chosen identity and omits its unblocked state.
Curtain of Light can make a chosen attacker with trample become blocked
before it deals combat damage to the defending player. Carry the unblocked
predicate on the damage event as well as on the resolution-time choice.
Oracle Grammar captures the requirement as
`AllOf(State(Unblocked), SameObject(chosen))`.
[Comprehensive Rules, 509.1h](https://media.wizards.com/2026/downloads/MagicCompRules%2020260227.pdf)

### MTGish — Preserve other card types in Monument to Perfection

Fresh upstream Source uses `SetCardtypes([Artifact, Creature])` for
Monument to Perfection as well as Darksteel Mutation. Monument becomes
an artifact creature and loses its abilities. Rule 205.1b preserves its
prior card types, so use `AddCardtypes([Artifact, Creature])` as upstream
already does for Karn's Touch. Keep the creature-subtype replacement and
ability changes. Darksteel explicitly removes other types and needs the
exact replacement. The fork's Darksteel template emits `ReplaceCardtypes`,
and its Monument template already adds the card types.
[Comprehensive Rules, 205.1b](https://media.wizards.com/2026/downloads/MagicCompRules%2020260227.pdf)

### Oracle Grammar — Compare color-indicator colors as a set

Valor's Reach Tag Team lowers to `["White", "Red"]` from MTGish and
`["Red", "White"]` in the native face export. The first semantic difference
is `/characteristics/color_indicator/0`. Both indicate the same two colors.
Canonicalize the order for semantic comparison while retaining the published
order for presentation if needed.

### Oracle Grammar — Canonicalize the combat damage source domain

Armored Transport, Marble Priest and Enchanted Being disagree on
`event.Damage.source_kind`. MTGish emits `Permanent` and the export emits
`Any`. Combat damage already requires a battlefield creature as its source,
so these two domains are equivalent here. Fold them for combat damage while
keeping the domain distinction for other damage kinds.
[Comprehensive Rules, 510.1](https://media.wizards.com/2026/downloads/MagicCompRules%2020260227.pdf)

## Remaining adapter work

The remaining differences include grouped exile return identity, payment
alternative receipts, cast-to-permanent durations, and linked player notes.
Tarmogoyf Nest is a named-token resolution gap in the adapter. Upstream
Source names `OracleToken("Tarmogoyf")` and the pinned data has that card's
definition, including its mana cost. The native face uses
`DefinedWithMana`, while the adapter emits a named recipe.

Urza's Miter and Cleansing had enough information in Source and were
corrected in lowering.

## Validation

The Go parser suite and Rust workspace tests passed. Freshly parsing the
pinned Oracle input produced 33,529 records. The fresh and frozen Source
corpora each exported 33,529 schema 235 records with zero lowering
diagnostics. Their ASTs differ only on Darksteel Mutation and Hold for
Ransom, the two Source template edits. The release comparison reports the
57 remaining differences described above.
