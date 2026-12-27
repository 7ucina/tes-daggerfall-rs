# fix-investigate-3: the rest of the catalogue's unconfirmed reports

Each report run on FALL.EXE itself (harness/confirm_fixes.py) before any
fix; results in docs/fixes-catalogue.md's Status column.

| Report | Check | Verdict |
|---|---|---|
| DroppedGoldVanishes | `drop_gold` | confirmed, fixed (bit 19) |
| LycanVampire | `lycan_vampire` | confirmed, fixed (bit 20) |
| InfoArmourValues | `info_figures` | confirmed, fixed as InfoArmourValue (21) and InfoDamageRange (22) |
| ItemMakerWeaponOnly | `item_maker` | confirmed for types 2 and 4, fixed (bit 23) |
| SkillsOver100 | `skills_over_100` | not in this version |
| PoisonImmunityParalysis | `immunities` | not a code bug |
| HighElfParalysis | - | not tried |

## Notes

- **The INFO figures** have each other's divisor: %mod takes a tenth of
  the armour's value where the doll takes a fifth, %wdm a fifth of the
  material's word where the blow adds a tenth. Shields and weapons' %mod
  are untouched.
- **Dropped gold** goes into the window's pile as a 1Ch/0 item, what
  treasure (5FA0E) makes, so taking it back (949AA) is the game's own path.
  Over a shop's list (window kinds 1..4) nothing is dropped.
- **LycanVampire** also covers a werebeast bitten by another werebeast
  (2F288), refused by 66D3C in the same way.
- **skills_over_100's first run was wrong**: its test item had group 0 and
  condition 0, which 95F82 won't equip, so the boost was not put back.

## Tests

tests/fixes_investigate3.rs, each both ways, off against the original's
output quoted there.

## Also: the modern renderer's near walls

A wall close to the player's light went up to 2.03 of the full level, in
linear light 4.7 times the palette's colour: near white. The original
clamps to its last shade table. The point lights now bring a surface to
the full level at most, its sun and sky light counted (game/src/gpu.rs).
