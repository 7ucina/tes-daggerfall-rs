//! guilds.c: guild memberships, joining, rank, guild services' odds, and
//! the counters behind the vampire and werebeast invitations.
//!
//! A membership is a child object of the player object ([195AA0]) of kind
//! 0Ah (flags +15h = 3) whose 0Dh-byte block holds:
//!   +0 byte  rank
//!   +2 byte  guild number (also tested as a bit mask by `membership_bits`)
//!   +3 word  faction id
//!   +5 dword game time joined
//! Guild skills: [187023 + 4*guild] points at an FFh-terminated list of
//! skill numbers; the player's skill values are the words at block
//! +9Dh + 6*skill. Rank thresholds by best skill: 186F08; by second best:
//! 186F12. Reputation: the word +1Dh of the faction [19671C] points at.

use crate::calendar::CLOCK;
use crate::cstring::strcpy_at;
use crate::machine::Machine;
use crate::object::{create_child, post_order};
use crate::random::range;

pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
/// The faction the reputation is read from.
pub const FACTION: u32 = 0x19_671C;
/// The walk's answer and keys (globals, as the original keeps them).
pub const FOUND: u32 = 0x19_5AF4;
pub const KEY_GUILD: u32 = 0x19_0D20;
pub const KEY_FACTION: u32 = 0x19_0DDC;
/// The membership made last.
pub const NEW_MEMBERSHIP: u32 = 0x1A_4A14;
const GUILD_SKILLS: u32 = 0x18_7023;
const BEST_THRESHOLDS: u32 = 0x18_6F08;
const SECOND_THRESHOLDS: u32 = 0x18_6F12;
/// 1 when outside under the sky.
const OUTDOORS: u32 = 0x17_89FA;
/// Where the invitation quest's file name goes.
const QUEST_FILE: u32 = 0x19_61F5;
const GUILDS_C: u32 = 0x17_5EAA;

pub trait GuildHooks {
    /// 67270 (disease.c): asked when the player record's +5Ch is set.
    fn infected(&mut self, m: &mut Machine) -> u32;
}

/// The walk over the player object's inventory with `visit` (8E3F7);
/// returns the block of the last object it chose, or 0.
fn walk(m: &mut Machine, visit: fn(&mut Machine, u32)) -> u32 {
    m.w32(FOUND, 0);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    post_order(m, first, &mut |m, o| {
        visit(m, o);
        0
    });
    match m.r32(FOUND) {
        0 => 0,
        o => o + 0x47,
    }
}

/// 70191: a membership whose guild byte equals the key (sign-extended,
/// so keys from 80h never match: the temples' 8Eh..95h) or whose faction
/// word equals the key. The GuildByteSign fix compares the key
/// zero-extended, but FFh (70239's "no guild") still matches nothing.
fn visit_guild(m: &mut Machine, o: u32) {
    if m.r8(o) != 0xA {
        return;
    }
    let key = if m.fix(&crate::fixes::GUILD_BYTE_SIGN) && m.r8(KEY_GUILD) != 0xFF {
        m.r8(KEY_GUILD) as i32
    } else {
        m.r8(KEY_GUILD) as i8 as i32
    };
    if key == m.r8(o + 0x49) as i32 {
        m.w32(FOUND, o);
    }
    if m.r16(KEY_FACTION) == m.r16(o + 0x4A) {
        m.w32(FOUND, o);
    }
}

/// 701F1: a membership whose guild byte shares a bit with the key.
fn visit_bits(m: &mut Machine, o: u32) {
    if m.r8(o) == 0xA && (m.r8(KEY_GUILD) as i8 as i32) & (m.r8(o + 0x49) as i32) != 0 {
        m.w32(FOUND, o);
    }
}

/// 702A0: the player's membership of `guild` - or of faction 0, whose
/// word the search also takes (kept); the last one found wins.
pub fn membership(m: &mut Machine, guild: u32) -> u32 {
    m.w16(KEY_FACTION, 0);
    m.w8(KEY_GUILD, guild as u8);
    walk(m, visit_guild)
}

