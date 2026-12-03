# Oracle Grammar 0.14.4 adoption

Oracle Grammar 0.14.4 publishes 34,894 unique faces from the same 2026-11-26
Oracle snapshot. Four dungeon faces were added. Comparison of provider IDs,
face indices, statuses, and readings found zero changes to existing faces.
The AST stays on schema 235 and the comparison contract advances to 0.12.1.
The MTGish Oracle JSON and Source RON fixtures retain their pinned checksums.
[Face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s235-g0.14.4-r3)

## Declined Source changes

| Card | Result |
|---|---|
| Boltbender | The turn-face-up ability has zero targets to change. The native AST explicitly excludes it. Both forms leave the same targets available under rule 115.7d. [#326](https://github.com/i5jb/mtgish/issues/326#issuecomment-7313209683) |
| Psychic Battle | The restriction can live on the trigger, but it must examine the **cause** of the target change. The current Source filter examines the spell or ability whose targets were chosen. A Lightning Bolt retargeted by Psychic Battle would still pass that filter. The published face drops the guard altogether. The remaining work is to express a cause exclusion that also permits ordinary target announcements. [#326](https://github.com/i5jb/mtgish/issues/326#issuecomment-7313209683) |
| Harsh Mentor | A permanent's battlefield scope is implicit in Source under rule 109.2. Lowering now carries it into the explicit AST filter. The fork also imports upstream's separate correction from `ManaAbility` to `NonManaAbility`. [#327](https://github.com/i5jb/mtgish/issues/327#issuecomment-7367681604) |
| Seshiro the Anointed Avatar | The adapter now excludes both the battlefield and the stack from the ownership-based `CardEffect`. The separate permanent and spell clauses use control. [#327](https://github.com/i5jb/mtgish/issues/327#issuecomment-7367681604) |
| Coin of Fate | The battlefield return now reads the unchosen portion of the opponent's selection pool and checks that those cards are still in exile. This preserves the identity of “the other” even if a replacement keeps the chosen card in exile. [#329](https://github.com/i5jb/mtgish/issues/329#issuecomment-7367743343) |
| Retribution | Lowering subtracts the actual sacrifice from the legal target group before placing the counter. This matches the released reading. If no sacrifice can happen, that reading leaves both legal targets in the set. Whether “the other” names one creature in the two-Assault-Suit case remains open. Wizards' Assault Suit ruling identifies the required choice when another eligible creature exists. [#329](https://github.com/i5jb/mtgish/issues/329#issuecomment-7367743343) [Commander Masters release notes](https://magic.wizards.com/en/news/feature/commander-masters-release-notes) |
| Cultural Exchange | Lowering now exchanges the two selected creature sets. It previously kept just the second set and paired it with that set's controller. The Source sequence carries both selections, so the fix belongs in the adapter. [#329](https://github.com/i5jb/mtgish/issues/329#issuecomment-7367743343) |
| Great Intelligence's Plan | The opponent chooses the branch and discards if they choose that branch. The spell's controller decides whether to cast for free and uses their own hand. Lowering now keeps those roles distinct. [#336](https://github.com/i5jb/mtgish/issues/336#issuecomment-7367754824) |

The fork also imports the accepted battlefield controller filter for The
Muckslinger Gang from #327 and the explicit “another” exclusion for This Is How
It Ends from #328. For the latter, the named owner still makes the
villainous choice and performs either of its actions.
[Upstream MTGish update](https://github.com/i5jb/mtgish/commit/407e7d64c91c8ceb805b57189c7ab4f6e3fdde26)

The shared nonmana condition also corrects Battlemage's Bracers,
Illusionist's Bracers, Rings of Brighthearth, and Kurkesh, Onakke Ancient.
The first three agree with the native faces. Kurkesh's native reading still
omits the battlefield domain. For example, its trigger should exclude the
channel ability of Moonsnare Prototype in hand. The fork carries the domain
through `AbilityOfAPermanent`. [Comprehensive Rules 109.2](https://media.wizards.com/2026/downloads/MagicCompRules%2020261106.pdf)

The contract also resolves the prior audit's color-indicator ordering and
combat-damage source-domain differences. All four control faces now agree
after semantic comparison.

## Newly included dungeon faces

Lost Mine of Phandelver agrees after canonicalization. The other three face
comparisons expose existing adapter differences.

- Runestone Caverns in Dungeon of the Mad Mage allows playing the moved cards.
  The native reading explicitly requires the cards to have arrived in exile.
- Throne of the Dead Three in Undercity gives hexproof to the first object
  returned by the move. The native reading also requires that object to be on
  the battlefield after the move.
- Oubliette in Tomb of Annihilation uses a simultaneous sacrifice batch. The
  native reading first chooses distinct permanents across the three type
  requirements and then sacrifices the selected set.

## Corpus verification

The frozen and freshly parsed corpora each export 33,529 records with zero
lowering diagnostics. The frozen AST export changes on 109 records compared
with 0.14.0, including shared permanent-ability, card-effect, and villainous
choice forms. A fresh parse changes seven Source records from the previous
fresh parse through the three imported templates.
