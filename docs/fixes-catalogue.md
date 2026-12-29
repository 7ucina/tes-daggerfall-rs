# Fixes catalogue: FALL.EXE 1.07.213's own bugs

This catalogue lists bugs in the game's code for the optional fixes mode. Every fix is off by default; with all of them off, the Engine stays bit-exact. A fix becomes a `Fix` variant, checked as `m.fix(Fix::Name)` at the place given.

The catalogue only lists bugs. Nothing here is fixed yet.

**Confirmed** means the original misbehaved on a concrete case that was run. Two kinds of run count:
- `harness/confirm_fixes.py FALL.EXE [name]`, which runs FALL.EXE's own routine under the emulator. Each check runs on its own machine; the output is quoted below.
- A recorded run of the original in a generator's vectors, cited by case.

**Unconfirmed** means read in the code or reported on the web, but not reproduced here.

## Confirmed, ranked

The table is ranked by how often a player meets the bug and how much harm it does.

| # | Name | Symptom | Cause (original) | Port | How confirmed | Proposed minimal fix | Risk |
|---|------|---------|------------------|------|---------------|----------------------|------|
| 1 | `DodgingInverted` | Dodging never helps you evade. It lowers your own chance to hit. | 2E032, the to-hit roll: `chance -= [attacker + 115h] / 4`. Block +115h is skill 14h (Dodging: skills sit at +9Dh, 6 bytes each), so the *attacker's* Dodging is taken off. | `combat.rs` `to_hit` | `dodging`: with the player as target, Dodging 100 leaves the enemy at 40.6% (should be ~15.6). With the player as attacker, Dodging 100 cuts their own hits from 40.6% to 15.8%. | Subtract `[target + 115h] / 4` instead. | Monsters' blocks carry +115h too, so their Dodging (if their data sets it) now protects them instead of hurting their aim. The skill tally (3D01C 14h on the target player) is unchanged. |
| 2 | `GroupBonusDropped` | Bonus to Hit and Phobia advantages and disadvantages (against undead, daedra, humanoids or animals) do nothing. An item's "extra damage vs a group" enchantment (types 4 and 14h) does nothing either, unless the item has all 10 enchantment slots filled. | 2E55C sums the class bits (+23Ah: low nibble bonus, high nibble phobia) and the type 4/14h entries. Then it **returns 0** when it reaches the list's −1 end marker, which every list with fewer than 10 entries has. | `combat.rs` `enchantment_bonus` | `group_bonus`: class bonus vs group 2 at level 12 gives 0 with no enchantments (should be 12). With one type-4 entry vs the group it gives 0 (should be 24). With a full list of ten it gives 12. | On −1, return the bonus so far instead of 0. | Damage rises noticeably for those classes and items. A 15h/0 entry after the −1 is still never reached. |
| 3 | `HandToHandExpertise` | The Expertise in Hand-to-Hand advantage never applies. | 2D62F, the blow: the expertise term (level added to the chance) is guarded by `skill != 1Eh && attacker is the player && weapon kind's mask & class +0Dh`. Bare hands (skill 1Eh) are excluded before the bit is looked at. | `combat.rs` `blow` | `expertise` (2E032 stubbed to log its chance): expert with every bit set, a short blade passes 50 (skill 40 + level 10), bare hands pass 40 (should be 50). | For skill 1Eh, test the class's Hand-to-Hand expertise bit: the option index the class maker (551B1 kind 10) gives Hand-to-Hand, to be read from its option list. | It only affects classes with that advantage. |
| 4 | `PleaSkillByValue` | Each plea in court practises the wrong skill and corrupts the player record. Etiquette or Streetwise values of 35–53 add 1 to an **equipped item's pointer**, which leads to a crash or vanished items later. | 2118B step 8: `3D01C(value of skill 1 or 2, 1)`. The skill's value (+A3h/+A9h) is passed where its number belongs, so a use is added at block + 9Fh + 6 × value (item slots are +16Fh..+1DBh). | `crime.rs` `court_step` | `plea`: Etiquette 40, a debate. The slot-8 item pointer goes 01002000 → 01002001. Etiquette's own use count (+A5h) stays 0 (should be 1). | Practise skill 1 (Etiquette) or 2 (Streetwise), the number. | Etiquette and Streetwise level slightly faster, and nothing else is written. |
| 5 | `StrikeDrainLoop` | Striking with a weapon that drains (enchantment 1Ah/2) can **freeze the game**. | 2E2CF: the drain's 1d6 roll lands in the enchantment loop's counter (and so does the cap check's sum when it drains spell points), so the loop restarts or runs forever while draining strength. | `damage.rs` `strike_effects` | Recorded runs of the original in `tests/vectors/death.txt` (gen_death): 6 cases where 2E2CF's loop passed 100,000 rounds (`| strike … | bound`). | Keep the roll and the sum in their own locals, leaving the counter alone. | Drain amounts are unchanged; later enchantments on the same weapon now run. |
| 6 | `RecastMissingSpell` | Re-casting (the recast key) after the last spell was deleted casts a spell made of garbage, and UESP reports a crash. | 5B24C: the book is searched for the last spell's id. With no match, `FOUND` stays 0 and the copy is made from address 47h (`memcpy(copy + 47h, [FOUND] + 47h, 59h)`), then readied. | `spellbook.rs` `recast` | Recorded runs of the original in `tests/vectors/spellbook.txt`: e.g. case 1514 (last id 103h, no such spell, a book carried) returns 1 and readies the copy (`V 49 10015c6`). There are 128 such no-match runs with a book. | No match: refuse silently (return 0, `[185C14]` = FFFFh). | None. |
| 7 | `SentenceRepSign` | A good legal reputation lengthens prison sentences and fines exactly as much as a bad one. | 20C87: `base − rep × mult` for rep < 0 and `base + rep × mult` otherwise, which is `base + abs(rep) × mult`. | `crime.rs` `open_case` | `sentence` (rand held at 0, stopped at 7F349): crime 4 (base 1000, ×6) gives 96 days at rep −50, 75 at 0, and **96 at +50**. | `base − rep × mult` for both signs, so a good name shortens. | The clamp (min/max per crime) still applies, so with low minima good characters may pay almost nothing. |
| 8 | `MageryClearWipes` | Removing an Increased Magery advantage in the class maker also removes Acute Hearing, Athleticism, Adrenaline Rush, no spell-point regeneration and sunlight/holy damage, everything in the same flags word. | 551B1 kind 8 cleared: `[class + 4] = 1400h` (the whole word, not its bits 10–12). | `custom.rs` `apply_advantage` | `magery`: word 0C12h (Athleticism, sunlight, magery 3), one pick removed: 1400h (should keep 0012h). | Clear: set only bits 10–12 back to 5 (none), keeping the rest. | Class-maker only; nothing in saved games changes. |
| 9 | `MageryOnlyLast` | Several Increased Magery picks don't add up, and only the last one counts (a weaker last pick replaces a stronger one). | 551B1 kind 8 set: bits 10–12 cleared, then the new option ORed in (a single 3-bit field). | `custom.rs` `apply_advantage` | `magery`: picks of options 0 then 3 leave option 3. | Keep the stronger option, the one with the larger multiplier in the table at 1808E6 (54DC5 reads it). Stacking would need a new format and is out of scope. | Class-maker only. |
| 10 | `GuildByteSign` | Two guild benefits never apply. Membership rank is meant to lengthen breath underwater (asked for guild 95h) and to discount the journey's cost (guild 91h). | 70191 (702A0's visit) compares the key **sign-extended** with the membership's guild byte zero-extended, so keys from 80h never match. Only a faction-0 membership could (the faction word is also compared). | `guild.rs` `visit_guild` (used by `rest.rs` breath and `travel.rs` cost) | `guild_byte`: a membership with guild byte 11h is found. With 91h or 95h it is not found (0). | Compare the key zero-extended. | **Reachability unconfirmed:** the only direct joins (70624) make guilds 0 and 3, so where 91h/95h memberships come from (quest scripts?) was not traced. If none exist, the fix is inert. UESP describes Kynareth's breath bonus as working, but untested here. |
| 11 | `HolidayNeverNamed` | The %hol text macros name the same holiday everywhere, all year. | 4A8DB walks the holiday list until a region byte FFh, which the shipped list's **first** entry has (an everywhere-holiday), so it always answers 0. | `calendar.rs` `holiday_index` | `holiday`: 62 regions × 4 days → 0 every time; 38 regional entries are never named. | Walk the 35h entries as 4A98C does, taking FFh as everywhere. | Text only. 4A98C (is today a holiday) is unaffected and correct. |
| 12 | `DateSuffix` | Dates read "21th", "22th" and "23th". | 4AA7D: the suffix is indexed by the 0-based day capped at 3. | `calendar.rs` `date_string` | `date_suffix`: "21th of Morning Star", "22th", "23th". | Index by the day's last digit (st/nd/rd for 1/2/3, except 11–13). | Text only. |

