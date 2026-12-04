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
