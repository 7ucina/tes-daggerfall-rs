# fix-combat

The four combat fixes from docs/fixes-catalogue.md, each a branch on its
`fixes::` constant; off, every routine runs as before (the vectors of
tohit, blow, enchant, death, attack and turns pass untouched).
tests/fixes_combat.rs runs harness/confirm_fixes.py's cases on the port
both ways.

| Fix | Change | Off (the original) | On |
|---|---|---|---|
| `DodgingInverted` | combat.rs `to_hit` (2E032): the Dodging taken off is the target's +115h, not the attacker's | plain 40.6% / target Dodging 100: 40.6% / attacker Dodging 100: 15.8% | 40.6% / 15.8% / 40.6% |
| `GroupBonusDropped` | combat.rs `enchantment_bonus` (2E55C): the list's -1 returns the bonus so far, not 0 | none 0, one type 4: 0, ten: 12 | 12, 24, 12 |
| `HandToHandExpertise` | combat.rs `blow_chance` (2D62F's chance, pulled out of `blow` unchanged): bare hands add the level when the class's expertise byte +0Dh has bit 4 | blade 50, bare hands 40 | 50, 50 (40 with bit 4 clear) |
| `StrikeDrainLoop` | damage.rs `strike_effects` (2E2CF): the drain's roll and cap sum no longer left in the loop's counter | ten 1Ah/2 entries on a target with 5 spell points: bound at 100,000 rounds | ends; strength 100 -> 71 |

## Notes

- Hand-to-Hand's bit: the class maker's expertise names at 1808FE are
  Short Blade, Long Blade, Hand-to-Hand, Axe, Blunt Weapon, Missile Weapon
  (bits 1..20h); 551B1 kind 10 sets bit `1 << option` of +0Dh, so
  Hand-to-Hand is 4. No weapon kind's mask (18867D) has bit 4, so the
  original's expertise test could never have meant it for a weapon.
- The fixed expertise adds only to the chance, as the catalogue's case
  shows the bug; the weapon path's damage bonus for experts (level/3 + 1)
  has no bare-hands counterpart in the original and none is invented.
- `blow_chance` is 2D62F's own reads in its own order (no rolls between),
  so the extraction changes nothing with the fix off (blow.rs's vectors).

## Risks

- `DodgingInverted`: creatures' blocks carry +115h too; where their data
  sets it, their Dodging now protects them. The skill tallies (3D01C 22h
  for an attacking player, 14h for a targeted one) are unchanged.
- `GroupBonusDropped`: damage rises for classes with group bonuses and
  for items enchanted against a group; phobias (high nibble) now hurt as
  meant.
- `StrikeDrainLoop`: drain amounts unchanged; later entries on the same
  weapon now run.
