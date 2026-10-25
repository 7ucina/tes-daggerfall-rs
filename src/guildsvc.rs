//! guilds.c's services (the guild hall's dispatcher 6DC35 and what it
//! reaches: joining and promotion, the temples' healing, curing and
//! blessings, donations, the Mages Guild's spell list, the knightly
//! orders' armour and their rank-9 assignment) and daedra.c's
//! summoning 202C5.
//!
//! The building's faction is the word +12h of [195A9C]; its record goes
//! into [19671C] and the player's membership of it (guild.rs) into
//! [1A4A14] (block: +0 rank, +2 guild number, +3 faction id, +5 joined,
//! +9 the armour ranks drawn, a bit mask). The guild number comes from the
//! faction's id (70EC0): 0..3 the four guilds, 44h..4Dh the knightly
//! orders (bit 40h), 8Eh..95h the temples (bit 80h), -1 none; one may
//! not join a second order or temple. The person clicked is at [195B50]: +47h the
//! service it offers (a word), +26h set for a quest giver who talks
//! instead, +1Fh its id.
//!
//! The screens (the hall's menu 7110F, item and spell windows, the
//! spellmaker, pictures), messages and the person's conversation are
//! reached through `ServiceHooks::call` by address; the rules run here.
//! Rank checks fail into message C1Ch at the end. Where the membership
//! pointer is 0 the original still reads its rank and guild bytes - from
//! low memory - and so does the port.

use crate::calendar::{CLOCK, holiday_today};
use crate::cstring::{memcpy_at, memset_at, strcpy_at};
use crate::damage::question;
use crate::disease::{CurseHooks, cure_diseases, skill_bonuses_off, skill_bonuses_on};
use crate::disk::sprintf_at;
use crate::faction;
use crate::guild::{FOUND, join_check, membership_bits, membership_of_faction, rank_for};
use crate::itemgen::{ItemHooks, item_in_range, item_of_kind};
use crate::machine::Machine;
use crate::money::{can_afford, take_gold};
use crate::object::{create_child, delete_children, delete_one, delete_tree, find_item, move_to, post_order};
use crate::random::{range, rand, srand};
use crate::spell::spell_cost;
use crate::trade::{TradeHooks, spell_price};

const SHOP: u32 = 0x19_5A9C;
const FACTION: u32 = 0x19_671C;
const MEMBERSHIP: u32 = 0x1A_4A14;
const NPC: u32 = 0x19_5B50;
const NPC_ID_HIGH: u32 = 0x1A_4A1A;
/// Set when something was put in the basket for the player to take.
const GIVEN: u32 = 0x1A_4A1C;
/// Joining is offered once (the counter's first step).
const JOIN_ASKED: u32 = 0x1A_4A1D;
const BASKET: u32 = 0x19_60D9;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const WORLD: u32 = 0x19_5AC4;
const REGION: u32 = 0x19_6268;
const SPELL_FACTOR: u32 = 0x17_88DF;
const ANSWER: u32 = 0x19_6271;
const PRICE: u32 = 0x19_5D30;
const OUTDOORS: u32 = 0x17_89FA;
/// Per guild (1Ah apart): the messages for too-low skills, bad standing,
/// the offer to join, then one per rank.
const JOIN_TEXTS: u32 = 0x18_707B;
const GUILDS_C: u32 = 0x17_5EAA;
const DAEDRA_C: u32 = 0x17_0634;
const SENTINEL: u32 = 0x9797_9797;
const NEED_RANK: u32 = 0xC1C;

/// A temple's services (see `serve`).
type Temple = (u32, &'static [(u32, u32, u8)], u32, u32, u32, u32);

pub trait ServiceHooks {
    /// A routine outside the services, called with `args` (EAX, EDX, ...).
    /// Returns its EAX where the caller uses it.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The hooks of the ported callees, through `call`.
struct Via<'a, H>(&'a mut H);

/// The item window's view of the services' hooks (its unported callees
/// by address).
struct Calls<'a, H>(&'a mut H);

impl<H: ServiceHooks> crate::building::BuildingHooks for Calls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// 922F6: the item window over `pile` (shop kind `kind`, picture `pic`),
/// run for real (invwin.rs); None where it faults.
fn open_window<H: ServiceHooks>(m: &mut Machine, h: &mut H, pile: u32, kind: u32, pic: u32) -> Option<()> {
    crate::invwin::open_over(m, &mut crate::building::ByCall(&mut Calls(h)), pile, kind, pic)
}

/// Becoming a vampire passes time for real (time.rs); its callees go to
/// `call` by address.
impl<H: ServiceHooks> crate::time::TimeHooks for Via<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

impl<H: ServiceHooks> CurseHooks for Via<'_, H> {
    fn redraw(&mut self, m: &mut Machine) {
        self.0.call(m, 0x5_8E15, &[0, 0]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.call(m, 0x3_F09F, &[id, flag]);
    }
    fn load_location(&mut self, m: &mut Machine, index: u32) -> u32 {
        self.0.call(m, 0x1_E34D, &[index])
    }
    fn place(&mut self, m: &mut Machine, region: u32, kind: u32, word: u32, zero: u32) {
        self.0.call(m, 0x8_76AD, &[region, kind, word, zero]);
    }
    fn place_flag(&mut self, m: &mut Machine, obj: u32, n: u32, zero: u32) -> u32 {
        self.0.call(m, 0x9_A0A0, &[obj, n, zero])
    }
    fn clear_place_flag(&mut self, m: &mut Machine, obj: u32, n: u32) {
        self.0.call(m, 0x9_A6D0, &[obj, n]);
    }
    fn free_location(&mut self, m: &mut Machine) {
        self.0.call(m, 0x8_6397, &[]);
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

impl<H: ServiceHooks> TradeHooks for Via<'_, H> {
    fn message(&mut self, m: &mut Machine, n: u32, k: u32) {
        self.0.call(m, 0x3_F09F, &[n, k]);
    }
}

impl<H: ServiceHooks> ItemHooks for Via<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.call(m, 0x5_F75B, &[item, kind]);
    }
}

