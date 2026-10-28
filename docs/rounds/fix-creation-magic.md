# fix-creation-magic

Three of the catalogue's confirmed bugs (docs/fixes-catalogue.md), each a
branch on its `fixes::` bit; off, every path is the original's.

## MAGERY_CLEAR_WIPES, MAGERY_ONLY_LAST (551B1 kind 8, custom.rs `apply_advantage`)

Increased Magery is a 3-bit field, the class's +4 bits 10..12 (5: none).
Its strength is the spell points per intelligence the field picks in the
8.8 table at 1788D3 (`newgame::WEIGHTS`, read by 50344 and the frame):
3x, 2x, 1.75x, 1.5x, 1x for options 0..4, 0.5x for 5. (The catalogue
pointed at 1808E6, but that table holds the options' description records
for 557A7, and 54DC5 reads the cost tables; the factor table is what
makes a pick stronger.)

- MageryOnlyLast, on a pick: the stronger of the field's pick and the new
  one stays (the original: the new one, always). On a removal: the
  strongest kind-8 entry left in the advantages' list ([190D7E] of them,
  the removed one still listed, as 550D6 clears before moving the rest
  up), else 5.
- MageryClearWipes, on a removal: the word's other bits kept (the
  original sets the whole word to 1400h, taking Athleticism, Acute
  Hearing, Adrenaline Rush, no regeneration and the sunlight/holy
  damage with it).

The two are independent: either alone corrects its half.

Test: tests/fixes_creation_magic.rs. Off, picks of options 0 then 3 give
0C12h and removing one gives 1400h - harness/confirm_fixes.py `magery` on
FALL.EXE gives the same. On: 0012h after the picks (3x kept, in either
order); removal with both fixes 0012h (removing the 1.5x) or 0C12h
(removing the 3x leaves the 1.5x); MageryClearWipes alone 1412h.

## RECAST_MISSING_SPELL (5B24C, spellbook.rs `recast`)

With no spell in the book carrying the last id, the fix refuses silently:
0, [185C14] = FFFFh (as when nothing was readied yet), nothing practised,
paid or readied. The original readies a copy made from address 47h.

Test: tests/spellbook.rs `recast_missing_spell_fixed`, on the original's
own recast cases (gen_spellbook): 136 cases search and meet no match -
off they give the original's answer (1, readied, e.g. case 1514's
`V 49 10015c6`); on each gives 0, FFFFh, no ready call, no hold and the
spell points untouched. The 314 others run identically with the fix on.

## The mask at creation

`Options::fixes` goes into `Machine::fixes` in `new_game`/`new_game_fed`
before the set-up, and the Machine keeps it, so the class maker reached
from the title menu (Engine::restart, intro.c's custom class 52DC3) sees
it like every later turn.
