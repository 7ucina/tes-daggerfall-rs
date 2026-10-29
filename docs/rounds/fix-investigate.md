# fix-investigate

The catalogue's unconfirmed bugs (docs/fixes-catalogue.md), each run on
the original under the harness (`harness/confirm_fixes.py FALL.EXE NAME`)
before any fix. Four confirmed and fixed (bits 12..15), one ruled out,
three not reached.

## Verdicts

| Item | Verdict | The original's run | Fix |
|---|---|---|---|
| ReflexesIgnored | confirmed | `reflexes`: all 61 monster kinds moninit 78566 builds carry +82h = 0; 615E0 adds ([creature + 82h] - 2) * 450, so every wait is -900 ms (very high) | `REFLEXES_IGNORED` (12), ai.rs `decide`: the player's +82h |
| MagicImmunityTooBroad | not a code bug | `magic_immunity` on 8ADC3: Spider Touch (42h) is element 4 (magic) in SPELLS.STD, so magic immunity stops it (0/200 land) - the data's choice; a disease's throw takes only the disease bit (magic-immune: 144/200 land) | - |
| DiseaseWeaknessUnderflow | a different bug, confirmed | `disease_save`, 300 seeds: none 142 caught, resistant 228, low tolerance 69, critical weakness 0: 65937 takes the throw's 100 (failed) as escaping - no underflow | `DISEASE_SAVE_INVERTED` (14), disease.rs `catches`: only a failed save catches |
| RestartKeepsItems | confirmed | `restart_items`: the player's entity holds 13, then 15 after a fast-start background, 17 after a restart's second | `RESTART_KEEPS_ITEMS` (13), intro.rs `new_game`: the pass's items deleted on RESTART |
| ReadiedSpellRefund | confirmed for touch spells | `cancel_refund` on 425F2: cancelling an aimed spell 20 -> 30 points, uses 5 -> 4; a touch spell 20 -> 30 points, uses 5 -> 5 (the practice taken back from address 47h) | `TOUCH_CANCEL_PRACTICE` (15), input.rs `frame_input`: from the spell held |
| ForbiddenHandToHand | not investigated | - | `combat.rs` busy (fix-combat) |
| OpenSpellAllDoors | not investigated | - | - |
| LycanthropyRecastCrash | not investigated | - | `spellbook.rs` busy (fix-creation-magic); likely RecastMissingSpell |

## Notes

- **ReflexesIgnored.** moninit (78566) never writes object +C9h; creatures
  are made under the world root by 8DCE3, which leaves it 0. The fix reads
  the player's reflexes (player +82h: 0 very high .. 4 very low), so an
  average player's monsters wait 900 ms longer than before, a very low
  one's 1800 ms. The check stubs the creature's texture fetch 135D00 and
  CDC99 (pictures only). In the whole-turn blocks, the only attack waits
  set are a kind-0 creature's with +82h 0 against the player's 2.
- **DiseaseSaveInverted.** The saving throw (8ADC3) answers the share that
  lands; `catches` escapes on 100. Fixed: escape unless 100, so a partial
  save escapes too. The special diseases (65A8C) share `catches`, so the
  fix covers them.
- **RestartKeepsItems.** The fix snapshots the entity's children before
  245EF (only when the fix is on, so the original's path reads nothing
  extra) and deletes the newcomers when 9063D answers RESTART. Arrows
  stacked onto an existing stack (972C7) are not counted: the background
  gives none in practice.
- **TouchCancelPractice.** The original's own code (fall.c 425F2) has
  `FUN_0003a2ad(0x47, -1)` on the touch branch: the compiler folded the
  aimed spell's 0 into the address.

## Tests

tests/fixes_investigate.rs, both sides each:
- `reflexes_ignored_both_sides`: every gen_ai `decide` case; off matches
  the original's calls, digests and seed; on, only the wait +74h differs,
  by (player +82h - creature +82h) * 450 (or the clamp).
- `restart_keeps_items_both_sides`: two creations recorded from
  dagger-view --play (DV_SEQ) through Engine::restart, straight and with
  RESTART; off the restart's character has more items, on the same.
- `disease_save_inverted_both_sides`: the check's 300 seeds; off exactly
  the original's counts (142, 228, 69, 0), on resistant < none < low
  tolerance <= weakness = 300.
- `touch_cancel_practice_both_sides`: an aimed and a touch spell cancelled
  in a whole turn; off (30, 4) and (30, 5) as the original, on (30, 4) both.

docs/fixes.md isn't edited here: its table gets these four at merge.
