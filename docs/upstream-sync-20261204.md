# MTGish 20261203.2 integration

The checked-in Oracle snapshot and Source records come from upstream
`d8521f657c4b0c19ea3644636f4cede4790e63b3`. Rebuilding the unmodified
upstream parser on the bundled Oracle input produced all 33,673 published
records byte for byte. The branch uses the Oracle Grammar 0.14.4 reference
already adopted on the fork's main branch. See the [issue 338 review](mtgish-20261203-2-review.md)
for the five cards the maintainer addressed.

## Initial validation

The merged Go parser regenerates all 33,673 records without a parser error.
Of these, 33,366 exactly match upstream Source. The remaining 307 records
need review against the fork's grammar overrides and the accompanying
semantic regressions. The Go test suite reports 39 failures.

The Rust adapter builds. The regenerated corpus has 251 records with
lowering diagnostics and two Source decoding failures. The decoding failures
are Hela, Mistress of Darkness (`SubType::Vengeance` on Dark Tutor) and
Temple of Khonshu (`LandType::Dimension`). The common lowering diagnostics
cover perpetual effects on cards in hand, conditional modal choices,
remembered upkeep subjects, enchantment type changes, and graveyard ownership
references. Every regenerated record that lowered without diagnostics also
passed IR validation.

The exact published records currently checked into the branch also give
251 lowering diagnostics by record. They have four additional decode
failures that regenerated Source avoids: Davriel, Soul Broker, Infernal
Offering, Spikeshell Harrier, and Thought Dissector.

The fork's main branch retains the previously validated snapshot. It includes
the issue 338 compatibility changes, which support both the frozen and latest
Source forms. All five issue 338 records lower without diagnostics on this
branch too.

## Adapter and parser fixes

The adapter now accepts the revised optional and required mode counts, captures
the remembered permanent at the event, and lowers the current forms for
graveyard casting, token placement, damage checks, and selected or revealed
cards. Compatibility aliases and defaulted trailing operands preserve older
Source where the two spellings have the same meaning. The fixture update list
pins 128 new spellings whose old and new records compared equal after lowering
and semantic normalization.

The Go grammar corrections update the affected records in the regenerated
corpus. The Storm Entity composition control also verifies that an entering
creature's prior spell is the spell excluded from the count. Davriel's two
Source spellings share the same offer and condition table.

### MTGish reports supported by the published records

