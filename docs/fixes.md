# Optional fixes

The port is the original to the byte, bugs included: that is what lets
every routine be checked against FALL.EXE running under the emulator.
The fixes mode corrects the original's own bugs only when asked, so the
faithful game and the corrected one never mix by accident.

    daggerfall --fixes            every fix
    daggerfall --fix A,B          the fixes named
    daggerfall --list-fixes       what there is

In code: `Options::fixes` (a mask) into `Machine::fixes` at the new game;
a routine tests `m.fix(&fixes::NAME)`. Off - the default for the Engine,
every test, the harness and daggerfall - nothing changes.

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
| `DodgingInverted` | Dodging protects the target instead of spoiling the attacker's aim | 2E032: the to-hit roll takes off [attacker + 115h] / 4, the attacker's own Dodging | fixes_combat `dodging_protects_the_target` (fix-combat) |
| `GroupBonusDropped` | Bonus to hit / phobia vs a group, and items' extra damage vs a group, count | 2E55C returns 0 at the list's -1 end marker instead of the sum so far | fixes_combat `the_group_bonus_counts` (fix-combat) |
| `HandToHandExpertise` | Expertise in Hand-to-Hand applies to bare hands | 2D62F excludes skill 1Eh before the class's expertise bit is tested | fixes_combat `hand_to_hand_expertise_applies` (fix-combat) |
| `StrikeDrainLoop` | A draining weapon's strike can't freeze the game | 2E2CF: the drain's 1d6 (and the cap's sum) land in the enchantment loop's counter | fixes_combat `a_draining_strike_ends` (fix-combat) |
| `PleaSkillByValue` | A plea practises Etiquette or Streetwise, not a byte of the equipment | 2118B step 8 passes the skill's value to 3D01C where its number belongs | fixes_court `plea_practises_the_skill_not_its_value` (fix-court) |
| `SentenceRepSign` | A good legal reputation shortens sentences and fines | 20C87: base - rep*mult below 0 and base + rep*mult above, i.e. base + abs(rep)*mult | fixes_court `a_good_name_shortens_the_sentence` (fix-court) |
| `MageryClearWipes` | Removing Increased Magery keeps the other advantages in its word | 551B1 kind 8 cleared sets the whole flags word [class + 4] to 1400h | fixes_creation_magic `magery_fixes_off_and_on` (fix-creation-magic) |
| `MageryOnlyLast` | Of several Increased Magery picks the strongest counts, not the last | 551B1 kind 8 set replaces bits 10..12 with the new pick | fixes_creation_magic `magery_fixes_off_and_on` (fix-creation-magic) |
| `RecastMissingSpell` | Re-casting a spell no longer in the book does nothing | 5B24C: no match leaves FOUND 0 and readies a copy made from address 47h | spellbook (the 136 no-match cases both ways) (fix-creation-magic) |
| `GuildByteSign` | Memberships with guild bytes from 80h are found (breath, journey discount) | 70191 compares the key sign-extended with the zero-extended guild byte | fixes_world_text `guild_byte` (fix-world-text) |
| `HolidayNeverNamed` | %hol names the region's holiday | 4A8DB stops at the first entry's region byte FFh, always answering 0 | fixes_world_text `holiday_named` (fix-world-text) |
| `DateSuffix` | Dates read 21st, 22nd, 23rd | 4AA7D indexes the suffix by the 0-based day capped at 3 | fixes_world_text `date_suffix` (fix-world-text) |
| `ReflexesIgnored` | Monsters attack at the pace of the reflexes chosen, not always the fastest | 615E0: a creature's attack wait adds ([creature + 82h] - 2) * 450, a byte moninit 78566 never sets (0: very high), not the player's reflexes | fixes_investigate `reflexes_ignored_both_sides` (fix-investigate) |
| `RestartKeepsItems` | Restarting at the end of creation drops the earlier background's items | 3A3CE: generate.c's RESTART loops back clearing only the record and the class; the items 245EF gave stay on the player's entity | fixes_investigate `restart_keeps_items_both_sides` (fix-investigate) |
| `DiseaseSaveInverted` | Resisting disease protects from it; critical weakness no longer makes immune | 65937/65A8C: the saving throw 8ADC3 answers the share that lands, and 100 (the save failed) is taken as escaping | fixes_investigate `disease_save_inverted_both_sides` (fix-investigate) |
| `TouchCancelPractice` | Cancelling a readied touch spell takes back its practice as well as refunding it | 425F2 action 1Eh: the practice is taken back from [195B40] + 47h, the aimed spell's, which for a touch spell is address 47h | fixes_investigate `touch_cancel_practice_both_sides` (fix-investigate) |
| `ForbiddenHandToHand` | A class that forbids Hand-to-Hand can't strike bare-handed | 2D62F never tests the class's forbidden weapons (+0Eh bit 2); only the equip check 98CE4 does, and bare hands are never equipped | fixes_investigate2 `forbidden_hand_to_hand_both_sides` (fix-investigate-2) |
| `OpenSpellLockLevel` | An Open spell opens a door only up to the caster's level, as its text says | 7425E: a waiting open spell opens on its chance alone, the door's lock level (+17h) never compared - even a magically held one | fixes_investigate2 `open_spell_lock_level_both_sides` (fix-investigate-2) |
| `ShortcutSaveThumbnail` | A game saved with ctrl+B gets a thumbnail of the screen, not stale stripes | 425F2 opens the save screen 7B222(1) on ctrl+B without the thumbnail 7EE38, which only the options screen 4330A takes; IMAGE.RAW gets what [147954] + 5DC0h last held | fixes_thumbnail `shortcut_save_thumbnail_both_sides` (fix-thumbnail) |
| `DroppedGoldVanishes` | Gold dropped lies in the pile and can be picked up again; over a shop's list it stays with the player | 97DE2 takes the amount typed off the player's gold (+85h) and makes nothing of it | fixes_investigate3 `dropped_gold_vanishes_both_sides` (fix-investigate-3) |
| `LycanVampire` | A werebeast isn't infected with a second curse, and its dream, that never takes hold | 2F2FA/2F288 test the level and the state (+43h) but not lycanthropy, which 66352/66D3C refuse when the curse comes due | fixes_investigate3 `lycan_vampire_both_sides` (fix-investigate-3) |
| `InfoArmourValue` | An armour's INFO gives the value the paper doll shows, not half of it | 46A00 (%mod) divides the armour's value 4CF37 by 10, the doll's numbers (92ED8) by 5 | fixes_investigate3 `info_armour_value_both_sides` (fix-investigate-3) |
| `InfoDamageRange` | A weapon's INFO gives the damage it does, not twice its material's bonus | 49BAD (%wdm) adds a fifth of the material's word (17CF72), the blow 2D62F a tenth | fixes_investigate3 `info_damage_range_both_sides` (fix-investigate-3) |
| `ItemMakerWeaponOnly` | The item maker offers "Cast when strikes" and "Potent vs" for weapons only | 574DA keeps only type 14h ("Low damage vs") for weapons; types 2 and 4, read only from a striking weapon's block (2E2CF, 2E55C), are offered on any item | fixes_investigate3 `item_maker_weapon_only_both_sides` (fix-investigate-3) |
| `IndoorMapModels` | Opening the map inside a building can't end the game or draw stray models | 83EDF: the switch's kind 2Bh (a building) falls through into kind 6, taking the building's number and record for a model; one the archive hasn't is fatal ("Code: 1751 not found in arch3d.bsa", seen in FALL.EXE under DOSBox-X) | fixes_map `indoor_map_models_both_sides` (play test 2026-12-28) |
| `LoadScreenBack` | Escape or an empty slot on the title's load screen goes back to the title, not into a game with no character | 7B715 clears the back byte [190D16] though 7A983 found no save, and Escape leaves it as it was; 3A56F takes 0 for a game loaded | fixes_map `load_screen_back_both_sides` (play test 2026-12-28; the original in DOSBox-X: "You drop to the ground, completely exhausted" without end) |
| `QuestWithoutText` | Merchants and nobles no longer offer the quests whose texts the game lacks | 4C274 lists every QBN file by name; A0C00Y04, R0C40Y23 and others have no QRC, and 3EAB4 then reads stale stack words | fixes_map `quest_without_text_both_sides` (play test 2026-12-28) |
| `QuestPlaceTwice` | Two quests never use the same building or person, which ended the game at the next save | 345A5 misses a place's building (its holder, kind 28h, has the id), and 32A05 makes a person taken already a stand-in of a fixed id; 6A1FD then finds two: "Duplicate quest map ID." | fixes_map `quest_place_twice_both_sides` (play test 2026-12-28) |
| `HeldSpellLeft` | A spell readied and then deleted with its place (a touch spell of an item's, on leaving a dungeon) is no longer held | the exit deletes the dungeon's objects, the item's copy of the spell (5A91A) among them, but not [195B48]; E or the touch then reads freed memory: "DaggerFall has detected the error 2." | fixes_map `held_spell_left_both_sides` (play test 2026-12-28, seen in FALL.EXE) |
| `CollapseCrowd` | Collapsing for two weeks in the wild (a nymph's blows) no longer wakes the player among a hundred creatures, or ends the game | 2F369 passes the two weeks with the encounter rolls on ([196294] 0; a journey, a prison term and the vampire's burial set it): dozens of creatures at one spot, and with too many kinds in view "Insufficient texture memory..." | fixes_map `collapse_crowd_both_sides` (play test 2026-12-28; two weeks passed at once in the wild end FALL.EXE so) |
| `LoanCollectors` | A loan not paid back brings one party of collectors a day and costs its own region's favour, wherever it was taken | 26476 and 4BA0F count the 62 regions but never step from the first one's account: an Alik'r Desert loan sends 62 parties (some 200 fighters) at once and lowers every region's standing, any other loan is forgotten; 4BA0F also compares the due minute with a clock already at the end of a rest or journey, so it is passed unseen or, landed on, counted once a minute | fixes_map `loan_collectors_both_sides` (play test 2026-12-29) |