fn message(m: &mut Machine, h: &mut impl ServiceHooks, id: u32) {
    h.call(m, 0x3_F09F, &[id, 1]);
}

/// A message by a word of a table (sign-extended, as the original passes
/// it).
fn message_at(m: &mut Machine, h: &mut impl ServiceHooks, at: u32) {
    let id = m.r16(at) as i16 as i32 as u32;
    message(m, h, id);
}

/// 7DDC9 and its box: true unless the answer is no (2).
fn ask(m: &mut Machine, h: &mut impl ServiceHooks, id: u32) -> bool {
    let id = question(m, id);
    h.call(m, 0x3_F09F, &[id, 5]);
    m.r8(ANSWER) != 2
}

fn talk(m: &mut Machine, h: &mut impl ServiceHooks, npc: u32) {
    h.call(m, 0x7_56C6, &[npc]);
}

/// 3EC2A(text, 1): "My services are reserved for members" and the like.
fn notice(m: &mut Machine, h: &mut impl ServiceHooks, text: u32) {
    h.call(m, 0x3_EC2A, &[text, 1]);
}

fn rank(m: &Machine) -> u32 {
    m.r8(m.r32(MEMBERSHIP)) as u32
}

fn guild_byte(m: &Machine) -> u32 {
    m.r8(m.r32(MEMBERSHIP).wrapping_add(2)) as u32
}

/// ((10 - rank) * 256) / 10, the members' price factor (signed).
fn discount(rank: u32) -> u32 {
    ((10u32.wrapping_sub(rank).wrapping_mul(0x100)) as i32 / 10) as u32
}

/// 70EC0: the guild number of faction record `f` by its id (a scan of
/// 31 words and a jump table in the original); -1 for none.
pub fn guild_of(m: &Machine, f: u32) -> u32 {
    match m.r16(f.wrapping_add(0x21)) {
        0x6C => 0,
        0x28 => 1,
        0x29 => 2,
        0x2A => 3,
        0x15 | 0x52 => 0x8E,
        0x16 | 0x54 => 0x8F,
        0x18 | 0x1C => 0x90,
        0x1A | 0x5C => 0x91,
        0x1B | 0x5E => 0x92,
        0x1D | 0x62 => 0x93,
        0x21 | 0x6A => 0x94,
        0x23 | 0x24 => 0x95,
        0x170 => 0x44,
        0x198 => 0x45,
        0x199 => 0x46,
        0x19A => 0x47,
        0x19B => 0x48,
        0x19D => 0x49,
        0x19E => 0x4A,
        0x19F => 0x4B,
        0x1A0 => 0x4C,
        0x1A1 => 0x4D,
        _ => 0xFFFF_FFFF,
    }
}

/// 710AE: the picture of the service a person offers (by the table of
/// 5Ch service words at 1872B7, dwords at 187369); 0 for none.
pub fn service_picture(m: &Machine, service: u32) -> u32 {
    let want = service as u16;
    for k in 0..0x5C {
        if m.r16(0x18_72B7 + 2 * k) == want {
            return m.r32(0x18_7369 + 4 * k);
        }
    }
    0
}

/// 6D91A: the player's standing with the hall's guild. Not a member and
/// `join` set: on the first ask ([1A4A1D] counted) and without a bar from
/// the 40h/80h memberships the guild's flags name, the join check
/// (6FF7E) gives a refusal message or the offer; accepted, a membership
/// object is made (as 70624, with the hall's faction). A member whose
/// last change is more than 9D80h minutes (four weeks) old moves to the
/// rank the skills and reputation earn (7000C), or - with a reputation
/// below 0 - falls to rank -1: a rise gives the rank's message (and at
/// some ranks an item, 7141A), a fall message 29Bh, and a rank of 65h or
/// more (a fall wraps there) expels: the membership is deleted and the
/// invitation counter of guild 3 or 0 cleared. None where the skill
/// search finds nothing (the original reads a stale word) or a pool
/// operation fails.
pub fn standing(m: &mut Machine, h: &mut impl ServiceHooks, guild: u32, join: u32) -> Option<()> {
    let g = guild & 0x3F;
    let mb = m.r32(MEMBERSHIP);
    let texts = JOIN_TEXTS + g * 0x1A;
    if mb == 0 && join != 0 {
        let asked = m.r8(JOIN_ASKED).wrapping_add(1);
        m.w8(JOIN_ASKED, asked);
        if asked != 1
            || (guild & 0x40 != 0 && membership_bits(m, 0x40) != 0)
            || (guild & 0x80 != 0 && membership_bits(m, 0x80) != 0)
        {
            return Some(());
        }
        match m.guard(|m| join_check(m, g))? {
            2 => message_at(m, h, texts),
            1 => message_at(m, h, texts + 2),
            _ => {
                let id = m.r16(texts + 4) as i16 as i32 as u32;
                if !ask(m, h, id) {
                    return Some(());
                }
                let o = create_child(m, m.r32(PLAYER_OBJECT), 0, 0xD)?;
                m.w8(o, 0xA);
                m.w16(o + 0x15, 3);
                let b = o + 0x47;
                m.w32(MEMBERSHIP, b);
                m.w8(b, 0);
                m.w8(b + 2, guild as u8);
                let id = m.r16(m.r32(FACTION).wrapping_add(0x21));
                m.w16(b + 3, id);
                let t = m.r32(CLOCK);
                m.w32(b + 5, t);
                while m.r8(0x12_AC00) != 0 {
                    h.call(m, 0x12_B136, &[]);
                }
                message_at(m, h, texts + 6);
            }
        }
    } else if mb != 0 && m.r32(CLOCK).wrapping_sub(m.r32(mb + 5)) > 0x9D80 {
        let mut step = m.guard(|m| rank_for(m, g))? - m.r8(mb) as i32;
        let fallen = (m.r16(m.r32(FACTION).wrapping_add(0x1D)) as i16) < 0;
        if fallen {
            step = -(m.r8(mb) as i32 + 1);
        }
        if step > 0 || fallen {
            let r = m.r8(mb).wrapping_add(step as u8);
            m.w8(mb, r);
            let t = m.r32(CLOCK);
            m.w32(mb + 5, t);
            if g == 3 && (r == 6 || r == 8) {
                give_item(m, h)?;
            }
            if g == 0 && m.r8(mb) < 100 {
                give_item(m, h)?;
            }
            let r = m.r8(mb) as u32;
            if r < 0x65 {
                if step < 0 {
                    message(m, h, 0x29B);
                } else {
                    message_at(m, h, 0x18_7081 + r * 2 + g * 0x1A);
                }
            } else {
                message(m, h, 0x29C);
                let fid = m.r16(m.r32(SHOP) + 0x12) as i16 as i32 as u32;
                membership_of_faction(m, fid);
                let o = m.r32(FOUND);
                if o != 0 {
                    delete_tree(m, o)?;
                }
                let p = m.r32(PLAYER);
                if g == 3 {
                    m.w8(p + 0x222, 0);
                }
                if g == 0 {
                    m.w8(p + 0x21F, 0);
                }
                m.w32(MEMBERSHIP, 0);
            }
        }
    }
    Some(())
}

