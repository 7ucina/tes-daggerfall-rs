# fix-investigate-2

The catalogue's three reports fix-investigate didn't reach
(docs/fixes-catalogue.md), each run on the original under the harness
(`harness/confirm_fixes.py FALL.EXE NAME`) before any fix. Two confirmed
and fixed (bits 16, 17), one the same bug as an existing fix.

## Verdicts

| Item | Verdict | The original's run | Fix |
|---|---|---|---|
| ForbiddenHandToHand | confirmed | `forbidden_h2h`: the player's bare-handed blow (2D62F) passes chance 50 to the to-hit roll and rolls damage with the class's forbidden weapons +0Eh 0 and 4 (hand to hand) alike; the equip check 98CE4 refuses a dagger with short blade forbidden (+0Eh 1: answer 1, box 42Ch) | `FORBIDDEN_HAND_TO_HAND` (16), combat.rs `blow`: the bare-handed blow doesn't land |
| OpenSpellAllDoors | confirmed for 7425E's doors | `open_door`: a level-1 caster with an open spell of chance 100 waiting opens doors locked at 1, 5, 19 and 25 (20 and up: magically held) | `OPEN_SPELL_LOCK_LEVEL` (17), attack.rs `use_door`: only up to the caster's level |
| LycanthropyRecastCrash | same as RecastMissingSpell | `lycan_recast`: a werebeast's book holds spell 10h, Lycanthropy (5Ch) under the saved class; [185C14] 5Ch: 5B24C answers 1, finds nothing, and 5AE5F readies a copy whose record is address 47h's (id 0) | `RECAST_MISSING_SPELL` (8) covers it |

## Notes

- **ForbiddenHandToHand.** The class maker's six weapon options
  (Short Blade, Long Blade, Hand-to-Hand, Axe, Blunt Weapon, Missile
  Weapon) set +0Eh bits 0..5 when forbidden (553B2 kind 5) and +0Dh bits
  0..5 when expert. Forbidden weapons are enforced only where an item is
  equipped (98CE4, `inventory::forbidden`); 2D62F looks at +0Dh (the
  expertise) but never +0Eh, so a class taking "forbidden Hand-to-Hand"
  for its points still punches at full effect. Fixed, the player's
  bare-handed blow skips the to-hit roll - a miss, as an unusable weapon's.
  The practice (3D01C 1Eh) the blow gives before the roll is kept: the
  smallest change. A class forbidding hand to hand and carrying no weapon
  is then defenceless, which is what the disadvantage says.
- **OpenSpellLockLevel.** The Open effect (89B23, `effect.rs` type 11h)
  sets the waiting bit (player +89h bit 6) and the effect's chance byte as
  the strength (+21Eh). TEXT.RSC's Open: "Opens chest or door with
  lock-level equal to or less than the caster's level". The chest and
  lock path (1345E, `click.rs` `pick_lock`) and the building entrance
  (`enter.rs`) take the strength as a lockpicking value, take 5 per level
  of the lock off and refuse magically held locks; 7425E, the doors inside
  buildings and dungeons, compares only 1..100 with the strength. So the
  report's "every town door" is too wide - entrances are level-aware - but
  inside, any lock opens, magically held ones too. Fixed, a lock above the
  caster's level (+81h) fails ("Spell effect failed", the spell used up as
  a failed roll's) - the rule the spell's text gives, and what the Lock
  spell (+17h = the caster's level, `spell_unlocks`) already keeps.
- **LycanthropyRecastCrash.** The spellbook's list (5A...) shows the
  book's spells and, for a werebeast (+40h bit 2), those under the saved
  class (the kind-1Ch object 66D3C makes, holding a copy of SPELLS.STD's
  5Ch). Readying Lycanthropy (5AE5F) sets [185C14] = 5Ch and runs the
  change (67027); 5B24C then searches only the book, finds nothing, and
  copies 59h bytes from address 47h - in DOS the interrupt vectors - as a
  spell. The crash UESP reports is that copy's effects. With
  RECAST_MISSING_SPELL on nothing is cast and nothing spent; a fix that
  re-cast Lycanthropy itself would be a new feature, not this bug's.

## Tests

tests/fixes_investigate2.rs, both sides each:
- `forbidden_hand_to_hand_both_sides`: the player's bare-handed blow
  (2D62F, `combat::blow`) over 200 seeds, Hand-to-Hand 100: off, the
  target is hurt as often with +0Eh 4 as with 0; on, never with 4 and as
  before with 0.
- `open_spell_lock_level_both_sides`: `confirm_fixes.py open_door`'s
  cases through `attack::use_door`: off all four open, on only level 1.
- `lycanthropy_recast_is_recast_missing_spell`: `lycan_recast`'s set-up
  in a pool world: off 5B24C answers 1, finds nothing and the copy's id
  0 is the last spell, as the original; with RECAST_MISSING_SPELL nothing
  is cast, nothing spent, the last spell forgotten.
