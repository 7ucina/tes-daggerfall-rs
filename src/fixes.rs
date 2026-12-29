//! The optional fixes: the original's own bugs, each corrected only when
//! asked (docs/fixes.md). Off - the default but in the game played - the port is the
//! original to the byte, bugs included, and every test runs so. A fix is a
//! `Fix` here, listed in `ALL`, and a branch `if m.fix(&fixes::NAME)` at
//! the faulty spot of the routine that has the bug; its test shows the
//! original's behaviour with the fix off and the corrected one with it on.
use crate::machine::Machine;

/// One fix: its bit in `Machine::fixes`, its name (daggerfall --fix),
/// what it corrects (a line) and where the bug is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fix {
    pub bit: u32,
    pub name: &'static str,
    pub summary: &'static str,
    /// The routine(s) in FALL.EXE and the faulty logic.
    pub cause: &'static str,
}

/// DodgingInverted (round fix-combat).
pub const DODGING_INVERTED: Fix = Fix {
    bit: 0,
    name: "DodgingInverted",
    summary: "Dodging protects the target instead of spoiling the attacker's aim",
    cause: "2E032: the to-hit roll takes off [attacker + 115h] / 4, the attacker's own Dodging",
};

/// GroupBonusDropped (round fix-combat).
pub const GROUP_BONUS_DROPPED: Fix = Fix {
    bit: 1,
    name: "GroupBonusDropped",
    summary: "Bonus to hit / phobia vs a group, and items' extra damage vs a group, count",
    cause: "2E55C returns 0 at the list's -1 end marker instead of the sum so far",
};

/// HandToHandExpertise (round fix-combat).
pub const HAND_TO_HAND_EXPERTISE: Fix = Fix {
    bit: 2,
    name: "HandToHandExpertise",
    summary: "Expertise in Hand-to-Hand applies to bare hands",
    cause: "2D62F excludes skill 1Eh before the class's expertise bit is tested",
};

/// StrikeDrainLoop (round fix-combat).
pub const STRIKE_DRAIN_LOOP: Fix = Fix {
    bit: 3,
    name: "StrikeDrainLoop",
    summary: "A draining weapon's strike can't freeze the game",
    cause: "2E2CF: the drain's 1d6 (and the cap's sum) land in the enchantment loop's counter",
};

/// PleaSkillByValue (round fix-court).
pub const PLEA_SKILL_BY_VALUE: Fix = Fix {
    bit: 4,
    name: "PleaSkillByValue",
    summary: "A plea practises Etiquette or Streetwise, not a byte of the equipment",
    cause: "2118B step 8 passes the skill's value to 3D01C where its number belongs",
};

/// SentenceRepSign (round fix-court).
pub const SENTENCE_REP_SIGN: Fix = Fix {
    bit: 5,
    name: "SentenceRepSign",
    summary: "A good legal reputation shortens sentences and fines",
    cause: "20C87: base - rep*mult below 0 and base + rep*mult above, i.e. base + abs(rep)*mult",
};

/// MageryClearWipes (round fix-creation-magic).
pub const MAGERY_CLEAR_WIPES: Fix = Fix {
    bit: 6,
    name: "MageryClearWipes",
    summary: "Removing Increased Magery keeps the other advantages in its word",
    cause: "551B1 kind 8 cleared sets the whole flags word [class + 4] to 1400h",
};

/// MageryOnlyLast (round fix-creation-magic).
pub const MAGERY_ONLY_LAST: Fix = Fix {
    bit: 7,
    name: "MageryOnlyLast",
    summary: "Of several Increased Magery picks the strongest counts, not the last",
    cause: "551B1 kind 8 set replaces bits 10..12 with the new pick",
};

/// RecastMissingSpell (round fix-creation-magic).
pub const RECAST_MISSING_SPELL: Fix = Fix {
    bit: 8,
    name: "RecastMissingSpell",
    summary: "Re-casting a spell no longer in the book does nothing",
    cause: "5B24C: no match leaves FOUND 0 and readies a copy made from address 47h",
};

/// GuildByteSign (round fix-world-text).
pub const GUILD_BYTE_SIGN: Fix = Fix {
    bit: 9,
    name: "GuildByteSign",
    summary: "Memberships with guild bytes from 80h are found (breath, journey discount)",
    cause: "70191 compares the key sign-extended with the zero-extended guild byte",
};

/// HolidayNeverNamed (round fix-world-text).
pub const HOLIDAY_NEVER_NAMED: Fix = Fix {
    bit: 10,
    name: "HolidayNeverNamed",
    summary: "%hol names the region's holiday",
    cause: "4A8DB stops at the first entry's region byte FFh, always answering 0",
};

