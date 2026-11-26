# Oracle Grammar 0.5.0 lowering follow-up

The 41 faces identified in the [adoption audit](oracle-grammar-050-adoption-20261126.md)
are covered by one regression test against the schema 193 reference.
The changes preserve who acts, what each choice permits, and which exact
result later instructions read.

- **Player and object populations.** Bind the next upkeep to the enchanted
  player for Paradox Haze. Keep each graveyard scoped to its player for
  Underworld Cerberus. Respect the secret library choice and face-down
  inspection predicates.
- **Choice and payment.** Keep distinct cost alternatives and select at most
  one card from each listed category. Heroes' Hangout grants permission from
  its chosen card without an empty payment.
- **Result references.** Read the castable nonland at the end of the exile
  sequence, the two separate random choices on Karona, the reveal from the
  named player on Keen Duelist, and each player's own token on Oversimplify.
  Preserve all three exile receipts on Rally the Horde.

Elesh Norn, Mother of Machines and Technomancer use the corrected Source
forms on upstream MTGish at `4f6512c`. Otaria's text applies across all
graveyards, so its English rule now emits the unrestricted graveyard
population. Exactly these three records changed in the pinned Source export.
[Otaria report](https://github.com/i5jb/mtgish/issues/354)

The Break Expectations reference now has one documented fixture adjustment.
Its draft and reveal match U0125. The checked-in export also uses the
exile-arrival condition from U0087 for the same printed condition on
Corpse Appraiser. The published oracle-grammar ledger remains the input to
the comparison.

Against the published amendments, 35 of the 41 faces match exactly and
five match after canonicalization. Break Expectations matches once the
documented exile guard is applied. The numeric range fix also includes
the interior choices for Shapeshifter and Yusri, Fortune's Flame. The
regressions keep the original saved representations and pin the intended
producer changes separately.

The full parser audit regenerated 33,529 records, and all 33,529 exported
to portable IR without lowering diagnostics. The comparison across all
1,224 ledger faces has 1,039 agreements and 185 differences against the
published amendments. The two newly different faces are Break Expectations
and Shapeshifter, whose corrected operands are described above.

The Go suite and all 1,598 enabled Rust workspace tests passed.