| Card | Published behavior and requested correction |
| --- | --- |
| Abzan Beastmaster | The control filter compares `PowerIs` against the greatest toughness. Use `ToughnessIs` so a low-power creature with the greatest toughness qualifies. This remains in the published record after [#23](https://github.com/i5jb/mtgish/issues/23). |
| Noble Heritage | Protection currently lasts to the end of the controller's next turn. Use `UntilPlayersNextTurn(You)` so it expires when that turn starts. [#24](https://github.com/i5jb/mtgish/issues/24) covered when the trigger fires. |
| Puppeteer Clique | Exile is scheduled for the next end step in turn order. Use `AtTheBeginningOfPlayersNextEndStep(You)`, so entering on an opponent's turn can wait for the controller's next end step. This card also appeared in [#2](https://github.com/i5jb/mtgish/issues/2). |
| The Last Ronin | Chapter III places counters on the attacker and then grants the keywords to `Ref_TargetPermanent`. The created attack trigger declares no target. Both effects should use the attacking creature. [#71](https://github.com/i5jb/mtgish/issues/71) addressed the same reference in the counter instruction. |
| Midnight Crusader Shuttle | The tap and attack assignment read `Ref_TargetPermanent` even though the control choice occurs during resolution without a target. Read `ThePermanentGainedControlOfThisWay` for both. The actor-inheritance discussion in [#240](https://github.com/i5jb/mtgish/issues/240) concerned a separate downstream interpretation. |
| The Bloodbile Swarm | The exile reads `EachCardInGraveyards(Trigger_ThoseGraveyardCards)`. Each trigger concerns the one sacrificed or discarded card. Use its actual destination object, as in `ExileTriggeredCard([])`, for both events. |
| Summon: Magus Sisters | The Defense mode puts the shield counter on its target and omits its separate life gain. Append `GainLife(Integer(3))` to that mode's action list. [#3](https://github.com/i5jb/mtgish/issues/3) covered the target count in the Fight mode. |
| Thought Dissector | The published sacrifice is unguarded. Keep the placement and controller's sacrifice inside the branch where an artifact was revealed, and put the remaining cards into the graveyard outside the branch. The fork already has that guard. [#174](https://github.com/i5jb/mtgish/issues/174) covered the actor who sacrifices it. [Card text](https://static.mtgsalvation.com/cards/darksteel/10819-thought-dissector) |

Greatbow Doyen is handled by the adapter's established source and recipient
references. The upstream pair uses different aliases for those roles.
Alloy Golem uses the linked battlefield color effect in the fork. Its color
choice is made as it enters. Both cases are tracked as Source compatibility
work.

Oracle Grammar 0.15.0's published faces show the expected behavior in all
eight rows above. In particular, the Bloodbile Swarm reads the destination of
the single triggering move, and the Defense mode of Magus Sisters gains life.
[Verified face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s236-g0.15.0-r3)

### Shared Oracle IR coverage

- **Hela, Mistress of Darkness // Dark Tutor** needs the `Vengeance` spell
  subtype. The Source layout also has a Vengeance face whose cast and
  resolution behavior needs representation before this record can export.
  [Published card face](https://commanderview.app/card/7750d4bb-0463-43fd-bdf3-a14271cace20)
- **Temple of Khonshu** checks whether its controller controls a Dimension.
  Source encodes `IsLandType(Dimension)`. Oracle IR has the generic
  `SubType::Dimension` spelling, while the shared `LandType` enum has no
  matching value. The fork emits a plain subtype check, matching the native
  0.15.0 face. The raw upstream row still needs the shared land-type spelling
  or a neutral Source subtype predicate.
  [Published card face](https://ww-w.mtg.wtf/card/mdd/288/Temple-of-Khonshu)

## Current validation

Using the committed parser and lowering changes, all 33,673 records parse
successfully. Compared with the initial integration, 60 established
land-type predicates change Source spelling and export byte-equivalent typed
cards. Ten other records changed Source.

| Corpus | Source decode failures | Lowering diagnostics by record |
| --- | ---: | ---: |
| Exact upstream `20261203.2` export | 2 | 62 |
| Source regenerated with the fork's grammar | 1 | 56 |
| Previously validated `20261001.1` export through the new adapter | 1 | 0 |

Every record that lowered without diagnostics also passed IR validation.
Hela is the sole decode failure in regenerated Source. The older snapshot's
remaining failure is the Last Rites discard form, which reverses the order
of two typed arguments.

The final Go suite has 26 failing top-level tests, down from 39. The
remaining tests include historical Source assertions and grammar-audit
reviews that still need reconciliation. All 21 focused Rust tests pass.
The full Rust run before the final subtype spelling change passed 1,609
tests, failed nine and ignored ten. The nine are corpus-wide coverage checks
and older producer snapshot comparisons. A separate doc-test run passes.
The latest snapshot stays on this integration branch while these gates
remain open.

## Continued validation

The next pass supports explicit tails counts, repeated modes with a zero
minimum, distinct scalar damage targets, compound payments, linked exile
ability grants, and additional damage and zone references. Danse Macabre
reads the pre-sacrifice toughness of the controller's own creature from
the multiplayer receipt. Taii Wakeen checks the damaged creature's
toughness at the damage event. Moment of Reckoning keeps repeatable modes
and a range of zero to four. Zoraline pays mana and life in one transaction
and ties the reflexive trigger to that payment.

Six records change in regenerated Source. The checked-in upstream snapshot
continues to provide the original Source for comparison.

| Card | Published Source | Fork correction |
| --- | --- | --- |
| Boiling Earth | The awaken branch declares one permanent target and reads `Ref_TargetPermanent2`. | Read `Ref_TargetPermanent` in the damage-and-awaken template. |
| Judgment of Alexander | The reflexive prevention body uses a generic permanent reference. | Use `WouldDealDamage_DamageSourceAsPermanent` for the creature that would have dealt the prevented damage. |
| Kroxa, Titan of Death's Hunger | The resolution instruction encodes the required discard as a cost. | Batch the discard as an effect and apply the life loss according to each opponent's actual discard receipt. An opponent with no nonland discard still loses life. |
| Starving Revenant | The draw and life loss both count a scry result. The preceding action is surveil. | Use `TheNumberOfCardsSurveilledOnTopOfLibraryThisWay` for both amounts. |
| Stronghold Gambit | The producer uses an ordinary hand choice followed by reveal. | Use the existing secret hand choice and then reveal the collected choices. This keeps the selections private until the reveal step. |
| Transcendent Archaic | The discard condition treats a draw receipt as an ordinary move with a player argument. | Check that the optional draw actually produced one or more cards before discarding two. |

The released Oracle Grammar 0.15.0 face for Danse Macabre indexes the
unfiltered multiplayer sacrifice result. It needs the controller's share
of that result. Its Zoraline face emits separate mandatory mana and life
payments after the optional decision. The fork uses one composite cost.
The Baki's Curse face and the fork both lower to one instruction per
recipient. An exact shared representation needs a simultaneous damage
batch with a recipient-dependent amount. Quarum Trench Gnomes likewise
needs a transformation of only the white components of a mana event.
Preserve a nonwhite component when a Plains produces both white and
nonwhite mana in one event.
[Oracle Grammar 0.15.0 face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s236-g0.15.0-r3)

Kharasha Foothills required collecting tokens from each optional
creation into one delayed exile trigger. Moving the trigger into the
player loop would create separate delayed triggers.

| Corpus | Decoding failures | Lowering failures |
| --- | ---: | ---: |
| Exact published `20261203.2` Source | 2 | 33 |
| Fork regeneration of all 33,673 records | 1 | 21 |
| Frozen `20261001.1` Source | 1 | 0 |

Every record without a lowering diagnostic passed IR validation. Hela
still needs the shared `Vengeance` subtype. Last Rites still needs a
compatibility reader for the frozen positional form. The other remaining
regenerated records are Banescale Serpent, Bribe Taker, Duplicant,
Enter the Eternities, Etali, Primal Garden, Jhoira, Weatherlight Corsair,
Kharasha Foothills, Nihiloor, Prophet of the Planeswalker, Quarum Trench
Gnomes, Remnants of Beleren, Salvaged Imitations, Signal the Clans,
Spirit of Resilience, Sylvan Library, Szat's Will, The Mimeoplasm,
Thunderous Debut, Treacherous Urge, Turf War, and Zara, Renegade Recruiter.

The three current modal forms have coverage in the corpus fixture, and
the affected Rust fixture tests pass. The remaining full-suite failures
come from the published corpus and historical Source comparisons.

## Remaining December lowering cases

The next regeneration still parses all 33,673 records and changes four
Source rows. Sylvan Library applies each life payment to the specific
selected card. Thunderous Debut reveals its chosen cards in either branch
and moves them only to the destination determined by bargain. Treacherous
Urge and Zara keep the entry and its follow-up inside the optional
placement, with a public reveal for Treacherous Urge and a private look
for Zara.

The typed lowerer now handles Kharasha Foothills with one delayed trigger
and the gathered creation receipt. Nihiloor's reflexive targets read both
the player assigned to the tap and the tapped creature. Enter the
Eternities keys its draft to the printing's external catalog and uses
the direct exile arrival for the token's name, colors, and loyalty.

| Corpus | Decoding failures | Lowering failures |
| --- | ---: | ---: |
| Exact published `20261203.2` Source | 2 | 17 |
| Fork regeneration of all 33,673 records | 1 | 2 |
| Frozen `20261001.1` Source | 1 | 0 |

Duplicant must select the latest **matching** card exiled with this
ability. If a later linked exile is a noncreature card in exile, an
earlier linked creature card still supplies the characteristics.
Quarum Trench Gnomes replaces only white mana from the qualifying Plains
and preserves the other mana produced by the same event. These need
shared Oracle IR support.

Hela // Dark Tutor is a *Marvel: Darkhold Destiny* preview scheduled
for April 9, 2027. The verified November 26, 2026 Scryfall snapshot
contains it under Oracle ID `203f6f4a-1cf5-4ddc-b60f-676832eeff6b`.
Oracle Grammar's release manifest explicitly excludes that ID. The
exclusion came from the audited population based on an older MTGish
revision and has no card-specific reason recorded in the manifest.
MTGish emits the printed `Vengeance` subtype. Both the pinned Oracle IR
and current Oracle Grammar lack that subtype, and Avenger handling
needs a shared contract for the graveyard-only spell face.
[Population manifest](https://github.com/vishvananda/oracle-grammar/blob/276c591e/releases/oracle-source.json#L688)
[Wizards preview announcement](https://magic.wizards.com/en/news/announcements/marvel-darkhold-destiny-emerges-april-2027)

## Shared IR for the two remaining lowering cases

The schema 237 adapter lowers Duplicant's characteristic effects from the
most recent creature card still in its linked exile. Its condition tests
whether any linked creature card is in exile. Quarum Trench Gnomes uses
a mana-production replacement scoped to the targeted Plains and changes
each white mana it would produce to colorless.

This integration branch pins the shared schema commit for reproducible
builds while Oracle Grammar's released crates and face bundle are on
schema 236. Oracle Grammar's branch includes both native parse and print
changes and retains the older wire descriptors.
[Shared schema commit](https://github.com/vishvananda/oracle-grammar/commit/da3bd5c5d71b6e5f66df039c6d7d51eca9576d98)
[Duplicant in the Comprehensive Rules](https://media.wizards.com/2026/downloads/MagicCompRules%2020260417.pdf#page=212)
[Quarum Trench Gnomes rulings](https://www.mtgsalvation.com/cards/legends/1600-quarum-trench-gnomes)

| Corpus checked with schema 237 | Source decode failures | Lowering failures | IR validation failures |
| --- | ---: | ---: | ---: |
| Fork regeneration of all 33,673 records | 1 | 0 | 0 |
| Exact published `20261203.2` Source | 2 | 15 | 0 |
| Frozen `20261001.1` Source | 1 | 0 | 0 |

The single decode failure in the fork regeneration is the Hela preview.
The unchanged raw export also has the Temple of Khonshu decoding failure.
The frozen export retains the Last Rites positional decoding failure.

## Published Source compatibility and removed parser overrides

The decoder and lowerer now accept the original December Source for Greatbow
Doyen, Judgment of Alexander, Stronghold Gambit, Transcendent Archaic,
Treacherous Urge, and Zara, Renegade Recruiter. The regression fixture copies
those six rows verbatim from the upstream export. The parser rules for all
six are back to their upstream forms.

The hand effects retain the public reveal or private look, and run the
entry follow-ups only after the chosen card reaches the battlefield.
Stronghold Gambit keeps all choices hidden until the reveal pass.
Transcendent Archaic checks the actual result of the optional draw before
discarding. Greatbow Doyen and Judgment of Alexander use the roles encoded
by their enclosing damage events.

Another 31 records regenerate byte for byte as upstream Source. Davriel's
named offer and condition selectors use the table in the adapter. The
Midnight Crusader Shuttle override keeps the target-reference correction
and uses upstream's actor binding. These 32 additional changes yield
equivalent Oracle IR. Nine match directly and 23 match after semantic
normalization. The regenerated corpus has 350 records with Source different
from the published export.

| Corpus | Source decode failures | Lowering failures | IR validation failures |
| --- | ---: | ---: | ---: |
| Exact published `20261203.2` Source | 2 | 9 | 0 |
| Fork regeneration of all 33,673 records | 1 | 0 | 0 |

All 399 focused Rust tests passed. The Go suite retains the same 25
failing top-level tests as the previous regeneration. The restored Davriel
rule passes its Source check and the literal audit has a review for the
symbolic form.

## Filed defects and Alloy Golem

The raw export's eight remaining lowering failures are tracked upstream.

| Card | MTGish issue |
| --- | --- |
| Boiling Earth | [#361](https://github.com/i5jb/mtgish/issues/361) |
| Midnight Crusader Shuttle | [#362](https://github.com/i5jb/mtgish/issues/362) |
| The Last Ronin | [#363](https://github.com/i5jb/mtgish/issues/363) |
| Starving Revenant | [#364](https://github.com/i5jb/mtgish/issues/364) |
| Sylvan Library | [#365](https://github.com/i5jb/mtgish/issues/365) |
| Thought Dissector | [#366](https://github.com/i5jb/mtgish/issues/366) |
| The Bloodbile Swarm | [#367](https://github.com/i5jb/mtgish/issues/367) |
| Kroxa, Titan of Death's Hunger | [#368](https://github.com/i5jb/mtgish/issues/368) |

Oracle Grammar tracks Alloy Golem's color layer and Kroxa's simultaneous
discard and receipt binding.
[Alloy Golem #43](https://github.com/vishvananda/oracle-grammar/issues/43) ·
[Kroxa #44](https://github.com/vishvananda/oracle-grammar/issues/44)

The adapter lowers `CDA_Color(TheChosenColor)` to a characteristic-defining
`ChosenColor` change. The characteristic test reads the original published
Alloy Golem row. Restoring the upstream parser template changes only that
record in regeneration, and the result matches upstream Source exactly.

## Oracle Grammar 0.16.0

The adapter pins the published `oracle-ir` and `oracle-ir-contract` 0.14.0
crates and the 0.16.0 schema 237 face bundle. The release uses the same
November 26 Oracle snapshot and adds both Hela // Dark Tutor faces. The
adapter keeps the MTGish `Avenger` layout as a namespaced extension so
consumers can distinguish Vengeance from Adventure.

The two IR proposals from the earlier Git dependency were developed
against a different schema 237 candidate. The release has neither form.
The released adapter retains the Source rules as explicit lowering gaps
for Duplicant's latest matching linked creature and Quarum Trench Gnomes'
color-specific mana substitution.

[0.16.0 face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s237-g0.16.0-r4)
[Duplicant reference fix](https://github.com/vishvananda/oracle-grammar/issues/45)
[Quarum Trench Gnomes reference fix](https://github.com/vishvananda/oracle-grammar/issues/46)

All ten new or changed faces since 0.15.0 agree semantically, including
both Hela faces, the draw/discard, object-payment, and discard-characteristic
updates, and Alloy Golem. Nine match after canonicalization. Kroxa matches
after presentation normalization as well.

| Source corpus | Records | Decode failures | Strict lowering failures | Unified validation failures |
| --- | ---: | ---: | ---: | ---: |
| Fork regeneration | 33,673 | 0 | 2 | 0 |
| Exact published MTGish `20261203.2` | 33,673 | 1 | 10 | 0 |

The fork regeneration has the two reported shared IR gaps. The exact
MTGish export also retains the eight previously filed parser defects and
Temple of Khonshu's `IsLandType(Dimension)` decode failure.

## Oracle Grammar 0.17.0

The adapter and reference bundle now use published schema 238. The snapshot
and face population are unchanged from 0.16.0. Of the 34,896 exported
faces, Duplicant and Quarum Trench Gnomes are the two whose IR changed
apart from the schema version.

Duplicant lowers to the latest linked creature that remains in exile.
Quarum Trench Gnomes replaces the white units of the original mana
production event. The released model supports both operations.

Temple of Khonshu now decodes its original MTGish
`IsLandType(Dimension)` predicate. The Source land-type vocabulary
accepts that spelling and lowers it to the generic `Dimension` subtype.
This also removes the parser workaround for the land-type predicate.

[0.17.0 face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s238-g0.17.0-r4)

| Source corpus | Records | Decode failures | Strict lowering failures | Unified validation failures |
| --- | ---: | ---: | ---: | ---: |
| Fork regeneration | 33,673 | 0 | 0 | 0 |
| Exact published MTGish `20261203.2` | 33,673 | 0 | 8 | 0 |

The eight published Source failures are exactly MTGish issues 361–368.
Both changed faces match the reference semantically. All 35 focused Rust
tests pass.

The 61 restored land-type Source spellings export identical IR after
accounting for the schema version. In the separate 34,896-face reference
audit, Duplicant and Quarum Trench Gnomes are the only faces that change
comparison status. The 996 pre-existing semantic mismatches have the same
first reported difference. The same 48 exports fail typed import and the
same 384 face identities are absent from the MTGish input.

## Oracle Grammar 0.18.0

The adapter uses the schema 239 face bundle and the published 0.16.0
model and contract crates. The face population and Oracle snapshot stay
the same. Source lowering now emits the consolidated base-stat, subtype,
play-permission, damage, prevention, redirection, and mana-unit forms.
It prepares resolution choices at the operation that uses them and
preserves the movement receipts used by subsequent effects.

The new player payment batches cover the opponents' damage or sacrifice
offers, Rottenmouth Viper's repeated offers, and Stench of Evil's land
payments before damage. Channel uses the repeatable life-for-mana special
action. The changed payment and Channel faces present in the input agree
semantically with the bundle.

All 33,673 regenerated records decode, lower, and validate. The exact
published MTGish export has no decode or validation failures and keeps
only the eight previously reported strict lowering failures.

The 34,896-face comparison has the same semantic verdict for every face
as the 0.17.0 audit. It includes 33,468 matches, 996 existing semantic
differences, 48 failed typed imports, and 384 missing MTGish identities.

The released subtype coalescer deduplicates across adjacent additions.
A duplicate inside the first addition can survive in synthetic input.
[Oracle Grammar #49](https://github.com/vishvananda/oracle-grammar/issues/49)

The Rust tests compare tagged JSON and RON from the same MTGish release,
using the historical fixtures to select cards and sticker sheets. The
ordered-zone audit checks the exact fork parser repairs for MTGish
#364–366, and the historical IR assertions account for the current
discard predicates and retarget defaults.
The Rust workspace passes 1,627 tests with ten opt-in tests ignored.

[0.18.0 face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s239-g0.18.0-r4)