/// DateSuffix (round fix-world-text).
pub const DATE_SUFFIX: Fix = Fix {
    bit: 11,
    name: "DateSuffix",
    summary: "Dates read 21st, 22nd, 23rd",
    cause: "4AA7D indexes the suffix by the 0-based day capped at 3",
};

/// ReflexesIgnored (round fix-investigate).
pub const REFLEXES_IGNORED: Fix = Fix {
    bit: 12,
    name: "ReflexesIgnored",
    summary: "Monsters attack at the pace of the reflexes chosen, not always the fastest",
    cause: "615E0: a creature's attack wait adds ([creature + 82h] - 2) * 450, a byte moninit 78566 never sets (0: very high), not the player's reflexes",
};

/// RestartKeepsItems (round fix-investigate).
pub const RESTART_KEEPS_ITEMS: Fix = Fix {
    bit: 13,
    name: "RestartKeepsItems",
    summary: "Restarting at the end of creation drops the earlier background's items",
    cause: "3A3CE: generate.c's RESTART loops back clearing only the record and the class; the items 245EF gave stay on the player's entity",
};

/// DiseaseSaveInverted (round fix-investigate).
pub const DISEASE_SAVE_INVERTED: Fix = Fix {
    bit: 14,
    name: "DiseaseSaveInverted",
    summary: "Resisting disease protects from it; critical weakness no longer makes immune",
    cause: "65937/65A8C (disease.c): the saving throw 8ADC3 answers the share that lands, and 100 (the save failed) is taken as escaping",
};

/// TouchCancelPractice (round fix-investigate; the catalogue's
/// ReadiedSpellRefund).
pub const TOUCH_CANCEL_PRACTICE: Fix = Fix {
    bit: 15,
    name: "TouchCancelPractice",
    summary: "Cancelling a readied touch spell takes back its practice as well as refunding it",
    cause: "425F2 action 1Eh: the practice is taken back from [195B40] + 47h, the aimed spell's, which for a touch spell is address 47h",
};

/// ForbiddenHandToHand (round fix-investigate-2).
pub const FORBIDDEN_HAND_TO_HAND: Fix = Fix {
    bit: 16,
    name: "ForbiddenHandToHand",
    summary: "A class that forbids Hand-to-Hand can't strike bare-handed",
    cause: "2D62F never tests the class's forbidden weapons (+0Eh, bit 2 hand to hand); only the equip check 98CE4 does, and bare hands are never equipped",
};

/// OpenSpellLockLevel (round fix-investigate-2; the catalogue's
/// OpenSpellAllDoors).
pub const OPEN_SPELL_LOCK_LEVEL: Fix = Fix {
    bit: 17,
    name: "OpenSpellLockLevel",
    summary: "An Open spell opens a door only up to the caster's level, as its text says",
    cause: "7425E: a waiting open spell opens on 1..100 at most its chance, the door's lock level (+17h) never compared - even a magically held one",
};

/// ShortcutSaveThumbnail (round fix-thumbnail).
pub const SHORTCUT_SAVE_THUMBNAIL: Fix = Fix {
    bit: 18,
    name: "ShortcutSaveThumbnail",
    summary: "A game saved with ctrl+B gets a thumbnail of the screen, not stale stripes",
    cause: "425F2 opens the save screen 7B222(1) on ctrl+B without the screen's thumbnail 7EE38, which only the options screen 4330A takes; IMAGE.RAW gets whatever [147954] + 5DC0h last held",
};

/// DroppedGoldVanishes (round fix-investigate-3).
pub const DROPPED_GOLD_VANISHES: Fix = Fix {
    bit: 19,
    name: "DroppedGoldVanishes",
    summary: "Gold dropped lies in the pile and can be picked up again",
    cause: "97DE2 takes the amount typed off the player's gold (+85h) and makes nothing of it",
};

/// LycanVampire (round fix-investigate-3).
pub const LYCAN_VAMPIRE: Fix = Fix {
    bit: 20,
    name: "LycanVampire",
    summary: "A werebeast isn't infected with a second curse (its dream) that never takes hold",
    cause: "2F2FA/2F288 test the level and the state (+43h) but not lycanthropy, which 66352/66D3C refuse when 676A4 comes to the curse",
};

/// InfoArmourValue (round fix-investigate-3; the catalogue's
/// InfoArmourValues, its armour half).
pub const INFO_ARMOUR_VALUE: Fix = Fix {
    bit: 21,
    name: "InfoArmourValue",
    summary: "An armour's INFO gives the value the paper doll shows, not half of it",
    cause: "46A00 (%mod) divides the armour's value 4CF37 by 10, the doll's numbers (92ED8) by 5",
};