## Unconfirmed

These are worth a round of investigation before any fix. Round fix-investigate's verdicts are in the Status column (docs/rounds/fix-investigate.md).

| Name | Report / reading | Where | Status |
|------|------------------|-------|--------|
| `ReflexesIgnored` | UESP: enemy speed "always runs at the fastest level" whatever the reflexes chosen ([Character Creation](https://en.uesp.net/wiki/Daggerfall:Character_Creation)). | 615E0 (`ai.rs` near line 830): a creature's next-attack wait adds `([creature + 82h] − 2) × 450`, read from the **creature's** block. Two lines earlier, the player's level comes from the player's block (`[195BE0] + 81h`). The player's reflexes are at player +82h. Read in fall.c, line 45126. | **Confirmed, fixed** (`ReflexesIgnored`, bit 12; fix-investigate). `confirm_fixes.py reflexes`: all 61 monster kinds moninit 78566 builds (0..2Ah, 80h..91h) carry +82h = 0, so every attack wait gets -900 ms (very high) whatever the reflexes chosen. |
| `MagicImmunityTooBroad` | UESP: Immunity to Magic also blocks disease, paralysis and poison ([ClassMaker](https://en.uesp.net/wiki/Daggerfall:ClassMaker)). | Paralysis 88CF5 (`effect.rs` `paralyze`) tests only class +1 bit 0 (paralysis immunity). The broader effect must sit in the spell's resistance roll, not traced. | **Not a code bug** (fix-investigate). `confirm_fixes.py magic_immunity` on 8ADC3: Spider Touch (spell 42h, the spiders' and scorpions' paralysis) is element 4, magic, in SPELLS.STD, so magic's class bit stops it (0/200 land) - the data's choice; a disease's throw passes only the disease bit, and magic immunity doesn't stop it (144/200 land). |
| `PoisonImmunityParalysis`, `HighElfParalysis` | UESP ClassMaker: poison immunity blocks spider/scorpion paralysis; High Elves keep paralysis immunity despite weakness. | Creature attack specials (damage.c 2F02C) and race checks. | **Not a code bug** (fix-investigate-3) for the class's immunity: `immunities` - Spider Touch (element 4, magic) lands 42 of 100 with each immunity bit but magic's (02h: 0), poison's included; as `MagicImmunityTooBroad`, the data's element. The High Elf half (a race's immunity beside a weakness) wasn't tried: still unconfirmed. |
| `DiseaseWeaknessUnderflow` | UESP: critical weakness to disease plus a background answer "confuses a negative number with a very high positive number" ([ClassMaker](https://en.uesp.net/wiki/Daggerfall:ClassMaker)). | Creation's resistance sums (`custom.rs` / `character.rs`). | **A different bug, confirmed and fixed** (`DiseaseSaveInverted`, bit 14; fix-investigate). No underflow: 65937/65A8C take the saving throw's 100 (failed) as escaping. `confirm_fixes.py disease_save`, 300 seeds: none 142 caught, resistant 228, low tolerance 69, critical weakness 0 - critical weakness to disease makes a character immune, resistance makes it worse. |
| `RestartKeepsItems` | UESP: restarting at the end of creation keeps the earlier backgrounds' items ([Character Creation](https://en.uesp.net/wiki/Daggerfall:Character_Creation)). | generate.c's restart button and 245EF's item grants. | **Confirmed, fixed** (`RestartKeepsItems`, bit 13; fix-investigate). `confirm_fixes.py restart_items`: the player's entity holds 13 items, 15 after a fast-start background, 17 after a restart's second - intro.c's loop clears the record and the class, never the items 245EF gave. |
| `ForbiddenHandToHand` | UESP ClassMaker: forbidding hand-to-hand doesn't stop its use. | 2D62F (`combat.rs` `blow`) never tests the class's forbidden weapons (+0Eh, bit 2 hand to hand); only the equip check 98CE4 (`inventory.rs` `forbidden`) does, and bare hands are never equipped. | **Confirmed, fixed** (fix-investigate-2): `forbidden_h2h` - bare hands at chance 50 and damage rolled with +0Eh 0 and 4 alike, while 98CE4 refuses a forbidden dagger (box 42Ch). `FORBIDDEN_HAND_TO_HAND` (bit 16). |
| `ReadiedSpellRefund` | UESP: a readied spell's skill experience is given before casting, and cancelling refunds the points ([Exploits and Glitches](https://en.uesp.net/wiki/Daggerfall:Exploits_and_Glitches)). | 5AE5F / `spellbook.rs`. | **Confirmed for touch spells, fixed** (`TouchCancelPractice`, bit 15; fix-investigate). 425F2 action 1Eh refunds the points and takes the practice back from [195B40] + 47h, which for a held touch spell is address 47h. `confirm_fixes.py cancel_refund`: aimed 20 -> 30 points, uses 5 -> 4; touch 20 -> 30 points, uses 5 -> **5**. (An aimed spell's cancel is even.) |
| `OpenSpellAllDoors` | UESP: a minimal Open spell unlocks every town door (same page). | 7425E (`attack.rs` `use_door`): a waiting open spell opens on 1..100 at most its chance, the door's lock level never compared; TEXT.RSC's Open says "lock-level equal to or less than the caster's level". The chest (1345E) and entrance (`enter.rs`) paths do take the level off. | **Confirmed for 7425E's doors, fixed** (fix-investigate-2): `open_door` - a level-1 caster, chance 100, opens locks 1, 5, 19 and 25 (magically held). Not "every town door": entrances go through the level-aware path. `OPEN_SPELL_LOCK_LEVEL` (bit 17). |
| `DroppedGoldVanishes` | Daggerfall Unity's differences page: gold dropped is deleted ([Gameplay Differences](https://en.uesp.net/wiki/Daggerfall_Mod:Daggerfall_Unity/Gameplay_Differences)). | `inventory.rs` gold handling. | **Confirmed, fixed** (`DroppedGoldVanishes`, bit 19; fix-investigate-3): `drop_gold` - 40 typed of 100: 60 left, no object made. |
| `ItemMakerWeaponOnly` | Same page: the item maker offers weapon-only enchantments on any item. | `itemmaker.rs`. | **Confirmed for two types, fixed** (`ItemMakerWeaponOnly`, bit 23; fix-investigate-3): `item_maker` - 574DA offers types 0..0Eh on armour, ring and weapon alike, while "Low damage vs" (14h) is a weapon's only. "Vampiric effect" (6) has a form that works at range, so it stays. |
| `InfoArmourValues` | Same page: the INFO view shows lower armour values and wrong damage ranges than the paper doll. | `invwin.rs` info text. | **Confirmed, fixed as two** (`InfoArmourValue`, bit 21, `InfoDamageRange`, bit 22; fix-investigate-3): `info_figures` - leather +1 where the doll shows +3, the best plate +10 for +21; a dagger of the best metal 13 - 18 where the blow does 7 - 12. |
| `SkillsOver100` | UESP: skills raised past 100 by items get "chopped", and levels are lost on removal ([Hacking FALL.EXE](https://en.uesp.net/wiki/Tes2Mod:Hacking_FALL.EXE)). | `character.rs` level-up / `inventory.rs` equipment effects. | **Not in 1.07.213** (fix-investigate-3): `skills_over_100` - 3CCA3 takes the equipment's boosts off (66B7A) before its cap and puts them back (66C5B): 100+15 worn is 115 after the tally and 100 taken off. |
| `LycanthropyRecastCrash` | UESP: re-casting Lycanthropy crashes (Exploits and Glitches). | 5B24C searches only the spellbook; Lycanthropy (5Ch) lives under the saved class (kind 1Ch), which the spellbook's list also shows. | **Same as `RecastMissingSpell`** (fix-investigate-2): `lycan_recast` - answer 1, nothing found, 5AE5F readies a copy whose record is address 47h (id 0; in DOS the interrupt table). `RECAST_MISSING_SPELL` covers it: nothing cast, nothing spent (tests/fixes_investigate2.rs). |
| `LycanVampire` | UESP: a lycanthrope can be infected with vampirism, dreams, and never turns ([Lycanthropy](https://en.uesp.net/wiki/Daggerfall:Lycanthropy)). | `disease.rs` stage handling. | **Confirmed, fixed** (`LycanVampire`, bit 20; fix-investigate-3): `lycan_vampire` - a werewolf bitten has the curse pending (and its dream, rest.c), and when due 66352 refuses it silently. The refusal is the game's rule; the infection is the bug. |
| `ShortcutSaveThumbnail` | Found by the port (the benchmark's save showed stripes in its load-screen picture, in the original under DOSBox and in Daggerfall Unity alike). | 425F2 (`input.rs` `frame_input`): ctrl+B opens the save screen 7B222(1) directly; the thumbnail 7EE38 (`options.rs` `thumbnail`) is taken only by the options screen 4330A. | **Confirmed, fixed** (fix-thumbnail): `shortcut_thumb` - 425F2 with ctrl+B reaches 7B222 with no 7EE38 before it; 4330A calls 7EE38. IMAGE.RAW (7A4F9) writes whatever [147954] + 5DC0h held. `SHORTCUT_SAVE_THUMBNAIL` (bit 18). |

## From Daggerfall Unity's list (2026-12-29)

Daggerfall Unity's page of the original's bugs it corrects was compared with
the fixes here. Most were covered or are not in this version; these ten were
missing. Each was shown in FALL.EXE first (`harness/confirm_fixes.py`), and
all are in tests/fixes_unity.rs.

| Bit | Fix | Check | What FALL.EXE does |
|---|---|---|---|
| 31 | `CourtVitals` | `court_ways` | a fine alone leaves health 1, an acquittal 1, a banishment 1; a prison term 100 |
| 32 | `SentenceFavour` | `court_ways` | guilty with prison: the people [-9, -9], twice; found guilty: once; acquitted: legal -40, nothing given back |
| 33 | `LowEnduranceRest` | `endurance` | endurance 10/35/41/45/49/50/60 heal 2/5/6/6/6/6/7: 41 to 49 as well as 50 |
| 34 | `EnemyGuildGreeting` | `greeting` | an enemy guild's member is greeted at 20 whatever the standing was |
| 35 | `LockHint` | `lock_hint` | the player's level changes nothing; skill 100 on a lock of level 1 reads "magically held" |
| 36 | `EnemyArmourCap` | `armour_cap` | 51 and 55 become 60 |
| 37 | `RegionNames` | `province` | region 1 (race 1, Hammerfell): "High Rock" |
| 38 | `QuestVampireClan` | `vampire_clan` | clans 96h to 9Eh at random, whatever the region |
| 39 | `RegionalNews` | `regional_news` | region 5's crime wave and war are told in region 17 |
| 40 | `SharedTies` | `shared_ties` | five ties in common, the counter at 7: 7; none in common, at 7: 7 |

`LockHint` also covers a fault Unity's page doesn't name: from a chance of 95
the hint reads past its ten lines into "This is a magically held lock".

Left out, not looked into in the original: the "Vampiric Effect: When Strikes"
enchantment offered on armour and rings, racial oaths, created items that
never expire, shields that never wear, poison immunity ignored for enemies,
teleport spells without a cost, top-tier loot in some taverns, and region
borders one off in a table.

## From the DFQFIX test (2026-12-29)

- `QuestMapMark` (bit 41, tests/fixes_quests.rs; check `map_mark`). 118 of the
  shipped quests hold an action of type 13h or 14h, and it can name a person
  in a town. In region 1, with town number 18Fh (what M0B30Y08 gave), 306FE sets the
  byte 7 past the location table and 86314, leaving the region, faults. In the
  port the same quest, patched or not, left a save that could not be loaded.
- `QuestNowhere` (bit 42, tests/fixes_quests.rs; check `place_nowhere`). 31B8A
  asked for a building of kind 17h, which no town of region 17 has: 300 towns
  drawn and still drawing, the kind not given up. A tavern: the first town.
- Left as it is: a person sought in a dungeon elsewhere (87F76, 1E34D) for ever
  where the region has one dungeon of the kind and the player is at location 0.
  1E34D reads the dungeon by its rank among its kind, so that one is always
  dungeon 0. Seen with C0B00Y01 in region 1, patched or not.

## Read and set aside

These are kept bugs the port already notes, judged not worth a fix.

- **4B66E** fades faction reputations, setting a value below −100 to **+100** (`politics.rs`). Unreachable: every reputation change goes through 1B418 (`faction.rs` `add_rep`), which clamps to −100..100.
- **8EBFD** never drops the objects of quests numbered from 80h (signed compare, `quests.rs`). Quest numbers are handed out lowest-free-first from 1 (4C787), so this needs 127 quests running at once.
- **2F9EE**'s miss sound plays the special sound always rather than half the time (`combat.rs`). Sound only.
- **95F82**, a shield equipped with a two-handed weapon in 13h (`inventory.rs`). The two-hander fills 13h and 15h, and the shield's `equip_slot(15h)` displaces it, so the intended rule is unclear without a run. Left out.
- **2FC03**, strike-back armour: for groups from 4 the scan goes on in the attacker's slots (`damage.rs`). Rare and obscure.
- The other "(kept)" notes in `src/` (about 80) are mostly stale stack words, cosmetic text or unreachable branches.

## Proposed rounds

The rounds are disjoint by source file, so they can run in parallel. Each round adds its variants to the `Fix` enum (one line each; they'll merge as a union), a `m.fix(..)` branch at the place named, and a test. The test runs the original's case from `confirm_fixes.py` on the port: fix off matches the original, fix on gives the "should be".

1. **fix-combat**: `combat.rs`, `damage.rs`. `DodgingInverted`, `GroupBonusDropped`, `HandToHandExpertise` (with its option bit found), `StrikeDrainLoop`.
2. **fix-court**: `crime.rs`. `PleaSkillByValue`, `SentenceRepSign`.
3. **fix-creation-magic**: `custom.rs`, `spellbook.rs`. `MageryClearWipes`, `MageryOnlyLast`, `RecastMissingSpell`.
4. **fix-world-text**: `guild.rs`, `calendar.rs`. `GuildByteSign` (first trace where 91h/95h memberships come from, and say whether it's reachable), `HolidayNeverNamed`, `DateSuffix`.
5. **investigate** (no fixes until confirmed): `ai.rs` `ReflexesIgnored` (measure creatures' +82h in a turns session and the wait it gives). Then the unconfirmed table's creation and magic items (`MagicImmunityTooBroad`, `RestartKeepsItems`, `DiseaseWeaknessUnderflow`, `ReadiedSpellRefund`), each reproduced in `confirm_fixes.py` before it goes into a fix round.

## Sources

- UESP, [Daggerfall:Dodging](https://en.uesp.net/wiki/Daggerfall:Dodging), [Daggerfall:ClassMaker](https://en.uesp.net/wiki/Daggerfall:ClassMaker), [Daggerfall:Character Creation](https://en.uesp.net/wiki/Daggerfall:Character_Creation), [Daggerfall:Exploits and Glitches](https://en.uesp.net/wiki/Daggerfall:Exploits_and_Glitches), [Daggerfall:Lycanthropy](https://en.uesp.net/wiki/Daggerfall:Lycanthropy), [Daggerfall:Bugs](https://en.uesp.net/wiki/Daggerfall:Bugs), [Tes2Mod:Hacking FALL.EXE](https://en.uesp.net/wiki/Tes2Mod:Hacking_FALL.EXE), [Daggerfall Mod:Daggerfall Unity/Gameplay Differences](https://en.uesp.net/wiki/Daggerfall_Mod:Daggerfall_Unity/Gameplay_Differences), [Daggerfall:Temple of Kynareth](https://content1.uesp.net/wiki/Daggerfall:Temple_of_Kynareth)
- The install's PATCHED.TXT (1.07.212/213 notes: the fixes already made, such as the quest 115 crash and the Recall anchor in a locked house)
- The port's own "(kept)" notes in `src/`, and `re/decomp/fall.c`
