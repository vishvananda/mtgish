# MTGish 20261203.2 review

Upstream's published Source version is `20261203.2`. Rebuilding its Go parser
and parsing the bundled input reproduced all 33,673 published Source records
byte for byte. [Upstream revision](https://github.com/i5jb/mtgish/commit/d8521f657c4b0c19ea3644636f4cede4790e63b3)

## Issue 338

The maintainer confirmed that the last action in the first three sequences
uses the card left in its original zone after the preceding instruction.

- Bre of Clan Stoutarm sends the original exiled card to hand if it still
  exists in exile after the optional cast. The published Oracle Grammar
  0.14.4 face puts the fallback only in the mana-value test's negative branch.
  The two readings differ if the mana value qualifies and the controller
  declines or cannot legally cast the card.
- Guidelight Pathmaker puts the found card into hand if it remains in the
  library after the battlefield instruction. It shuffles after the search.
- Enigma Sphinx Avatar bottoms the found card only while the original
  selection is still in the library. The published face uses a payment
  receipt for the fallback.
- Unlucky Cabbage Merchant moves and shuffles only after a search is
  performed. A search can find zero cards and still satisfy the guard.
- Unexpected Results returns from the stack after the revealed land actually
  reaches the battlefield. Declining, revealing nothing, or having the move
  diverted leaves the spell to resolve normally. The published Oracle
  Grammar face groups the moves under one optional action. Wizards' ruling
  ties the spell's return to the completed placement.
  [Gatecrash FAQ](https://magic.wizards.com/en/news/feature/frequently-asked-questions-2013-01-21)

Freshly parsing the five faces in the fork produces the exact upstream
records. The adapter also handles the older frozen Source forms for Cabbage
Merchant and Unexpected Results. [Maintainer's comment](https://github.com/i5jb/mtgish/issues/338#issuecomment-7398155855)