/// InfoDamageRange (round fix-investigate-3; the catalogue's
/// InfoArmourValues, its damage half).
pub const INFO_DAMAGE_RANGE: Fix = Fix {
    bit: 22,
    name: "InfoDamageRange",
    summary: "A weapon's INFO gives the damage it does, not twice its material's bonus",
    cause: "49BAD (%wdm) adds a fifth of the material's word (17CF72), the blow 2D62F a tenth",
};

/// ItemMakerWeaponOnly (round fix-investigate-3).
pub const ITEM_MAKER_WEAPON_ONLY: Fix = Fix {
    bit: 23,
    name: "ItemMakerWeaponOnly",
    summary: "The item maker offers \"Cast when strikes\" and \"Potent vs\" for weapons only",
    cause: "574DA keeps only type 14h (\"Low damage vs\") for weapons; types 2 and 4, which nothing but a striking weapon's block is read for (2E2CF, 2E55C), are offered and charged on any item",
};

/// IndoorMapModels (play test 2026-12-28).
pub const INDOOR_MAP_MODELS: Fix = Fix {
    bit: 24,
    name: "IndoorMapModels",
    summary: "Opening the map inside a building can't end the game or draw stray models",
    cause: "83EDF: the switch's kind 2Bh (a building) falls through into kind 6, taking the building's number and record for a model; one the archive hasn't is fatal (\"Code: 1751 not found in arch3d.bsa\")",
};

/// LoadScreenBack (play test 2026-12-28).
pub const LOAD_SCREEN_BACK: Fix = Fix {
    bit: 25,
    name: "LoadScreenBack",
    summary: "Escape or an empty slot on the title's load screen goes back to the title, not into a game with no character",
    cause: "7B715 clears the back byte [190D16] though 7A983 found no save, and Escape leaves it as it was; 3A56F takes 0 for a game loaded",
};

/// QuestWithoutText (play test 2026-12-28).
pub const QUEST_WITHOUT_TEXT: Fix = Fix {
    bit: 26,
    name: "QuestWithoutText",
    summary: "Merchants and nobles no longer offer the quests whose texts the game lacks",
    cause: "4C274 lists every QBN file by name; A0C00Y04, R0C40Y23 and others have no QRC, and 3EAB4 then reads stale stack words",
};

/// QuestPlaceTwice (play test 2026-12-28).
pub const QUEST_PLACE_TWICE: Fix = Fix {
    bit: 27,
    name: "QuestPlaceTwice",
    summary: "Two quests never use the same building or person, which ended the game at the next save",
    cause: "345A5 misses a place's building (its holder, kind 28h, has the id), and 32A05 makes a person taken already a stand-in of a fixed id; 6A1FD then finds two: \"Duplicate quest map ID.\"",
};

/// HeldSpellLeft (play test 2026-12-28, seen in FALL.EXE).
pub const HELD_SPELL_LEFT: Fix = Fix {
    bit: 28,
    name: "HeldSpellLeft",
    summary: "A spell readied and then deleted with its place (a touch spell of an item's, on leaving a dungeon) is no longer held",
    cause: "the exit deletes the dungeon's objects, the item's copy of the spell (5A91A) among them, but not [195B48]; E or the touch then reads freed memory: \"DaggerFall has detected the error 2.\"",
};

/// 2F369 (damage.rs `black_out`): the two weeks a nymph's blows cost roll
/// for an encounter each twelfth minute.
pub const COLLAPSE_CROWD: Fix = Fix {
    bit: 29,
    name: "CollapseCrowd",
    summary: "Collapsing for two weeks in the wild no longer wakes the player among a hundred creatures, or ends the game",
    cause: "2F369 passes 4EC0h minutes with the encounter rolls on ([196294] 0; a journey, a prison term and the vampire's burial set it), so some 56 creatures and more stand in one spot; with too many kinds in view: \"Insufficient texture memory...\"",
};

/// 26476 (turnmisc.rs `night_events`) and 4BA0F (passing.rs `rulers_due`,
/// `loans_due`): a loan overdue is looked for in the first region's account
/// alone.
pub const LOAN_COLLECTORS: Fix = Fix {
    bit: 30,
    name: "LoanCollectors",
    summary: "A loan not paid back brings one party of collectors a day and costs its own region's favour, wherever it was taken",
    cause: "26476 and 4BA0F count the 62 regions but never step from the first one's account (+0Dh each): a loan of the Alik'r Desert sends 62 parties at once and every region's standing falls, any other is forgotten; and 4BA0F compares the due minute with a clock already moved to the end of a rest or journey",
};