/// 70239: the membership of faction `id`.
pub fn membership_of_faction(m: &mut Machine, id: u32) -> u32 {
    m.w8(KEY_GUILD, 0xFF);
    m.w16(KEY_FACTION, id as u16);
    walk(m, visit_guild)
}

/// 70308: a membership whose guild byte shares a bit with `mask`.
pub fn membership_bits(m: &mut Machine, mask: u32) -> u32 {
    m.w16(KEY_FACTION, 0);
    m.w8(KEY_GUILD, mask as u8);
    walk(m, visit_bits)
}

/// 6F484: whether a guild service of `kind` comes through: kind 4 asks the
/// membership of guild 0, kinds below 3 that of guild 3; the odds are
/// (rank + 1) * 5 in 100.
pub fn service_odds(m: &mut Machine, kind: u32) -> u32 {
    let guild = if kind == 4 {
        0
    } else if (kind as i32) < 3 {
        3
    } else {
        return 0;
    };
    let block = membership(m, guild);
    if block == 0 {
        return 0;
    }
    let need = (m.r8(block) as i32 + 1) * 5;
    (range(m, 1, 100).unwrap() <= need) as u32
}

/// 700EE: the best of the player's skills in the FFh-terminated list at
/// `list`, skipping skill `except`: (value, skill). The first entry is
/// looked at even when it is FFh. When no skill beats -1 the value is -1
/// and the skill (None here) a stale stack word [ebp-18h] - which no
/// caller can see: the only callers (6FF7E, 7000C) pass it on as the
/// skill a second call skips, and with no skill above -1 that call finds
/// none either, whatever it skips.
pub fn best_skill(m: &Machine, list: u32, except: u32) -> (i32, Option<u32>) {
    let player = m.r32(PLAYER);
    let mut best = -1;
    let mut skill = None;
    let mut i = 0u32;
    loop {
        let s = m.r8(list.wrapping_add(i)) as u32;
        let v = m.r16(player.wrapping_add(s * 6 + 0x9D)) as i16 as i32;
        if v > best && s != except {
            best = v;
            skill = Some(s);
        }
        i += 1;
        // a list off the table (a guild number from an unknown faction)
        // may run past memory, where the original faults
        if m.r8(list.wrapping_add(i)) == 0xFF || m.faulted() {
            break;
        }
    }
    (best, skill)
}

/// The skill a second 700EE call skips: the first call's (stale when it
/// found none - see best_skill - and then any value gives the same).
fn skipping(skill: Option<u32>) -> u32 {
    skill.unwrap_or(0xFFFF_FFFF)
}

fn reputation(m: &Machine) -> i32 {
    m.r16(m.r32(FACTION) + 0x1D) as i16 as i32
}

/// 6FF7E: may the player join `guild`? 0 yes, 1 reputation below 0, 2
/// best guild skill under 22 or second best under 4.
pub fn join_check(m: &mut Machine, guild: u32) -> u32 {
    if reputation(m) < 0 {
        return 1;
    }
    let list = m.r32(GUILD_SKILLS.wrapping_add(guild.wrapping_mul(4)));
    let (first, skill) = best_skill(m, list, 0xFFFF_FFFF);
    if first < 0x16 {
        return 2;
    }
    let (second, _) = best_skill(m, list, skipping(skill));
    if second < 4 { 2 } else { 0 }
}

/// Index of the first threshold not below `v`.
fn threshold(m: &Machine, table: u32, v: i32) -> i32 {
    // a skill of 100h and up meets no byte: the original walks on to the
    // top of memory and faults there (a guarded read past it gives 0 and
    // latches - stop at the latch, or the port would spin forever)
    let mut i = 0u32;
    while (m.r8(table.wrapping_add(i)) as i32) < v && !m.faulted() {
        i += 1;
    }
    i as i32
}

