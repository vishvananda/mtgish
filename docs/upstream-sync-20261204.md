# MTGish 20261203.2 integration

The checked-in Oracle snapshot and Source records come from upstream
`d8521f657c4b0c19ea3644636f4cede4790e63b3`. Rebuilding the unmodified
upstream parser on the bundled Oracle input produced all 33,673 published
records byte for byte. The branch uses the Oracle Grammar 0.14.4 reference
already adopted on the fork's main branch. See the [issue 338 review](mtgish-20261203-2-review.md)
for the five cards the maintainer addressed.

## Validation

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