/// 7141A: a guild item (group Bh, kind 0) made under the world and put
/// in the basket for the player; the hall offers the basket on leaving.
pub fn give_item(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    m.w8(GIVEN, 1);
    let o = create_child(m, m.r32(WORLD), 0, 0x6B)?;
    m.w8(o, 2);
    item_of_kind(m, &mut Via(h), 0xB, 0, o + 0x47)?;
    move_to(m, BASKET, o);
    Some(())
}

/// 6F55F: the identify window (61398) over the emptied basket.
pub fn identify(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    delete_children(m, BASKET)?;
    h.call(m, 0x6_1398, &[BASKET]);
    open_window(m, h, BASKET, 1, 4)?;
    Some(())
}

/// 70715: the recharge window (5F401) over the emptied basket.
pub fn recharge(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    delete_children(m, BASKET)?;
    h.call(m, 0x5_F401, &[BASKET]);
    open_window(m, h, BASKET, 1, 4)?;
    Some(())
}

/// 6F673: the guild's shop: its stock (5F1BD; the better goods from rank
/// 4) drawn with the building's seed, the random sequence then put back;
/// on holiday 26h the half-price factor.
pub fn shop(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    let saved = rand(m);
    delete_children(m, BASKET)?;
    let seed = m.r32(m.r32(SHOP) + 0x14);
    srand(m, seed);
    let better = (m.r32(MEMBERSHIP) != 0 && rank(m) >= 4) as u32;
    h.call(m, 0x5_F1BD, &[BASKET, 0, 1, better]);
    srand(m, saved);
    m.w8(0x19_40D9, m.r8(0x19_40D9) | 2);
    if holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32) == 0x26 {
        m.w32(SPELL_FACTOR, 0x80);
    }
    open_window(m, h, BASKET, 1, 4)?;
    m.w8(0x19_62AF, 1);
    Some(())
}

/// 705B0: out under the sky, and 9A993(100).
pub fn teleport(m: &mut Machine, h: &mut impl ServiceHooks) {
    m.w8(OUTDOORS, 1);
    h.call(m, 0x9_A993, &[100]);
}

/// 70DFD: a guild quest: a quest giver talks instead; otherwise a quest
/// file rolled (4C274) by the guild's letter (the byte at [187545] +
/// guild - 8Eh) for the rank, or for a non-member the player's level.
pub fn guild_quest(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    let npc = m.r32(NPC);
    if m.r8(npc + 0x26) != 0 {
        talk(m, h, npc);
        return Some(());
    }
    let mb = m.r32(MEMBERSHIP);
    let letter = m.r8(m.r32(0x18_7545).wrapping_add(guild_byte(m)).wrapping_sub(0x8E));
    if mb != 0 {
        let r = rank(m) as u8;
        crate::quests::pick(m, [letter, 0x43, 0x30, 0x42], r)?;
    } else {
        let level = m.r8(m.r32(PLAYER) + 0x81);
        crate::quests::pick(m, [letter, 0x43, 0x30, 0x43], level)?;
    }
    Some(())
}

/// The dispatcher's quest rolls: a quest giver talks, otherwise 4C274.
fn quest(m: &mut Machine, h: &mut impl ServiceHooks, npc: u32, letters: [u8; 4], level: u32) -> Option<()> {
    if m.r8(npc + 0x26) != 0 {
        talk(m, h, npc);
    } else {
        crate::quests::pick(m, letters, level as u8)?;
    }
    Some(())
}

/// 70D48: a donation: the amount asked (7DE82, into [195B8C]); paid, the
/// reputation rises by one when 1..100 comes within twice the amount over
/// |reputation| + 1. None where the original spins on [142324].
pub fn donate(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    let prompt = m.r32(0x18_5077);
    h.call(m, 0x7_DE82, &[1000, prompt]);
    if m.r8(0x14_2324) != 0 {
        return None;
    }
    let gold = m.r32(0x19_5B8C);
    if gold as i32 > 0 {
        if can_afford(m, gold) == 0 {
            message(m, h, 0x2BE);
        } else {
            take_gold(m, gold)?;
            let f = m.r32(FACTION);
            let rep = (m.r16(f + 0x1D) as i16 as i32).wrapping_abs();
            let odds = (gold.wrapping_mul(2) as i32).wrapping_div(rep + 1);
            if range(m, 1, 100)? <= odds {
                m.w16(f + 0x1D, m.r16(f + 0x1D).wrapping_add(1));
            }
            message(m, h, 0x2BF);
        }
    }
    Some(())
}