/// 7000C: the rank the player stands to hold in `guild`: the least of
/// reputation / 10 and the steps reached by the best and second-best
/// guild skills, at most 9 (negative reputation gives a negative rank).
pub fn rank_for(m: &mut Machine, guild: u32) -> i32 {
    let rank = reputation(m) / 10;
    let list = m.r32(GUILD_SKILLS.wrapping_add(guild.wrapping_mul(4)));
    let (first, skill) = best_skill(m, list, 0xFFFF_FFFF);
    let (second, _) = best_skill(m, list, skipping(skill));
    let i = threshold(m, BEST_THRESHOLDS, first);
    let j = threshold(m, SECOND_THRESHOLDS, second);
    rank.min(i).min(j).min(9)
}

/// 70370: count `n` towards an invitation. Kind 5 counts at player +222h
/// (until 100 - done) and once past 5 sets the date at +211h a fortnight
/// and more ahead (10E0h minutes); any other kind first notes the time
/// (+60h) and +5Ch into +7Eh when +5Ch is set and 67270 says so, then
/// counts at +21Fh, dating +215h once past 14.
pub fn count_toward(m: &mut Machine, h: &mut impl GuildHooks, kind: u32, n: u32) {
    let p = m.r32(PLAYER);
    if kind == 5 {
        if m.r32(p + 0x211) != 0 || m.r8(p + 0x222) == 100 {
            return;
        }
        let c = m.r8(p + 0x222).wrapping_add(n as u8);
        m.w8(p + 0x222, c);
        if c >= 6 {
            let t = m.r32(CLOCK).wrapping_add(0x10E0);
            m.w32(p + 0x211, t);
        }
        return;
    }
    if m.r32(p + 0x5C) != 0 && h.infected(m) != 0 {
        let t = m.r32(CLOCK);
        m.w32(p + 0x60, t);
        let w = m.r16(p + 0x5C);
        m.w16(p + 0x7E, w);
    }
    let p = m.r32(PLAYER);
    if m.r32(p + 0x215) != 0 || m.r8(p + 0x21F) == 100 {
        return;
    }
    let c = m.r8(p + 0x21F).wrapping_add(n as u8);
    m.w8(p + 0x21F, c);
    if c >= 0xF {
        let t = m.r32(CLOCK).wrapping_add(0x10E0);
        m.w32(p + 0x215, t);
    }
}

/// 70496: when an invitation's date has passed and the player is outside,
/// close its counter (100) and name its quest file: O0A0AL00.QBN for the
/// +222h count, L0A01L00.QBN for the +21Fh one.
pub fn invitations_due(m: &mut Machine) {
    for (count, date, file, line) in [(0x222, 0x211, 0x17_6089, 0x4D1), (0x21F, 0x215, 0x17_6096, 0x4DB)] {
        let p = m.r32(PLAYER);
        let due = m.r32(p + date);
        if m.r8(p + count) != 100 && due != 0 && due < m.r32(CLOCK) && m.r8(OUTDOORS) == 1 {
            m.w8(p + count, 100);
            m.w32(p + date, 0);
            strcpy_at(m, QUEST_FILE, file, 0xD, GUILDS_C, line);
        }
    }
}

/// 70624: make the player a member: faction `id`, guild `guild`, rank 0,
/// joined now. Returns the membership's block (also left in 1A4A14).
/// None where the object pool is exhausted.
pub fn join(m: &mut Machine, id: u32, guild: u32) -> Option<u32> {
    let o = create_child(m, m.r32(PLAYER_OBJECT), 0, 0xD)?;
    m.w8(o, 0xA);
    m.w16(o + 0x15, 3);
    let block = o + 0x47;
    m.w32(NEW_MEMBERSHIP, block);
    m.w16(block + 3, id as u16);
    m.w8(block + 2, guild as u8);
    let t = m.r32(CLOCK);
    m.w32(block + 5, t);
    m.w8(block, 0);
    Some(block)
}