/// 2118B's ways out of the court but the prison's (crime.rs `court_step`).
pub const COURT_VITALS: Fix = Fix {
    bit: 31,
    name: "CourtVitals",
    summary: "Whoever leaves the court acquitted, banished or for a fine alone is healed, as after a prison term",
    cause: "2118B restores the vitals (21775) in step 3, the prison's, alone: the other ways out (a fine paid in step 1, steps 5 and 9) leave the player with the 1 health of the arrest",
};

/// 21603 (crime.rs `convict`) and 2118B.
pub const SENTENCE_FAVOUR: Fix = Fix {
    bit: 32,
    name: "SentenceFavour",
    summary: "A sentence served mends the standing with the region's people, once; an acquittal mends it too",
    cause: "21603 gives back half the legal reputation the crime cost and takes a quarter of it from the region's people, whose standing the crime lowered already (21597: both down); a guilty plea calls it in step 1 and again in step 3; step 9, an acquittal, never does",
};

/// 71606 (rest.rs `recover_hour`).
pub const LOW_ENDURANCE_REST: Fix = Fix {
    bit: 33,
    name: "LowEnduranceRest",
    summary: "Endurance below 50 slows healing by the point a ten it should: 41 to 49 lose one, not none",
    cause: "71606 divides (endurance - 50) by 10 toward zero, so below 50 the modifier is one short of the character sheet's",
};

/// 18BDC (converse.rs `relation`).
pub const ENEMY_GUILD_GREETING: Fix = Fix {
    bit: 34,
    name: "EnemyGuildGreeting",
    summary: "A guild that is an enemy of the person's own lowers their welcome by 20, not sets it to 20",
    cause: "18BDC: [1966AC] = 14h where the guild's other ties add to it (+15, +10, +5, -5): with a bad name an enemy's membership is a help",
};

/// 138E4 (attack.rs `judge_lock`), from 7425E's doors inside.
pub const LOCK_HINT: Fix = Fix {
    bit: 35,
    name: "LockHint",
    summary: "What a lock looks like tells the chance to pick it: the level counts on doors inside, and an easy lock isn't called magically held",
    cause: "138E4 judges skill - 5 * lock whatever the door, while 1345E picks those inside by skill + 5 * (level - lock); and from 95 up its table of ten lines runs on into the next one, \"This is a magically held lock\"",
};

/// 792C1 (monster.rs `equip`).
pub const ENEMY_ARMOUR_CAP: Fix = Fix {
    bit: 36,
    name: "EnemyArmourCap",
    summary: "An enemy's armour of 51 to 60 stays what it is, not 60",
    cause: "792C1: the values above 50 are set to 60, the cap itself",
};

/// 4747E (%ef), 48596, 48160 (%lp), 46754 (text.rs `handler`).
pub const REGION_NAMES: Fix = Fix {
    bit: 37,
    name: "RegionNames",
    summary: "Hammerfell's shops have Redguard names, and its people don't say they live in High Rock",
    cause: "[196267], the race the names and provinces are picked by, is read four times and never written: 0, a Breton's; the regions' own races are at 1841E3",
};

/// 31B8A (qinit.rs `place`): a person of faction type 6.
pub const QUEST_VAMPIRE_CLAN: Fix = Fix {
    bit: 38,
    name: "QuestVampireClan",
    summary: "A quest's vampires are of the player's own clan (a vampire's quests) or the region's, not of any",
    cause: "31B8A takes a random faction of the type asked for, the nine clans of type 6 alike, though the region (+23h) and the player (+21Dh) have theirs",
};

/// 1D54B (rumour.rs `tellable`).
pub const REGIONAL_NEWS: Fix = Fix {
    bit: 39,
    name: "RegionalNews",
    summary: "A region's crime wave or war is talked of there, not everywhere",
    cause: "1D54B compares a rumour's region (+8) for the notice boards' news alone, though 1CF3E writes it for the general news of a region too (events 0 and 0Bh)",
};

