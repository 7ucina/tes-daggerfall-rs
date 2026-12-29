# Fixes

The game corrects the original's own bugs unless told not to (the default
since 2026-12-29). Underneath, the port is the original to the byte, bugs
included: that is what lets every routine be checked against FALL.EXE
running under the emulator, and `--no-fixes` plays exactly that.

    daggerfall                    every fix
    daggerfall --no-fixes         none: the original as it was
    daggerfall --fix A,B          only the fixes named
    daggerfall --list-fixes       what there is

In code: `Options::fixes` (a mask) into `Machine::fixes` at the new game;
a routine tests `m.fix(&fixes::NAME)`. Off - the default for the Engine,
every test and the harness, though not for the game played - nothing
changes.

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
| `CourtVitals` | Whoever leaves the court acquitted, banished or for a fine alone is healed, as after a prison term | 2118B restores the vitals (21775) in step 3, the prison's, alone: the other ways out (a fine paid in step 1, steps 5 and 9) leave the player with the 1 health of the arrest | fixes_unity `the_ways_out_of_court` (Daggerfall Unity's list, 2026-12-29) |
| `SentenceFavour` | A sentence served mends the standing with the region's people, once; an acquittal mends it too | 21603 gives back half the legal reputation the crime cost and takes a quarter of it from the region's people, whose standing the crime lowered already (21597: both down); a guilty plea calls it in step 1 and again in step 3; step 9, an acquittal, never does | fixes_unity `the_ways_out_of_court` (Daggerfall Unity's list, 2026-12-29) |
| `LowEnduranceRest` | Endurance below 50 slows healing by the point a ten it should: 41 to 49 lose one, not none | 71606 divides (endurance - 50) by 10 toward zero, so below 50 the modifier is one short of the character sheet's | fixes_unity `low_endurance_rests_badly` (Daggerfall Unity's list, 2026-12-29) |
| `EnemyGuildGreeting` | A guild that is an enemy of the person's own lowers their welcome by 20, not sets it to 20 | 18BDC: [1966AC] = 14h where the guild's other ties add to it (+15, +10, +5, -5): with a bad name an enemy's membership is a help | fixes_unity `an_enemy_guild_is_no_help` (Daggerfall Unity's list, 2026-12-29) |
| `LockHint` | What a lock looks like tells the chance to pick it: the level counts on doors inside, and an easy lock isn't called magically held | 138E4 judges skill - 5 * lock whatever the door, while 1345E picks those inside by skill + 5 * (level - lock); and from 95 up its table of ten lines runs on into the next one, "This is a magically held lock" | fixes_unity `a_lock_looks_as_hard_as_it_is` (Daggerfall Unity's list, 2026-12-29) |
| `EnemyArmourCap` | An enemy's armour of 51 to 60 stays what it is, not 60 | 792C1: the values above 50 are set to 60, the cap itself | fixes_unity `an_enemys_armour_keeps_its_value` (Daggerfall Unity's list, 2026-12-29) |
| `RegionNames` | Hammerfell's shops have Redguard names, and its people don't say they live in High Rock | [196267], the race the names and provinces are picked by, is read four times and never written: 0, a Breton's; the regions' own races are at 1841E3 | fixes_unity `hammerfell_has_its_own_names` (Daggerfall Unity's list, 2026-12-29) |
| `QuestVampireClan` | A quest's vampires are of the player's own clan (a vampire's quests) or the region's, not of any | 31B8A takes a random faction of the type asked for, the nine clans of type 6 alike, though the region (+23h) and the player (+21Dh) have theirs | fixes_unity `a_quests_vampires_are_of_a_clan_near` (Daggerfall Unity's list, 2026-12-29) |
| `RegionalNews` | A region's crime wave or war is talked of there, not everywhere | 1D54B compares a rumour's region (+8) for the notice boards' news alone, though 1CF3E writes it for the general news of a region too (events 0 and 0Bh) | fixes_unity `a_crime_wave_is_its_regions_news` (Daggerfall Unity's list, 2026-12-29) |
| `SharedTies` | Factions with friends and foes in common keep and make alliances more readily | 1AEF9 goes through the allies and enemies of both, drops every answer and returns the walk counter [195B84], whatever it was left at | fixes_unity `common_friends_count` (Daggerfall Unity's list, 2026-12-29) |
| `QuestMapMark` | A quest that marks a person's place on the map can't stop the game at the next journey or load | 306FE (quest actions 13h, 14h) counts the region's dungeons up to the word +1Bh of what the action names, which for a person in a town is the town's number, not a dungeon's; where the region has fewer it marks the record past the table's end, in the next heap block, and freeing the table then faults | fixes_quests `a_person_is_no_place_on_the_map` (the DFQFIX test, 2026-12-29) |
| `QuestNowhere` | A quest that asks for a building its region hasn't got takes another, and no longer freezes the game | 31B8A gives up the building asked for (+04h to -6, any) after 50 tries, but counts only the picks another quest uses, not the towns with none: where no town has one it draws for ever | fixes_quests `a_building_no_town_has` (the DFQFIX test, 2026-12-29) |
