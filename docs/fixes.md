# Optional fixes

The port is the original to the byte, bugs included: that is what lets
every routine be checked against FALL.EXE running under the emulator.
The fixes mode corrects the original's own bugs only when asked, so the
faithful game and the corrected one never mix by accident.

    dagger-view --fixes            every fix
    dagger-view --fix A,B          the fixes named
    dagger-view --list-fixes       what there is

In code: `Options::fixes` (a mask) into `Machine::fixes` at the new game;
a routine tests `m.fix(&fixes::NAME)`. Off - the default for the Engine,
every test, the harness and dagger-view - nothing changes.

## The contract

1. **Off is the original.** A fix's branch is the only change; with its
   bit clear the routine runs exactly as before, and every existing test
   and vector still passes untouched.
2. **The bug is shown in the original first.** A fix names a concrete case
   the original gets wrong when run under the harness (unicorn), with what
   it did and what it should have done (docs/fixes-catalogue.md).
3. **One test, both sides.** Each fix has a test (tests/fixes_*.rs) that
   runs the case with the fix off - the original's result, matched against
   the generator's vectors where the routine has them - and with it on -
   the corrected result.
4. **Smallest change.** A fix corrects the faulty logic where it is, at the
   routine the bug lives in; it doesn't redesign. A fix that would change
   the save files' format says so here.
5. **Listed.** A `Fix` in src/fixes.rs (`ALL`), with its bit (never
   reused), its name, a line of what it corrects and its cause (address,
   logic); and a line in the table below.

## Fixes

| Fix | Corrects | Cause | Test |
|---|---|---|---|
| `DodgingInverted` | Dodging protects the target instead of spoiling the attacker's aim | 2E032: the to-hit roll takes off [attacker + 115h] / 4, the attacker's own Dodging | (fix-combat) |
| `GroupBonusDropped` | Bonus to hit / phobia vs a group, and items' extra damage vs a group, count | 2E55C returns 0 at the list's -1 end marker instead of the sum so far | (fix-combat) |
| `HandToHandExpertise` | Expertise in Hand-to-Hand applies to bare hands | 2D62F excludes skill 1Eh before the class's expertise bit is tested | (fix-combat) |
| `StrikeDrainLoop` | A draining weapon's strike can't freeze the game | 2E2CF: the drain's 1d6 (and the cap's sum) land in the enchantment loop's counter | (fix-combat) |
| `PleaSkillByValue` | A plea practises Etiquette or Streetwise, not a byte of the equipment | 2118B step 8 passes the skill's value to 3D01C where its number belongs | (fix-court) |
| `SentenceRepSign` | A good legal reputation shortens sentences and fines | 20C87: base - rep*mult below 0 and base + rep*mult above, i.e. base + abs(rep)*mult | (fix-court) |
| `MageryClearWipes` | Removing Increased Magery keeps the other advantages in its word | 551B1 kind 8 cleared sets the whole flags word [class + 4] to 1400h | (fix-creation-magic) |
| `MageryOnlyLast` | Of several Increased Magery picks the strongest counts, not the last | 551B1 kind 8 set replaces bits 10..12 with the new pick | (fix-creation-magic) |
| `RecastMissingSpell` | Re-casting a spell no longer in the book does nothing | 5B24C: no match leaves FOUND 0 and readies a copy made from address 47h | (fix-creation-magic) |
| `GuildByteSign` | Memberships with guild bytes from 80h are found (breath, journey discount) | 70191 compares the key sign-extended with the zero-extended guild byte | (fix-world-text) |
| `HolidayNeverNamed` | %hol names the region's holiday | 4A8DB stops at the first entry's region byte FFh, always answering 0 | (fix-world-text) |
| `DateSuffix` | Dates read 21st, 22nd, 23rd | 4AA7D indexes the suffix by the 0-based day capped at 3 | (fix-world-text) |
