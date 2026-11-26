# MTGish upstream rebase review

The staging branch starts at upstream `4f6512cf` and carries the net changes
from the previous fork head, `e8faef56`. Their common ancestor is `153451e4`.
This brings all 31 upstream commits into the branch, including the
`20261124.1` export. The fork's published head still points to the previous
verified producer.

## Source changes

I parsed the same October Oracle, token, dungeon, and extra-card input using
the upstream grammar. I compared the results by Source layout and card name
against the common ancestor and the previous fork.

| Fork changes relative to the common ancestor | Records |
| --- | ---: |
| Upstream and fork emit identical Source | 1,169 |
| Upstream still emits the ancestor's Source | 408 |
| Both changed Source and emit different results | 476 |
| Total | 2,053 |

These are parse comparisons. The 408 include representational changes such as
grouping characteristic-defining power and toughness, alongside rules fixes.
The 476 include alternate spellings, changed operands, and fixes that still
need review. Exact agreement covers Razor Boomerang, Toralf's Hammer,
Aladdin's Lamp, and Ambergris, Agent of Law.

The rebase uses upstream's equivalents and limits the remaining overlay to
rules and validators that are still distinct. It retains fixes for the
following groups.

- Dropped effects and qualifications, including haste on Portent of Betrayal
  and the life-gain multiplier on Fracturing Gust. Upstream had already
  changed some examples, including Act of Treason. [MTGish #2](https://github.com/i5jb/mtgish/issues/2)
- Optional target counts, including Abandon the Post, and minimum counts for
  “one or two” targets, including Abzan Charm. [MTGish #3](https://github.com/i5jb/mtgish/issues/3)
- Controller upkeep for Apathy, Dance of the Dead, Paralyze, and Paroxysm.
  [MTGish #304](https://github.com/i5jb/mtgish/issues/304)
- The Island controller's choice on Snowfall, the speed floor on Spikeshell
  Harrier, and conditional sacrifice on Thought Dissector.

The fork also owns the Rust lowering and comparison with published Oracle
Grammar faces, plus grammar audits, semantic regression fixtures, and
portable IR exports. Those are consumer and verification code. The canonical
AST remains owned by Oracle Grammar.

## Validation

The grammar and pinned Source reader are evolving independently. The Go
producer can build and parse all 33,673 upstream records with no parse failures. In the fresh
output 33,243 records match upstream exactly. Of the 430 that differ, 419
match the previous fork exactly. The Rust library and tests
type-check, including conversion of upstream's grouped card-type and
creature-type additions. All 21 focused Rust tests passed. The full Go suite
still flags 39 tests, including old
exact-Source assertions and the reviewed audit evidence tied to the earlier
grammar. The refreshed grammar needs semantic comparison against the pinned
published faces before its exports can replace the verified producer's
artifacts.

The compatibility scan reads 33,670 of the 33,673 candidate records. The
remaining three use new Source
vocabulary for Hela, Mistress of Darkness (`Avenger` / `Vengeance`), Rise from
the Nether (`MindlessOne`), and Temple of Khonshu (`Dimension`). These need
representation or an explicit capability result at the shared IR boundary.
Of the 33,670 readable records, 206 emit lowering diagnostics. These include
193 records with the same named identity as a record in the previous fork.
Common new forms include modal choices, remembered objects in turn triggers,
and perpetual effects on individual cards in hand.
The checked-in RON, JSON, and pretty RON remain the coherent upstream export
on this staging branch while the new producer output is validated separately.

## Ignore policy

The parser loads `grammars/ignore.json5` and filters exact top-level card
names before parsing or applying a requested subset. The list is curated in
the repository. It groups spoiler-season work under “In-progress” and
deliberate exclusions under categories such as physical-action cards,
playtest cards, and Un-set cards. The November 17 data refresh explicitly
listed the Star Trek cards it was holding. [Parser filter](https://github.com/i5jb/mtgish/blob/4f6512cfb08500617b6304ae1b5baf131f158a12/go_mtg_parser/main.go#L794-L821) · [November 17 refresh](https://github.com/i5jb/mtgish/commit/5edc7a2b46cc0eff04edb0bf574c4255436596d9)