/// 1AEF9 (world.rs `affinity`).
pub const SHARED_TIES: Fix = Fix {
    bit: 40,
    name: "SharedTies",
    summary: "Factions with friends and foes in common keep and make alliances more readily",
    cause: "1AEF9 goes through the allies and enemies of both, drops every answer and returns the walk counter [195B84], whatever it was left at",
};
pub const QUEST_MAP_MARK: Fix = Fix {
    bit: 41,
    name: "QuestMapMark",
    summary: "A quest that marks a person's place on the map can't stop the game at the next journey or load",
    cause: "306FE (quest actions 13h, 14h) counts the region's dungeons up to the word +1Bh of what the action names, which for a person in a town is the town's number, not a dungeon's; where the region has fewer it marks the record past the table's end, in the next heap block, and freeing the table then faults",
};
pub const QUEST_NOWHERE: Fix = Fix {
    bit: 42,
    name: "QuestNowhere",
    summary: "A quest that asks for a building its region hasn't got takes another, and no longer freezes the game",
    cause: "31B8A gives up the building asked for (+04h to -6, any) after 50 tries, but counts only the picks another quest uses, not the towns with none: where no town has one it draws for ever",
};

/// Every fix, by bit. Bits 0..11 the catalogue's confirmed twelve
/// (docs/fixes-catalogue.md), 12..15 fix-investigate's, 16..17
/// fix-investigate-2's, 18 fix-thumbnail's, 19..23
/// fix-investigate-3's, 24..29 the play test's of 2026-12-28, 30 of
/// 2026-12-29, 31..40 those of Daggerfall Unity's the port lacked, 41 and 42 found
/// with the DFQFIX quests; the next free bit is 43.
pub const ALL: &[Fix] = &[
    DODGING_INVERTED,
    GROUP_BONUS_DROPPED,
    HAND_TO_HAND_EXPERTISE,
    STRIKE_DRAIN_LOOP,
    PLEA_SKILL_BY_VALUE,
    SENTENCE_REP_SIGN,
    MAGERY_CLEAR_WIPES,
    MAGERY_ONLY_LAST,
    RECAST_MISSING_SPELL,
    GUILD_BYTE_SIGN,
    HOLIDAY_NEVER_NAMED,
    DATE_SUFFIX,
    REFLEXES_IGNORED,
    RESTART_KEEPS_ITEMS,
    DISEASE_SAVE_INVERTED,
    TOUCH_CANCEL_PRACTICE,
    FORBIDDEN_HAND_TO_HAND,
    OPEN_SPELL_LOCK_LEVEL,
    SHORTCUT_SAVE_THUMBNAIL,
    DROPPED_GOLD_VANISHES,
    LYCAN_VAMPIRE,
    INFO_ARMOUR_VALUE,
    INFO_DAMAGE_RANGE,
    ITEM_MAKER_WEAPON_ONLY,
    INDOOR_MAP_MODELS,
    LOAD_SCREEN_BACK,
    QUEST_WITHOUT_TEXT,
    QUEST_PLACE_TWICE,
    HELD_SPELL_LEFT,
    COLLAPSE_CROWD,
    LOAN_COLLECTORS,
    COURT_VITALS,
    SENTENCE_FAVOUR,
    LOW_ENDURANCE_REST,
    ENEMY_GUILD_GREETING,
    LOCK_HINT,
    ENEMY_ARMOUR_CAP,
    REGION_NAMES,
    QUEST_VAMPIRE_CLAN,
    REGIONAL_NEWS,
    SHARED_TIES,
    QUEST_MAP_MARK,
    QUEST_NOWHERE,
];

/// The fix named `name` (without regard to case).
pub fn by_name(name: &str) -> Option<&'static Fix> {
    ALL.iter().find(|f| f.name.eq_ignore_ascii_case(name))
}

/// The mask with every fix on.
pub fn all() -> u64 {
    ALL.iter().fold(0, |m, f| m | 1 << f.bit)
}

/// The mask of the fixes named in `list` (comma-separated; "all" for all).
/// Err with the first name not known.
pub fn parse(list: &str) -> Result<u64, String> {
    let mut mask = 0;
    for name in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if name.eq_ignore_ascii_case("all") {
            mask |= all();
            continue;
        }
        let f = by_name(name).ok_or_else(|| format!("no fix named {name}"))?;
        mask |= 1 << f.bit;
    }
    Ok(mask)
}

impl Machine {
    /// Whether fix `f` is on.
    pub fn fix(&self, f: &Fix) -> bool {
        self.fixes & 1 << f.bit != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixes_are_well_formed() {
        for (i, f) in ALL.iter().enumerate() {
            assert!(f.bit < 64, "{}: bit {}", f.name, f.bit);
            assert!(ALL[..i].iter().all(|g| g.bit != f.bit && !g.name.eq_ignore_ascii_case(f.name)), "{} twice", f.name);
            assert!(!f.summary.is_empty() && !f.cause.is_empty(), "{}: undocumented", f.name);
        }
        assert_eq!(parse("").unwrap(), 0);
        assert_eq!(parse("all").unwrap(), all());
        assert!(parse("NoSuchFix").is_err());
    }
}