/// 70755: curing: 250 gold per disease (the player's kind-0Bh children
/// below 64h) and for the pending curse (+1F3h), a temple's own members
/// (8Eh) paying the rank's share; haggled (7069D), paid, then 8AF3E.
pub fn cure(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    let mut n = 0u32;
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xB && m.r8(o + 0x47) < 100 {
            n += 1;
        }
        o = m.r32(o + 0x37);
    }
    if m.r32(m.r32(PLAYER) + 0x1F3) != 0 {
        n += 1;
    }
    if n == 0 {
        message(m, h, 0x1E);
        return Some(());
    }
    let mut cost = n.wrapping_mul(0xFA);
    if guild_byte(m) == 0x8E {
        cost = cost.wrapping_mul(discount(rank(m)));
        cost = ((cost as i32) / 256) as u32;
    }
    let price = spell_price(m, &mut Via(h), cost as i32);
    if price > 0 {
        if can_afford(m, price as u32) == 0 {
            message(m, h, 0x1C6);
        } else {
            take_gold(m, price as u32)?;
            let (po, p) = (m.r32(PLAYER_OBJECT), m.r32(PLAYER));
            cure_diseases(m, &mut Via(h), po, p)?;
        }
    }
    Some(())
}

/// 70887: a temple's blessing (not for 8Eh's members): refused while one
/// is under way (a kind-1Eh child); otherwise 100 gold haggled and paid,
/// a 7-byte record made under the player (its kind is never set) for
/// the temple's skill or attribute (FFh: the region's luck word), for
/// rank + 4 days, raising it by rank + 10 (70B9C).
pub fn bless(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    if guild_byte(m) == 0x8E {
        return Some(());
    }
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x1E {
            message(m, h, 0x1C6);
            return Some(());
        }
        o = m.r32(o + 0x37);
    }
    let price = spell_price(m, &mut Via(h), 100);
    if price <= 0 {
        return Some(());
    }
    if can_afford(m, price as u32) == 0 {
        message(m, h, 0x1C6);
        return Some(());
    }
    take_gold(m, price as u32)?;
    let o = create_child(m, m.r32(PLAYER_OBJECT), 0, 7)?;
    let b = o + 0x47;
    let text = match guild_byte(m) {
        0x8F => Some((0x0E, 0x2C1)),
        0x90 => Some((0x85, 0x2C3)),
        0x91 => Some((0x86, 0x2C5)),
        0x92 => Some((0x81, 0x2C6)),
        0x93 => Some((0x87, 0x2C8)),
        0x94 => Some((0xFF, 0x2CC)),
        0x95 => Some((0x84, 0x2CD)),
        _ => None,
    };
    if let Some((what, _)) = text {
        m.w8(b, what);
    }
    let mb = m.r32(MEMBERSHIP);
    let days = if mb == 0 { 4 } else { m.r8(mb) as u32 + 4 };
    m.w32(o + 0x49, days.wrapping_mul(0x5A0).wrapping_add(m.r32(CLOCK)));
    let amount = if mb == 0 { 8 } else { m.r8(mb) as u32 + 10 };
    let r = raise(m, b, amount);
    m.w8(o + 0x48, r as u8);
    if let Some((_, id)) = text {
        message(m, h, id);
    }
    Some(())
}

/// The word a blessing record names: FFh the region's (at 18F08Eh, 50h a
/// region; `region` which), bit 7 an attribute, else a skill.
fn blessed(m: &Machine, b: u32, region: u32) -> u32 {
    let what = m.r8(b) as u32;
    if what == 0xFF {
        0x18_F08E + region * 0x50
    } else if what & 0x80 == 0 {
        m.r32(PLAYER).wrapping_add(what * 6 + 0x9D)
    } else {
        m.r32(PLAYER).wrapping_add((what & 0x7F) * 2 + 0x20)
    }
}

/// 70B9C: raise the word the blessing names by `amount`, at most 100
/// (signed); the region is the current one. Returns `amount`.
pub fn raise(m: &mut Machine, b: u32, amount: u32) -> u32 {
    let at = blessed(m, b, m.r8(REGION) as u32);
    let v = m.r16(at).wrapping_add(amount as u16);
    m.w16(at, v);
    if m.r16(at) as i16 > 100 {
        m.w16(at, 100);
    }
    amount
}

/// 70AFA: take a blessing back (+1 its amount); the region is the
/// record's byte +6, which nothing sets.
pub fn unbless(m: &mut Machine, b: u32) {
    let at = blessed(m, b, m.r8(b + 6) as u32);
    let v = m.r16(at).wrapping_sub(m.r8(b + 1) as u16);
    m.w16(at, v);
}

/// 70A8E: the first of the player's kind-1Eh children whose time (+49h)
/// is past ends: taken back and deleted.
pub fn blessing_ends(m: &mut Machine) -> Option<()> {
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x1E && m.r32(o + 0x49) < m.r32(CLOCK) {
            unbless(m, o + 0x47);
            delete_one(m, o)?;
            return Some(());
        }
        o = m.r32(o + 0x37);
    }
    Some(())
}

/// 71475: the healing's sweep: effects (kind 9) on an object of kind 1,
/// 3 or 26h and diseases (kind 0Bh) not flagged 8000h at +15h or below
/// 64h are deleted.
fn healed(m: &mut Machine, o: u32) -> Option<()> {
    let kind = m.r8(o);
    if kind == 9 {
        let on = m.r8(m.r32(o + 0x43));
        if matches!(on, 1 | 3 | 0x26) {
            delete_tree(m, o)?;
        }
    } else if kind == 0xB && (m.r16(o + 0x15) & 0x8000 == 0 || m.r8(o + 0x47) < 100) {
        delete_tree(m, o)?;
    }
    Some(())
}

/// 71518: a temple's healing: fatigue (+7Ch) back to full (+7Eh); with
/// any attribute below its maximum the offer (193h) and, taken, every
/// effect and disease in the world swept (71475), +89h cleared and the
/// attributes set back to their maxima, between taking the equipment's
/// bonuses off and putting them back on (66B7A/66C5B).
pub fn heal(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    m.w16(p + 0x7C, m.r16(p + 0x7E));
    message(m, h, 0x15E);
    let p = m.r32(PLAYER);
    let low = (0..8).filter(|k| (m.r16(p + 0x20 + 2 * k) as i16) < m.r16(p + 0x30 + 2 * k) as i16).count();
    if low == 0 || !ask(m, h, 0x193) {
        return Some(());
    }
    skill_bonuses_off(m, &mut Via(h))?;
    let mut failed = false;
    post_order(m, m.r32(WORLD), &mut |m, o| {
        if healed(m, o).is_none() {
            failed = true;
        }
        0
    });
    if failed {
        return None;
    }
    let p = m.r32(PLAYER);
    m.w32(p + 0x89, 0);
    memcpy_at(m, p + 0x20, p + 0x30, 0x10, GUILDS_C, 0x6AC, 0x10);
    skill_bonuses_on(m, &mut Via(h))
}

