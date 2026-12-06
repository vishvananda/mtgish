# Oracle Grammar 0.19.0 adoption

The MTGish adapter uses schema 240 through `oracle-ir` and `oracle-ir-contract` 0.17.0. The 0.18.0 and 0.19.0 releases contain the same 34,896 faces from Oracle snapshot `20261126100203`. The bundle checksums passed. The audit found 94 changed faces after ignoring schema version alone. The fork and upstream `25782344229859f50b63c36d2e0cc8cb1c72bebc` have byte-identical source records for the 90 changed faces they export.

The updated adapter semantically matches 60 of those 90 faces. The comparator flags the other 30, including equivalent encodings. The four changed faces absent in both MTGish exports are Exploratory Mission, “Q, Stacking the Deck,” The Borg Queen, and The Caretaker. The full comparison retained the 48 pre-existing sticker-sheet decode failures. These exports lack the face-level name the comparison loader expects.

[Schema 240 face release](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s240-g0.19.0-r4) · [Reference amendments U0264–U0275](https://github.com/vishvananda/oracle-grammar/commit/91627dc2bed7aac5b366ec0523d1b8079dbce81f) · [Upstream Source records](https://github.com/i5jb/mtgish/blob/25782344229859f50b63c36d2e0cc8cb1c72bebc/data/mtgish.lines.ron)

## MTGish parser reports

| Cards | What the current parser emits and what should change |
| --- | --- |
| Swinging Ship | `If(IsBeforeFirstCombatPhaseOfTurn, ThereIsAnAdditionalCombatPhaseWithTrigger(...))` loses the insertion point and excludes the first combat itself. Schedule the new combat immediately after the first combat, including when that combat is in progress. The active player takes the added combat. [Unfinity release notes](https://magic.wizards.com/en/news/feature/unfinity-release-notes-2022-10-07) |
| Stumpsquall Hydra | `DistributeNumberCountersOfTypeAmongAnyNumberOfPermanents` lists the Hydra and commanders as eligible. Require a counter on the Hydra when X is positive and it is still on the battlefield. The other recipients remain optional. [Commander Legends release notes](https://magic.wizards.com/en/news/feature/commander-legends-release-notes-2020-11-06) |
| Vikya, Scorching Stalwart | `ExcessDamageWasDealtThisWay` can count a planeswalker or battle. Emit `ExcessDamageWasDealtToAPermanentThisWay(IsCardtype(Creature))`. |
| Covetous Urge, Memory Leak, Never Happened, Psychic Intrusion | `ChooseAnAction` offers separate hand and graveyard branches after the reveal. A player can pick an empty branch even when the other zone contains an eligible card. Choose one nonland card from both zones together. The cards that grant a casting permission should use the actual exile result. [Throne of Eldraine release notes](https://magic.wizards.com/en/news/feature/throne-eldraine-release-notes-2019-09-20) |
| Valgavoth, Terror Eater | `ControlledByAPlayer(Other(You))` requires another controller. Use the negation of `ControlledByAPlayer(SinglePlayer(You))` so the condition includes a card that has no controller, such as a card discarded from an opponent's hand. |
| Alpha Brawl | The two damage instructions independently select the same battlefield filter. Reuse the first instruction's original set of recipients for the return damage. A prevention effect can create a creature between the instructions. A creature whose damage was prevented remains in the original set. |
| Demonlord Belzenlok | `ACardWasPutIntoHandThisWay(ManaValueIs(GreaterThanOrEqualTo(Integer(4))))` ties repetition to successful arrival in hand. Read mana value from the nonland card found by the current exile instruction. The final damage still counts cards that actually reached hand. [Commander Masters release notes](https://media.wizards.com/2023/downloads/CMM_Release_Notes/EN_MTGCMM_ReleaseNotes_20230616.pdf#page=29) |

Guff Rewrites History and Wand of Wonder both split exile and cleanup into two `EachPlayerAction` loops. The Grammar reference preserves each player's exile and following cleanup in a single iteration. The source could explicitly encode that grouping. A report should include an example where the two orders differ in play.

## Oracle Grammar reference follow-ups

- The Tenth Doctor and Kang Prime use unconditional `AddAbility` for suspend in the reference. Their source retains the printed condition via `AddAbilityIfItDoesntHaveIt`. Use the guarded operation in the reference.
- Bre of Clan Stoutarm has a hand move in both readings. Grammar puts it in the branch where the mana-value test fails. MTGish puts it after the optional cast, with a guard that the card is still exiled. An eligible card the player declines to cast is a concrete case where they disagree. Keep this open pending confirmation of the scope of “otherwise”. [Lorwyn Eclipsed release notes](https://magic.wizards.com/en/news/feature/lorwyn-eclipsed-release-notes)
- Dihada, Binder of Wills should follow the same graveyard-arrival count as U0272. A replacement can redirect cards that would go to the graveyard and reduce the number of Treasures. Valakut Exploration has the same export pattern and warrants a separate replacement-effect ruling before changing the reference. [Zendikar Rising release notes](https://magic.wizards.com/en/news/feature/zendikar-rising-release-notes-2020-09-10)
- Magus of the Will, Forgotten Cellar, Gaea's Will, and Yawgmoth's Will use an unrestricted object filter for temporary replacements printed as “a card”. Use `IsCard`, consistent with the U0275 graveyard replacements.
- The reference alternates between `ExileUntilMatches` and a singleton query into that same receipt for cast permissions on single stopping cards. Chaos Wand and Sarevok's Tome illustrate the split. The adapter preserves the stopping-card receipt in either case. Moraug's attack count also differs only by an addition of zero.

## Adapter changes

The lowerer emits a sequential exile operation that observes actual exile arrivals. It preserves the exact stopping cards for follow-up instructions and all arrivals for cleanup. It also lowers named turn-part insertion points, convoke payment counts, basic land subtypes, graveyard arrival counts, card-or-token replacements, and the sacrificed-land mana reference in Squandered Resources. Vow to Erebor's source already uses the untapped target for the pump.

Venture Forth, The Day of the Doctor, and Breaching Dragonstorm still have a singleton-versus-set difference on the stopping card. Etali, Primal Conqueror uses the aggregated committed matches, while its reference filters all exile arrivals for nonlands. Plargg and Nassari uses an exile-zone selection with an explicit exclusion, where the reference subtracts the selected object from its transition receipt. These forms warrant a canonical comparison review before reporting a parser defect.

## Oracle Grammar 0.19.1

The adapter pins `oracle-ir-contract` 0.17.1 with schema 240. The published face bundle uses the same verified Oracle snapshot. It changes 20 of 34,896 faces, all present in the fork and upstream MTGish Source. The two Source exports produce identical results for those 20 faces.

The adapter now emits an explicit suspend guard and uses destination-filtered move receipts for graveyard arrival counts. The new contract also recognizes a singleton cast read from an adjacent count-one exile stop. The revised comparisons confirm the fixes for [#50](https://github.com/vishvananda/oracle-grammar/issues/50), [#51](https://github.com/vishvananda/oracle-grammar/issues/51), [#52](https://github.com/vishvananda/oracle-grammar/issues/52), and [#53](https://github.com/vishvananda/oracle-grammar/issues/53).

Eighteen changed faces agree. Two comparison differences remain.

- **Bre of Clan Stoutarm.** The new reference and adapter both cast from the stopping-card receipt. They still differ when a player declines to cast an eligible card. The reference moves the card to hand only when the mana-value test fails. The adapter moves it to hand whenever it remains in exile after the optional cast. Wizards’ notes do not address declining the cast. Magic judge Nathan Long says the card goes to hand if a mandatory additional cost prevents the cast, and Forge applies the hand move after a declined cast. This supports the adapter’s reading. [Lorwyn Eclipsed release notes](https://magic.wizards.com/en/news/feature/lorwyn-eclipsed-release-notes) · [Nathan Long’s answer](https://www.reddit.com/r/mtg/comments/1qt4qqq/comment/o30a5k5/) · [Forge card script](https://github.com/Card-Forge/forge/blob/master/forge-gui/res/cardsfolder/b/bre_of_clan_stoutarm.txt#L6-L8)
- **Glimpse the Impossible.** Both readings count actual exile-to-graveyard arrivals for Spawn generation. The reference uses `Matching(Zone(Exile, Card, Any), InSet(receipt))` in the delayed trigger’s condition. The adapter expresses the same condition with `Zone(Exile, Card, InSet(receipt))`.

The full corpus has 33,458 semantic matches and 1,006 comparison differences, compared with 33,441 matches and 1,023 differences under 0.19.0. Sibylline Soothsayer and The Eleventh Doctor are newly flagged because their unchanged references still use shorthand for the suspend guard. Both forms preserve the guard. The 48 sticker-sheet decode errors and 384 faces absent from MTGish Source are unchanged.

[0.19.1 face bundle](https://github.com/vishvananda/oracle-grammar/releases/tag/faces-oracle-20261126100203-s240-g0.19.1-r4)