/// 71331: whether a knightly order (a 40h membership) counts here:
/// its faction's region is the current one, or the rank is above 3.
pub fn brotherhood_here(m: &mut Machine) -> u32 {
    let b = membership_bits(m, 0x40);
    if b == 0 {
        return 0;
    }
    let f = faction::find(m, m.r16(b + 3) as i16 as i32 as u32);
    if m.r8(f + 1) == m.r8(REGION) {
        1
    } else {
        (m.r8(b) > 3) as u32
    }
}

/// 6FDBE: the Mages Guild's spells for sale: none without a spellbook
/// (0); otherwise the list window set up (8CA9A) and, pass after pass
/// until one is in, each named spell (not "!") listed (8CCC8, its index
/// noted at [195C44] + 20000) when 1..50 comes under five times the
/// shop's quality plus 30 less its cost (halved until below 60h), at
/// least 5. None after 100000 empty passes, where the original spins on.
pub fn spells_offered(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<u32> {
    if find_item(m, m.r32(PLAYER_OBJECT), 0x1B, 0) == 0 {
        return Some(0);
    }
    h.call(m, 0x8_CA9A, &[0x1A_9AB8]);
    let quality = m.r8(m.r32(SHOP) + 0x19) as i32;
    let mut n = 0u32;
    let mut passes = 0;
    while n == 0 {
        passes += 1;
        if passes > 100_000 {
            return None;
        }
        let count = m.r32(0x19_5D98) as i32;
        let mut k = 0i32;
        while k < count {
            let rec = m.r32(0x19_5B04).wrapping_add((k as u32).wrapping_mul(0x59));
            let c = m.r8(rec + 0x2F);
            if c != 0 && c != b'!' {
                let mut cost = spell_cost(m, rec, m.r32(PLAYER))?;
                while cost > 0x5F {
                    cost >>= 1;
                }
                let odds = (quality * 5 + 0x1E - cost).max(5);
                if range(m, 1, 0x32)? < odds {
                    h.call(m, 0x8_CCC8, &[0x1A_9AB8, rec + 0x2F, 0]);
                    m.w8(m.r32(0x19_5C44).wrapping_add(n + 20000), k as u8);
                    n += 1;
                }
            }
            k += 1;
        }
    }
    Some(1)
}

/// The day's daedra (1..16) by the 16 words of days at 179E60 (CE45E, a
/// word search); None when there is none today or it is the third.
fn daedra_today(m: &Machine) -> Option<u32> {
    let day = ((m.r32(CLOCK) % 0x7_E900) / 0x5A0) as u16;
    let at = (0..16).map(|k| 0x17_9E60 + 2 * k).find(|&a| m.r16(a) == day)?;
    if at == 0x17_9E66 {
        return None;
    }
    Some((at - 0x17_9E60) / 2 + 1)
}

/// The letter of a faction's quest files (by 179E94 and the letters at
/// 1850D4).
fn letter_index(m: &Machine, f: u32) -> u32 {
    m.r8(0x17_9E94 + m.r16(f.wrapping_add(0x21)) as u32) as u32
}

/// 202C5: summoning a daedra for the person's faction (its top faction,
/// or that one's first child unless the top is the Mages Guild (28h) or
/// of type 8). The Mages Guild and the temples summon the day's daedra
/// (none today: 1E0h), the temples refusing one of their enemies;
/// others (the covens) a random one with the day as the seed. A daedra
/// whose letter is '8' is refused (400) to a player flagged 4 at
/// [195BF8] and asks the 'x' quests. The price, (100 - reputation) *
/// 1000 + 100000 at most 200000, is offered (1E1h). Paid, the daedra
/// comes 30 + its reputation in 100 (+30 on its own climate or one of
/// its 'd' days); now and then (5 in 101, 15 under climate 6) Hircine
/// (9) answers instead. A first answer names its quest file (by the
/// daedra's letter) in [1961F5]; later ones are summoned hostile (51DCF,
/// 63495). Refused: 1E4h.
pub fn summon(m: &mut Machine, h: &mut impl ServiceHooks, npc: u32) -> Option<()> {
    let mut quests = b'0' as u32;
    let mut top = faction::find(m, m.r16(npc + 0x47) as i16 as i32 as u32);
    while m.r32(top.wrapping_add(0x58)) != 0 {
        top = m.r32(top.wrapping_add(0x58));
    }
    if m.r16(top.wrapping_add(0x21)) != 0x28 && m.r8(top) != 8 {
        top = m.r32(top.wrapping_add(0x54));
    }
    let kind = m.r16(top.wrapping_add(0x21));
    let temple = matches!(
        kind,
        0x15 | 0x16 | 0x18 | 0x1A | 0x1B | 0x1D | 0x21 | 0x23 | 0x24 | 0x52 | 0x54 | 0x58 | 0x5C | 0x5E | 0x62 | 0x6A
    );
    let mut restore = None;
    let daedra;
    if kind == 0x28 || temple {
        let Some(d) = daedra_today(m) else {
            message(m, h, 0x1E0);
            return Some(());
        };
        if temple {
            for k in 0..3 {
                let e = m.r32(top + 0x44 + 4 * k);
                if e != 0 && m.r16(e + 0x21) as u32 == d {
                    notice(m, h, 0x17_0604);
                    return Some(());
                }
            }
        }
        daedra = d;
    } else {
        restore = Some(rand(m));
        srand(m, m.r32(CLOCK) / 0x5A0);
        let mut d = 4;
        if kind != 0x1A3 {
            while d == 4 {
                d = range(m, 1, 0x10)? as u32;
            }
        }
        daedra = d;
    }
    let mut f = faction::find(m, daedra);
    m.w32(FACTION, f);
    if m.r8(0x18_50D4 + letter_index(m, f)) == b'8' {
        if m.r8(m.r32(0x19_5BF8)) & 4 != 0 {
            message(m, h, 400);
            return Some(());
        }
        quests = b'x' as u32;
    }
    let rep = m.r16(top.wrapping_add(0x1D)) as i16 as i32;
    m.w32(PRICE, (100 - rep).wrapping_mul(1000).wrapping_add(100_000) as u32);
    if !ask(m, h, 0x1E1) {
        return Some(());
    }
    if let Some(r) = restore {
        srand(m, r);
    }
    let mut price = m.r32(PRICE) as i32;
    if price < 0 {
        price = price.wrapping_neg();
        m.w32(PRICE, price as u32);
    }
    if price > 200_000 {
        m.w32(PRICE, 200_000);
    }
    let price = m.r32(PRICE);
    if can_afford(m, price) == 0 {
        message(m, h, 0x1C6);
        return Some(());
    }
    let climate = m.r8(0x19_5E2A + crate::map::climate_kind(m)) as u32;
    let mut d = daedra;
    let odds = if climate == 6 { 0xF } else { 5 };
    if (rand(m) as i32 % 0x65) <= odds {
        d = 9;
        f = faction::find(m, 9);
    }
    let mut chance = 0x1E + m.r16(f.wrapping_add(0x1D)) as i16 as i32;
    let day = m.r8(0x17_9E7F + d) as u32;
    if day == b'd' as u32 || climate == day {
        chance += 0x1E;
    }
    take_gold(m, m.r32(PRICE))?;
    if range(m, 1, 100)? > chance {
        message(m, h, 0x1E4);
    } else if m.r16(f + 0x25) & 0x40 == 0 {
        m.w8(f + 0x25, m.r8(f + 0x25) | 0x40);
        let letter = m.r8(0x18_50D4 + letter_index(m, f)) as u32;
        sprintf_at(m, DAEDRA_C, 0xC8, 0x19_03A4, 0x17_063D, &[letter, quests])?;
        strcpy_at(m, 0x19_61F5, 0x19_03A4, 0xD, DAEDRA_C, 0xC9);
    } else {
        let idx = letter_index(m, f);
        // the original clears a 2Ch record on its stack
        memset_at(m, LOCAL, 0, 0x2C, DAEDRA_C, 0xBD, 4);
        m.w32(0x19_9764, 0);
        let text = m.r32(0x18_50E5 + idx * 4);
        h.call(m, 0x5_1DCF, &[text, 0x1E2, 0]);
        let k = range(m, 0, 4)? as u32;
        let c = h.call(m, 0x6_3495, &[m.r8(0x17_9E90 + k) as u32]);
        if c != 0 {
            m.w8(c + 0x270, 1);
        }
    }
    Some(())
}

/// Where the port keeps 202C5's stack record.
const LOCAL: u32 = 0x3F_FD00;

/// 6DC35: a person in a guild hall clicked. The hall's faction, the
/// membership and the guild number are set up and the standing checked
/// (6D91A without joining); a person with no service picture (710AE)
/// just talks. The hall's menu (7110F, picture GILD0<member>I0.IMG) then
/// gives: 0 the standing with joining, 1 talk, 3 leave, anything else
/// the person's service by guild and rank (see the body; members only
/// for most, a too-low rank C1Ch). A guild item given (7141A) is offered
/// on leaving (922F6) while the basket still holds something ([196118]
/// is its first child). Picture frees skip 0 and the freed mark
/// 97979797h.
pub fn services(m: &mut Machine, h: &mut impl ServiceHooks, npc: u32) -> Option<()> {
    m.w8(GIVEN, 0);
    delete_children(m, BASKET)?;
    let fid = m.r16(m.r32(SHOP) + 0x12) as i16 as i32 as u32;
    let f = faction::find(m, fid);
    m.w32(FACTION, f);
    let mb = membership_of_faction(m, fid);
    m.w32(MEMBERSHIP, mb);
    let guild = guild_of(m, m.r32(FACTION));
    m.w32(NPC, npc);
    standing(m, h, guild, 0)?;
    m.w16(NPC_ID_HIGH, (m.r32(npc + 0x1F) >> 16) as u16);
    let picture = service_picture(m, m.r16(npc + 0x47) as i16 as i32 as u32);
    if picture == 0 {
        talk(m, h, npc);
        return Some(());
    }
    let member = (m.r32(MEMBERSHIP) != 0) as u32;
    sprintf_at(m, GUILDS_C, 0xA3, 0x19_03A4, 0x17_5EB3, &[member + 0x30])?;
    let image = h.call(m, 0x6_CB53, &[0x19_03A4, 0]);
    let choice = h.call(m, 0x7_110F, &[image, member, picture]);
    let line = match choice {
        0 => {
            standing(m, h, guild, 1)?;
            0xAA
        }
        1 => {
            talk(m, h, npc);
            0xAE
        }
        2 => 0xB1,
        3 => 0xB4,
        _ => 0xB7,
    };
    if image != 0 && image != SENTINEL {
        h.call(m, 0xA_0024, &[image, GUILDS_C, line]);
    }
    if choice <= 1 || choice == 3 {
        return Some(());
    }
    let need = serve(m, h, guild, npc)?;
    if need != 0 {
        message(m, h, need);
    }
    if m.r8(GIVEN) != 0 && m.r32(0x19_6118) != 0 {
        m.w8(GIVEN, 0);
        open_window(m, h, BASKET, 0, 6)?;
    }
    Some(())
}

/// A rank-gated service: below `min` the rank message, else `f`.
fn gated(m: &mut Machine, min: u32, need: &mut u32, f: impl FnOnce(&mut Machine) -> Option<()>) -> Option<()> {
    if rank(m) < min {
        *need = NEED_RANK;
        Some(())
    } else {
        f(m)
    }
}

/// The temples' and others' service for everyone: guild quests (F0h),
/// the temple's text (`text_id`, its table at `table`), the blessing
/// (`bless_id`), donating (32Ah) and curing (32Dh); anything else the
/// members-only notice `members`.
fn common(
    m: &mut Machine, h: &mut impl ServiceHooks, id: u32, text_id: u32, table: u32, bless_id: u32, members: u32,
) -> Option<()> {
    match id {
        0xF0 => guild_quest(m, h)?,
        x if x == text_id => {
            h.call(m, 0x3_C9C1, &[table]);
        }
        x if x == bless_id => bless(m, h)?,
        0x32A => donate(m, h)?,
        0x32D => cure(m, h)?,
        _ => notice(m, h, members),
    }
    Some(())
}

/// The services proper (6DC35 from 6DE67); returns the message for a
/// too-low rank (C1Ch) or 0.
fn serve(m: &mut Machine, h: &mut impl ServiceHooks, guild: u32, npc: u32) -> Option<u32> {
    let mut need = 0;
    let member = m.r32(MEMBERSHIP) != 0;
    let world = m.r32(WORLD);
    let id = |m: &Machine| m.r16(npc + 0x47) as u32;
    match guild {
        0 => {
            if member {
                match id(m) {
                    0x327 => quest(m, h, npc, [0x4C, 0, 0x30, 0x42], rank(m))?,
                    0x347 => {
                        h.call(m, 0x3_C9C1, &[0x18_6F37]);
                    }
                    0x348 => gated(m, 3, &mut need, |m| {
                        h.call(m, 0x8_F246, &[1]);
                        Some(())
                    })?,
                    0x349 => {
                        if rank(m) == 0 {
                            need = NEED_RANK;
                        } else {
                            identify(m, h)?;
                        }
                    }
                    0x34A => gated(m, 7, &mut need, |m| {
                        message(m, h, 0x192);
                        talk(m, h, npc);
                        Some(())
                    })?,
                    0x34B => gated(m, 5, &mut need, |m| recharge(m, h))?,
                    _ => talk(m, h, npc),
                }
            }
        }
        1 => {
            let mut other = !member;
            if member {
                let p = m.r32(PLAYER);
                if m.r16(m.r32(0x19_5BEC) + 4) & 8 != 0 && m.r16(p + 0x8D) != m.r16(p + 0x8F) {
                    m.w16(p + 0x8D, m.r16(p + 0x8F));
                    message(m, h, 0x1D1);
                }
                match id(m) {
                    0x3D => {
                        h.call(m, 0x3_C9C1, &[0x18_6F5F]);
                    }
                    0x3E => gated(m, 8, &mut need, |m| {
                        teleport(m, h);
                        Some(())
                    })?,
                    0x40 => {
                        h.call(m, 0x3_6F69, &[1]);
                    }
                    0x41 => gated(m, 3, &mut need, |m| shop(m, h))?,
                    0x42 => gated(m, 6, &mut need, |m| summon(m, h, npc))?,
                    0x322 => gated(m, 5, &mut need, |m| {
                        h.call(m, 0x5_5E35, &[1]);
                        Some(())
                    })?,
                    _ => other = true,
                }
            }
            if other {
                match id(m) {
                    0x3C => {
                        h.call(m, 0x6_F59F, &[]);
                    }
                    0x3F => {
                        let level = m.r8(m.r32(PLAYER) + 0x81) as u32;
                        let d = if m.r32(MEMBERSHIP) == 0 { 0x43 } else { 0x42 };
                        quest(m, h, npc, [0x4E, 0, 0x30, d], level)?;
                    }
                    0x321 => {
                        let text = m.r32(0x18_32B0);
                        h.call(m, 0x7_CBA1, &[text]);
                        delete_children(m, BASKET)?;
                        m.w32(SPELL_FACTOR, discount(rank(m)));
                        open_window(m, h, BASKET, 4, 8)?;
                    }
                    _ => notice(m, h, 0x17_5EC1),
                }
            }
        }
        2 => {
            let mut other = !member;
            if member {
                match id(m) {
                    0x351 => {
                        h.call(m, 0x3_C9C1, &[0x18_6F74]);
                    }
                    0x352 => {
                        m.w32(SPELL_FACTOR, discount(rank(m)));
                        h.call(m, 0x7_567B, &[0xFF, npc]);
                    }
                    0x353 => quest(m, h, npc, [0x4D, 0, 0x30, 0x42], rank(m))?,
                    _ => other = true,
                }
            }
            if other {
                if id(m) == 0x353 {
                    quest(m, h, npc, [0x4D, 0, 0x30, 0x43], rank(m))?;
                } else {
                    talk(m, h, npc);
                }
            }
        }
        3 => {
            if member {
                match id(m).wrapping_sub(0x323) & 0xFFFF {
                    0 => {
                        h.call(m, 0x3_C9C1, &[0x18_6F4C]);
                    }
                    1 => quest(m, h, npc, [0x4F, 0, 0x30, 0x42], rank(m))?,
                    2 => gated(m, 2, &mut need, |m| {
                        m.w32(SPELL_FACTOR, 0x80);
                        delete_children(m, BASKET)?;
                        open_window(m, h, BASKET, 2, 6)?;
                        Some(())
                    })?,
                    3 => gated(m, 4, &mut need, |m| {
                        message(m, h, 0x192);
                        talk(m, h, npc);
                        Some(())
                    })?,
                    _ => talk(m, h, npc),
                }
            }
        }
        0x44..=0x4D => {
            let mut other = !member;
            if member {
                match id(m) {
                    0x34D => armour(m, h, npc)?,
                    0x350 => contract(m, h, world)?,
                    _ => other = true,
                }
            }
            if other {
                if id(m) == 0x34E {
                    if m.r8(npc + 0x26) != 0 {
                        talk(m, h, npc);
                    } else {
                        let level = m.r8(m.r32(PLAYER) + 0x81);
                        let d = if m.r32(MEMBERSHIP) == 0 { 0x43 } else { 0x42 };
                        crate::quests::pick(m, [0x42, 0, 0x30, d], level)?;
                    }
                } else {
                    notice(m, h, 0x17_5EEC);
                }
            }
        }
        0x8E..=0x95 => {
            // per temple: the rank from which members are healed, the
            // members' services (id, least rank, which), its text (id,
            // table) and blessing ids (8Eh has none), the notice
            let (heals, ids, text_id, table, bless_id, members): Temple =
                match guild {
                    0x8E => (0, &[(0x1C5, 1, 0), (0x1C6, 4, 1), (0x1C7, 4, 3), (0x1C8, 7, 2)], 0xF1, 0x18_6F88, 0x1_0000, 0x17_5F17),
                    0x8F => (2, &[(0x1CE, 1, 0), (0x1CF, 6, 1), (0x1D0, 8, 2)], 0xF3, 0x18_6F9E, 0x1CC, 0x17_5F42),
                    0x90 => (1, &[(0x1D4, 2, 0), (0x1D5, 5, 1), (0x1D6, 7, 2)], 0xF5, 0x18_6FB6, 0x1D2, 0x17_5F6D),
                    0x91 => (1, &[(0x1D9, 4, 0), (0x1DA, 5, 1), (0x1DB, 7, 2)], 0xF7, 0x18_6FC9, 0x1D7, 0x17_5F98),
                    0x92 => (2, &[(0x1E0, 3, 4), (0x1E1, 5, 5), (0x1E2, 6, 2)], 0xF9, 0x18_6FDB, 0x1DD, 0x17_5FC3),
                    0x93 => (2, &[(0x1E5, 1, 0), (0x1E7, 5, 1), (0x1E8, 7, 2)], 0xFA, 0x18_6FEE, 0x1E4, 0x17_5FEE),
                    0x94 => (0, &[(0x1EA, 2, 0), (0x1EB, 5, 1), (0x1EC, 7, 2)], 0xFC, 0x18_7001, 0x1ED, 0x17_6019),
                    _ => (1, &[(0x1F0, 3, 6), (0x1F1, 6, 7), (0x1F2, 7, 2)], 0xFE, 0x18_7017, 0x1EE, 0x17_6044),
                };
            let mut other = !member;
            if member {
                if rank(m) >= heals {
                    heal(m, h)?;
                }
                let service = id(m);
                match ids.iter().find(|s| s.0 == service) {
                    Some(&(_, min, what)) => {
                        gated(m, min, &mut need, |m| match what {
                            0 => identify(m, h),
                            1 => {
                                h.call(m, 0x8_F246, &[1]);
                                Some(())
                            }
                            2 => summon(m, h, npc),
                            3 => recharge(m, h),
                            4 => shop(m, h),
                            5 => {
                                h.call(m, 0x5_5E35, &[1]);
                                Some(())
                            }
                            6 => {
                                h.call(m, 0x6_F59F, &[]);
                                Some(())
                            }
                            _ => {
                                h.call(m, 0x3_6F69, &[1]);
                                Some(())
                            }
                        })?
                    }
                    None => other = true,
                }
            }
            if other {
                common(m, h, id(m), text_id, table, bless_id, members)?;
            }
        }
        _ => {}
    }
    Some(need)
}

/// 6DC35's knightly order armour (34Dh): once per rank (bit `rank` of
/// the membership's +9 mask) a piece of armour (group 2, 0..6) at the
/// rank's level ([1962AB] = rank - 1, at most 10, 2 when it wraps) made
/// under the person, placed at the player and given (97101).
fn armour(m: &mut Machine, h: &mut impl ServiceHooks, npc: u32) -> Option<()> {
    let mb = m.r32(MEMBERSHIP);
    let bit = 1u32 << (m.r8(mb) & 0x1F);
    if m.r32(mb + 9) & bit != 0 {
        message(m, h, 0x1CD);
        return Some(());
    }
    m.w32(mb + 9, m.r32(mb + 9) | bit);
    let o = create_child(m, npc, 0, 0x6B)?;
    m.w8(o, 2);
    let mut level = m.r8(mb).wrapping_sub(1);
    if level < 0x65 {
        level = level.min(10);
    } else {
        level = 2;
    }
    m.w8(0x19_62AB, level);
    item_in_range(m, &mut Via(h), 2, 0, 6, o + 0x47)?;
    m.w8(o + 0x7E, 2);
    let at = m.r32(0x19_5AA4);
    for k in [7, 0xB, 0xF] {
        m.w32(o + k, m.r32(at + k));
    }
    crate::inventory::give_item(m, o);
    message(m, h, 0x1CF);
    Some(())
}

/// 6DC35's knightly order assignment (350h): with none under way (+74h)
/// a rank-9 member gets one of the targets the world walk (8E3F7 with
/// 6B7EE) lists at 1A3FAC (14h each, [1A41F3] of them), its region and
/// the player's name noted for the text; lower ranks 1CCh.
fn contract(m: &mut Machine, h: &mut impl ServiceHooks, world: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r32(p + 0x74) != 0 {
        return Some(());
    }
    if rank(m) != 9 {
        message(m, h, 0x1CC);
        return Some(());
    }
    h.call(m, 0x8_E3F7, &[world, 0x6_B7EE]);
    let n = m.r8(0x1A_41F3) as i32;
    if n == 0 {
        return Some(());
    }
    let k = range(m, 0, n - 1)? as u32;
    let e = k.wrapping_mul(0x14);
    m.w32(m.r32(PLAYER) + 0x74, m.r32(0x1A_3FB8u32.wrapping_add(e)));
    m.w32(0x1A_41E4, m.r32(0x1A_3FACu32.wrapping_add(e)).wrapping_sub(0x47));
    m.w32(0x1A_41DC, m.r32(0x1A_3FB0u32.wrapping_add(e)));
    message(m, h, 0x1CE);
    let name = m.r32(0x18_37E8 + 4 * m.r8(REGION) as u32);
    strcpy_at(m, 0x18_DDB4, name, 0x20, GUILDS_C, 0x19D);
    let player_name = m.r32(0x19_5BDC);
    strcpy_at(m, 0x18_DD94, player_name, 0x20, GUILDS_C, 0x19E);
    Some(())
}
