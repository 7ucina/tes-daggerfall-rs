//! talk.c's conversation proper: opening the conversation window (14AE8):
//! its state, the topic list of places (17E5B, 174C3), the person's
//! greeting from how the player's factions stand with theirs (18ACE,
//! 18BDC), the reaction roll of the chosen tone (19067); the conversation
//! log's line layout (16B91..17021) and closing it (15F4E). Pictures,
//! windows, the face and drawing a list line are hooks.
//!
//! Globals (besides talk.rs's):
//!   196274  byte   the game's mode (0Ch: talking); 19626F the previous
//!   1966B2  byte   tone (0 polite, 1 normal, 2 blunt); 1966AE, 1966B1
//!                  the topic page and category; 1965CC.. dword per tone:
//!                  its reaction, once rolled
//!   1966AC  word   the greeting's standing; 1966BA byte: refuses to talk
//!   196598  dword  the topic list: 13h-byte entries (+0 category, +1
//!                  kind, +2 quest, +3 building record, +B distance, +F
//!                  and +11 the quest symbol's place words); 196574 count
//!   1965A0/1965C4  the log's line pool and line table (5000h each),
//!                  196584 the pool's last line, 196588 the table, 1965A8
//!                  lines; 1965AC/196570/1965D8 the same for the heading
//!                  (190D0F set)
//!   190DE4..190DFC the factions 18BDC compared last
//!   1965C8  dword  a rand() drawn on opening (the windows' redraw seeds
//!                  srand with it)

use crate::character::{add_skill_uses, memchr};
use crate::cstring::{memset_at, strcat_at, strcpy_at, strlen};
use crate::faction;
use crate::heap::{alloc, mc_call, mc_enter, mc_leave, release};
use crate::machine::Machine;
use crate::qinit::building_record;
use crate::quest::section;
use crate::random::{rand, range};
use crate::talk::{distance_to, TalkHooks, DISPOSITION, FACE, FACE_LOADED, FACTION, FEE_ACTIVE, OWN_FACTION, TALKED_TO};
use crate::text::{char_width, text_record, WORK};

const TALK_C: u32 = 0x17_03F0;
const FREED: u32 = 0x9797_9797;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const WORLD_BLOCK: u32 = 0x19_5BDC;
const QUESTS: u32 = 0x19_5A00;
const MODE: u32 = 0x19_6274;
const PREV_MODE: u32 = 0x19_626F;
const TONE: u32 = 0x19_66B2;
const PAGE: u32 = 0x19_66AE;
const CATEGORY: u32 = 0x19_66B1;
const ROLLED: u32 = 0x19_65CC;
const STANDING: u32 = 0x19_66AC;
pub const REFUSES: u32 = 0x19_66BA;
pub const TOPICS: u32 = 0x19_6598;
pub const TOPIC_COUNT: u32 = 0x19_6574;
const KINDS: u32 = 0x17_9D0C;
const GREETINGS: u32 = 0x17_99AC;
const TONE_BONUS: u32 = 0x17_99E2;
const SHOWN: u32 = 0x19_65B8;
const FIRST_SHOWN: u32 = 0x19_65F4;
const LAST_SHOWN: u32 = 0x19_65F0;
const CHOSEN: u32 = 0x19_65E8;
const CHOSEN_TEXT: u32 = 0x19_6620;
const CHOSEN_ROW: u32 = 0x19_66B8;
const HEADING: u32 = 0x19_0D0F;
pub const POOL: u32 = 0x19_65A0;
pub const TABLE: u32 = 0x19_65C4;
const POOL_AT: u32 = 0x19_6584;
const TABLE_AT: u32 = 0x19_6588;
pub const LINES: u32 = 0x19_65A8;
pub const HEAD_TABLE: u32 = 0x19_65AC;
const HEAD_AT: u32 = 0x19_6570;
pub const HEAD_LINES: u32 = 0x19_65D8;
const WORD: u32 = 0x19_03A4;
const SCRATCH: u32 = 0x14_7954;
const IMAGES: [u32; 3] = [0x19_5BE8, 0x19_65E4, 0x19_65F8];
const SCREEN: u32 = 0x19_658C;

fn sx16(v: u32) -> u32 {
    v as u16 as i16 as i32 as u32
}

/// 19067: the reaction to the chosen tone: polite (0) rolls against the
/// player's etiquette (skill 1), blunt (2) against streetwise (2), each
/// +10 on a success, -5 otherwise (the skill counted used on the tone's
/// first roll), plus the tone and page's bonus (1799E2) and personality
/// / 5; kept per tone once rolled. 0, 1 or 2 against a 0..20 roll.
pub fn reaction(m: &mut Machine) -> u32 {
    let mut v: i32 = 0;
    let p = m.r32(PLAYER);
    if m.r8(TONE) == 0 {
        let skill = m.r16(p.wrapping_add(0xA3)) as i16 as i32;
        v += if range(m, 1, 100).unwrap() < skill { 10 } else { -5 };
        if m.r32(ROLLED) == 0 {
            add_skill_uses(m, 1, 1);
        }
    }
    if m.r8(TONE) == 2 {
        let p = m.r32(PLAYER);
        let skill = m.r16(p.wrapping_add(0xA9)) as i16 as i32;
        v += if range(m, 1, 100).unwrap() < skill { 10 } else { -5 };
        if m.r32(ROLLED + 8) == 0 {
            add_skill_uses(m, 2, 1);
        }
    }
    let k = (m.r8(CATEGORY) as u32).wrapping_add(1u32.wrapping_sub(m.r8(PAGE) as u32).wrapping_mul(4));
    v = v.wrapping_add(m.r16(TONE_BONUS.wrapping_add(k.wrapping_mul(2))) as i16 as i32);
    let pers = m.r16(m.r32(PLAYER).wrapping_add(0x2A)) as i16 as i32;
    v = v.wrapping_add(pers / 5);
    let roll = range(m, 0, 0x14).unwrap();
    let slot = ROLLED + 4 * m.r8(TONE) as u32;
    if m.r32(slot) != 0 {
        v = m.r32(slot) as i32;
    } else {
        m.w32(slot, v as u32);
    }
    if v < roll {
        0
    } else if roll + 0x1E <= v {
        2
    } else {
        1
    }
}

/// 18BDC: how the player's memberships (kind-0Ah objects under the player)
/// stand with faction `id`: 0 a member of it; else the closest of 1 (a
/// shared parent, +15 to the standing), 2 (allied, +10), 3 (enemies: the
/// standing set to 20, not added), 4 (a shared enemy,
/// +5), 5 (a shared ally, +5), 6 (an ally of mine their enemy's ally,
/// -5), 7 (an enemy of mine their ally's enemy, -5), 8 none; the factions
/// compared are noted at 190DE4.. .
pub fn relation(m: &mut Machine, id: u32) -> u32 {
    let mut best = 8;
    let them = faction::find(m, sx16(id));
    let mut o = m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F));
    while o != 0 {
        if m.r8(o) == 0xA {
            let mine = faction::find(m, sx16(m.r16(o.wrapping_add(0x4A)) as u32));
            m.w32(0x19_0DE4, mine);
            m.w32(0x19_0DE8, them);
            if sx16(id) == m.r16(mine.wrapping_add(0x21)) as u32 {
                return 0;
            }
            let (pm, pt) = (m.r32(mine.wrapping_add(0x58)), m.r32(them.wrapping_add(0x58)));
            if (pm != 0 && pt != 0 && pm == pt) || pm == them || pt == mine {
                m.w32(0x19_0DFC, if pm != 0 { pm } else { mine });
                if best > 1 {
                    best = 1;
                }
                add_standing(m, 0xF);
            }
            if (faction::is_ally(m, mine, them) != 0 || faction::is_ally(m, them, mine) != 0) && best > 2 {
                add_standing(m, 0xA);
                best = 2;
            }
            if (faction::is_enemy(m, mine, them) != 0 || faction::is_enemy(m, them, mine) != 0) && best > 3 {
                m.w16(STANDING, 0x14);
                best = 3;
            }
            for i in 0..3 {
                for j in 0..3 {
                    let a = m.r32(mine + 0x44 + 4 * i);
                    if a != 0 && a == m.r32(them + 0x44 + 4 * j) && best > 4 {
                        m.w32(0x19_0DEC, a);
                        best = 4;
                        add_standing(m, 5);
                    }
                }
            }
            for i in 0..3 {
                for j in 0..3 {
                    let a = m.r32(mine + 0x38 + 4 * i);
                    if a != 0 && a == m.r32(them + 0x38 + 4 * j) && best > 5 {
                        m.w32(0x19_0DF0, a);
                        best = 5;
                        add_standing(m, 5);
                    }
                }
            }
            for i in 0..3 {
                for j in 0..3 {
                    let a = m.r32(mine + 0x38 + 4 * i);
                    if a != 0 && faction::is_ally(m, mine, m.r32(them + 0x44 + 4 * j)) != 0 && best > 6 {
                        m.w32(0x19_0DF4, a);
                        best = 6;
                        add_standing(m, 0xFFFB);
                    }
                }
            }
            for i in 0..3 {
                for j in 0..3 {
                    let a = m.r32(mine + 0x44 + 4 * i);
                    if a != 0 && faction::is_enemy(m, mine, m.r32(them + 0x38 + 4 * j)) != 0 && best > 7 {
                        m.w32(0x19_0DF8, a);
                        best = 7;
                        add_standing(m, 0xFFFB);
                    }
                }
            }
        }
        o = m.r32(o.wrapping_add(0x37));
    }
    best
}

fn add_standing(m: &mut Machine, n: u16) {
    m.w16(STANDING, m.r16(STANDING).wrapping_add(n));
}

/// 18ACE: the greeting (a TEXT.RSC record) of a person of faction `id`,
/// or 0 for a temple or knightly order's (kinds 0Fh, 0Eh): by 18BDC's
/// relation, the faction's reputation and the player's with its social
/// kind, against a 0..15 roll less 10 - below it they refuse (1966BA).
pub fn greeting(m: &mut Machine, id: u32) -> u32 {
    let f = faction::find(m, sx16(id));
    if matches!(m.r8(f), 0xE | 0xF) {
        return 0;
    }
    let rel = relation(m, id);
    add_standing(m, m.r16(f.wrapping_add(0x1D)));
    let sk = m.r8(f.wrapping_add(0x36)) as u32;
    if sk < 5 {
        let rep = m.r16(m.r32(PLAYER).wrapping_add(sk * 2).wrapping_add(0x91));
        add_standing(m, rep);
    }
    let roll = range(m, 0, 0xF).unwrap() - 10;
    let standing = m.r16(STANDING) as i16 as i32;
    let row = GREETINGS.wrapping_add(rel.wrapping_mul(6));
    if standing >= roll && m.r16(f.wrapping_add(0x1D)) as i16 >= 0x1E {
        sx16(m.r16(row) as u32)
    } else if standing >= roll {
        sx16(m.r16(row + 2) as u32)
    } else {
        m.w8(REFUSES, 1);
        sx16(m.r16(row + 4) as u32)
    }
}

/// 1822D: a building record's topic category: its kind's index in the
/// kind table (179D0C, 13 kinds), 0Dh for a kind not there; for a house
/// (1) or a kind past 10h, 0Dh when marked as a quest's (+F bit 3), else
/// -1.
pub fn category(m: &Machine, rec: u32) -> u32 {
    let k = m.r8(rec.wrapping_add(0x18));
    if k == 1 || k > 0x10 {
        if m.r8(rec.wrapping_add(0xF)) & 8 == 0 { 0xFFFF_FFFF } else { 0xD }
    } else {
        let at = memchr(m, KINDS, k, 0xD);
        if at == 0 { 0xD } else { at.wrapping_sub(KINDS) }
    }
}

/// 18339: mark (+F bit 3) the world's building records someone of a quest
/// keeps (342E3).
pub fn mark_quest_buildings(m: &mut Machine, h: &mut impl TalkHooks) {
    let wb = m.r32(WORLD_BLOCK);
    let mut rec = m.r32(wb.wrapping_add(0x2B));
    for _ in 0..m.r16(m.r32(WORLD_BLOCK).wrapping_add(0x29)) as i32 {
        if h.building_npc(m, rec) != 0 {
            m.w8(rec.wrapping_add(0xF), m.r8(rec.wrapping_add(0xF)) | 8);
        }
        rec = rec.wrapping_add(0x1A);
    }
}

fn entry(m: &Machine, i: u32) -> u32 {
    m.r32(TOPICS).wrapping_add(i.wrapping_mul(0x13))
}

fn next_entry(m: &mut Machine) -> u32 {
    let n = m.r32(TOPIC_COUNT);
    m.w32(TOPIC_COUNT, n.wrapping_add(1));
    n
}

/// 17E5B: the topic list of places: every building record of a kind
/// below 11h but a house, by its kind's category (0Dh if none) and
/// distance (1811D), then the quests' places (174C3 4), an end entry
/// (0Eh), and a bubble sort by distance of all but the last two.
pub fn place_topics(m: &mut Machine, h: &mut impl TalkHooks) -> Option<()> {
    let mut rec = m.r32(m.r32(WORLD_BLOCK).wrapping_add(0x2B));
    m.w32(TOPIC_COUNT, 0);
    let mut i = 0;
    while i < m.r16(m.r32(WORLD_BLOCK).wrapping_add(0x29)) as i32 {
        let k = m.r8(rec.wrapping_add(0x18));
        if k < 0x11 && k != 1 {
            let at = memchr(m, KINDS, k, 0xD);
            let e = entry(m, m.r32(TOPIC_COUNT));
            m.w8(e, if at == 0 { 0xD } else { (at as u8).wrapping_sub(0xC) });
            m.w8(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(1), 0);
            let d = distance_to(m, h, rec);
            m.w32(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(0xB), d);
            let n = next_entry(m);
            m.w32(entry(m, n).wrapping_add(3), rec);
        }
        if m.faulted() {
            return None;
        }
        rec = rec.wrapping_add(0x1A);
        i += 1;
    }
    quest_topics(m, h, 4)?;
    let e = entry(m, m.r32(TOPIC_COUNT));
    m.w8(e, 0xE);
    m.w8(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(1), 0);
    let n = next_entry(m);
    m.w32(entry(m, n).wrapping_add(3), 0);
    let mut lim = m.r32(TOPIC_COUNT) as i32 - 2;
    if lim > 1 {
        let mut swapped = true;
        while swapped {
            swapped = false;
            for j in 0..lim.max(0) as u32 {
                let a = m.r32(entry(m, j).wrapping_add(0xB)) as i32;
                let b = m.r32(entry(m, j + 1).wrapping_add(0xB)) as i32;
                if b < a {
                    swapped = true;
                    swap(m, entry(m, j), entry(m, j + 1));
                }
                if m.faulted() {
                    return None;
                }
            }
            lim -= 1;
        }
    }
    Some(())
}

/// The swap's three checked copies (A1023) through a stack buffer.
fn swap(m: &mut Machine, a: u32, b: u32) {
    let ta: Vec<u8> = (0..0x13).map(|i| m.r8(a + i)).collect();
    copied(m, 0x68E);
    copied(m, 0x68F);
    for i in 0..0x13 {
        let v = m.r8(b + i);
        m.w8(a + i, v);
    }
    copied(m, 0x690);
    for (i, v) in ta.into_iter().enumerate() {
        m.w8(b + i as u32, v);
    }
}

fn copied(m: &mut Machine, line: u32) {
    mc_call(m, 4, line, TALK_C);
    mc_enter(m, 0x11);
    mc_leave(m);
}

/// 174C3: the running quests' (kind-0Eh objects under [195A00]) topics:
/// `mode` 4 the places of their people (section 4: a place's building
/// record, a new entry when its kind has no category, else the place
/// words added to an entry after the end for each entry naming it); 5
/// the people (section 3) drawn as list lines into the entries from
/// [1965B8]; others nothing.
pub fn quest_topics(m: &mut Machine, h: &mut impl TalkHooks, mode: u32) -> Option<()> {
    let mut q = m.r32(m.r32(QUESTS).wrapping_add(0x3F));
    while q != 0 {
        let next = m.r32(q.wrapping_add(0x37));
        if m.r8(q) == 0xE {
            m.w32(0x19_5D00, q);
            let blk = q.wrapping_add(0x47);
            m.w32(0x19_9780, blk);
            m.w32(0x19_9764, blk);
            if mode == 4 {
                let mut r = section(m, m.r32(0x19_9780), 4);
                let mut i = 0;
                while i < m.r16(m.r32(0x19_9780).wrapping_add(0x18)) as i16 as i32 {
                    let obj = m.r32(r.wrapping_add(0x10));
                    let place = m.r32(obj.wrapping_add(0x33));
                    if place != 0 && m.r8(r.wrapping_add(2)) & 0x80 == 0 && m.r8(place) != 1 {
                        let text = h.quest_symbol(m, m.r32(r.wrapping_add(0xC)), 0, 0)?;
                        let rec = building_record(m, place);
                        let k = m.r8(rec.wrapping_add(0x18));
                        if k < 0x11 && k != 1 {
                            let mut j = 0;
                            while j < m.r32(TOPIC_COUNT) as i32 {
                                if m.r32(entry(m, j as u32).wrapping_add(3)) == rec {
                                    let quest = m.r8(m.r32(0x19_9780));
                                    let e = entry(m, m.r32(TOPIC_COUNT));
                                    m.w8(e.wrapping_add(2), quest);
                                    let w = m.r16(r.wrapping_add(0x14));
                                    m.w16(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(0xF), w);
                                    let n = next_entry(m);
                                    let w = m.r16(r.wrapping_add(0x16));
                                    m.w16(entry(m, n).wrapping_add(0x11), w);
                                }
                                if m.faulted() {
                                    return None;
                                }
                                j += 1;
                            }
                        } else {
                            let y = m.r32(SHOWN).wrapping_sub(m.r32(FIRST_SHOWN)).wrapping_mul(7).wrapping_add(0x47);
                            h.list_item(m, text, 6, y, None, 0x9C);
                            let c = category(m, rec);
                            m.w8(entry(m, m.r32(TOPIC_COUNT)), c as u8);
                            let d = distance_to(m, h, rec);
                            m.w32(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(0xB), d);
                            m.w32(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(3), rec);
                            m.w8(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(1), 1);
                            let quest = m.r8(m.r32(0x19_9780));
                            m.w8(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(2), quest);
                            let w = m.r16(r.wrapping_add(0x14));
                            m.w16(entry(m, m.r32(TOPIC_COUNT)).wrapping_add(0xF), w);
                            let n = next_entry(m);
                            let w = m.r16(r.wrapping_add(0x16));
                            m.w16(entry(m, n).wrapping_add(0x11), w);
                        }
                    }
                    if m.faulted() {
                        return None;
                    }
                    r = r.wrapping_add(0x18);
                    i += 1;
                }
            } else if mode == 5 {
                let mut r = section(m, m.r32(0x19_9764), 3);
                let mut i = 0;
                while i < m.r16(m.r32(0x19_9780).wrapping_add(0x16)) as i16 as i32 {
                    let obj = m.r32(r.wrapping_add(0xC));
                    if obj != 0 {
                        let place = m.r32(obj.wrapping_add(0x33));
                        if place != 0 && place != m.r32(TALKED_TO) && m.r16(r.wrapping_add(2)) & 0x8000 == 0 {
                            let text = h.quest_symbol(m, m.r32(r.wrapping_add(8)), 0, 0)?;
                            let shown = m.r32(SHOWN) as i32;
                            if shown < m.r32(FIRST_SHOWN) as i32 || (m.r32(LAST_SHOWN) as i32) < shown {
                                m.w32(SHOWN, (shown + 1) as u32);
                            } else {
                                let colour = if m.r32(CHOSEN) == shown as u32 {
                                    let row = CHOSEN_TEXT.wrapping_add(m.r8(CHOSEN_ROW) as u32 * 0x41);
                                    strcpy_at(m, row, text, 4, TALK_C, 0x5A8);
                                    0xF4
                                } else {
                                    0x91
                                };
                                let y = (shown as u32).wrapping_sub(m.r32(FIRST_SHOWN)).wrapping_mul(7).wrapping_add(0x47);
                                h.list_item(m, text, 6, y, Some(colour), 0x9C);
                                let place = m.r32(m.r32(r.wrapping_add(0xC)).wrapping_add(0x33));
                                let rec = building_record(m, place);
                                let s = m.r32(SHOWN);
                                m.w32(entry(m, s).wrapping_add(3), rec);
                                m.w8(entry(m, m.r32(SHOWN)).wrapping_add(1), 2);
                                let quest = m.r8(m.r32(0x19_9780));
                                m.w8(entry(m, m.r32(SHOWN)).wrapping_add(2), quest);
                                let w = m.r16(r.wrapping_add(0x10));
                                m.w16(entry(m, m.r32(SHOWN)).wrapping_add(0xF), w);
                                let s = m.r32(SHOWN);
                                m.w32(SHOWN, s.wrapping_add(1));
                                let w = m.r16(r.wrapping_add(0x12));
                                m.w16(entry(m, s).wrapping_add(0x11), w);
                            }
                        }
                    }
                    if m.faulted() {
                        return None;
                    }
                    r = r.wrapping_add(0x14);
                    i += 1;
                }
            }
        }
        if m.faulted() {
            return None;
        }
        q = next;
    }
    Some(())
}

/// 17021: the next line in the pool: past the last one's NUL.
fn next_line(m: &mut Machine) -> u32 {
    let at = m.r32(POOL_AT);
    let n = strlen(m, at);
    m.w32(POOL_AT, at.wrapping_add(n).wrapping_add(1));
    m.r32(POOL_AT)
}

/// 16CF2: add line `s` to the log (to the heading's table while 190D0F is
/// set).
pub fn add_line(m: &mut Machine, s: u32) {
    let (table, count, line) = if m.r8(HEADING) != 0 { (HEAD_AT, HEAD_LINES, 0x47C) } else { (TABLE_AT, LINES, 0x481) };
    let p = next_line(m);
    let n = m.r32(count);
    m.w32(m.r32(table).wrapping_add(n.wrapping_mul(4)), p);
    m.w32(count, n.wrapping_add(1));
    let dst = m.r32(m.r32(table).wrapping_add(n.wrapping_mul(4)));
    strcpy_at(m, dst, s, 4, TALK_C, line);
}

/// 16DA8: the next word of `*at` (bytes above 20h, else one byte) into
/// 1903A4, past it; its width.
fn next_word(m: &mut Machine, at: &mut u32) -> i32 {
    let (mut w, mut i) = (0i32, 0u32);
    while m.r8(*at) > 0x20 {
        let c = m.r8(*at);
        m.w8(WORD + i, c);
        w = w.wrapping_add(char_width(m, c) as i32);
        *at = at.wrapping_add(1);
        i += 1;
    }
    if w == 0 && m.r8(*at) != 0 {
        let c = m.r8(*at);
        m.w8(WORD + i, c);
        w = char_width(m, c) as i32;
        *at = at.wrapping_add(1);
        i += 1;
    }
    m.w8(WORD + i, 0);
    w
}

/// 16B91: lay `text` out in lines of the window from `x1` to `x2` into the
/// log, a blank line first unless the log is empty (or the heading's);
/// [1965B4] scrolled to show the last 18 lines.
pub fn layout(m: &mut Machine, text: u32, x1: u32, x2: u32) {
    let mut at = text;
    let mut col = 0i32;
    m.w8(WORK, 0);
    if m.r8(HEADING) == 0 && m.r32(LINES) != 0 {
        add_line(m, 0x17_041B);
    }
    while m.r8(at) != 0 {
        let w = next_word(m, &mut at);
        if col.wrapping_add(w).wrapping_add(x1 as i32) < x2 as i32 {
            strcat_at(m, WORK, WORD, TALK_C, 0x454, 0x800);
            col = col.wrapping_add(w);
        } else {
            add_line(m, WORK);
            strcpy_at(m, WORK, WORD, 0x800, TALK_C, 0x45A);
            col = w;
        }
    }
    add_line(m, WORK);
    if m.r8(HEADING) == 0 {
        let v = m.r32(LINES).wrapping_sub(0x12);
        m.w32(0x19_65B4, if (v as i32) < 0 { 0 } else { v });
    }
}

/// 165C3: say `text`: into both scratch copies, then laid out in the
/// answer window.
pub fn say(m: &mut Machine, text: u32, lines: (u32, u32)) {
    let s = m.r32(SCRATCH);
    strcpy_at(m, s.wrapping_add(90000), text, 4, TALK_C, lines.0);
    m.w8(0x19_66BB, 1);
    let s = m.r32(SCRATCH);
    strcpy_at(m, s.wrapping_add(95000), text, 4, TALK_C, lines.1);
    let s = m.r32(SCRATCH);
    layout(m, s.wrapping_add(90000), 0xBE, 0x12E);
}

/// 1652C: say TEXT.RSC's record `id` (4A6B5).
pub fn say_record(m: &mut Machine, h: &mut impl TalkHooks, id: u32) -> Option<()> {
    text_record(m, h, id, 0, 0)?;
    say(m, WORK, (0x3A6, 0x3A8));
    Some(())
}

/// 1710E: a fresh heading table.
pub fn reset_heading(m: &mut Machine) {
    if m.r32(HEAD_TABLE) == 0 {
        let p = alloc(m, 0x5000, TALK_C, 0x4E9);
        m.w32(HEAD_TABLE, p);
    }
    memset_at(m, m.r32(HEAD_TABLE), 0, 0x5000, TALK_C, 0x4EB, 4);
    m.w32(HEAD_AT, m.r32(HEAD_TABLE));
    m.w32(HEAD_LINES, 0);
}

/// 17055: a fresh log (pool and table allocated once), then 1710E.
pub fn reset_log(m: &mut Machine) {
    if m.r32(POOL) == 0 {
        let p = alloc(m, 0x5000, TALK_C, 0x4D6);
        m.w32(POOL, p);
    }
    if m.r32(TABLE) == 0 {
        let p = alloc(m, 0x5000, TALK_C, 0x4D9);
        m.w32(TABLE, p);
    }
    memset_at(m, m.r32(POOL), 0, 0x5000, TALK_C, 0x4DB, 4);
    memset_at(m, m.r32(TABLE), 0, 0x5000, TALK_C, 0x4DC, 4);
    m.w32(POOL_AT, m.r32(POOL));
    m.w32(TABLE_AT, m.r32(TABLE));
    m.w32(LINES, 0);
    reset_heading(m);
}

fn free_block(m: &mut Machine, at: u32, line: u32) {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        release(m, p, TALK_C, line);
        m.w32(at, FREED);
    }
}

/// 15F4E: the conversation is over: (sound and input drained) one who
/// refused is marked (+1A bit 7; a kind-35h person also +1D bit 0), the
/// face, pictures and screen copy freed, the mode back to 0. None where
/// the original waits forever on [142309].
pub fn end(m: &mut Machine, h: &mut impl TalkHooks) -> Option<()> {
    if m.r8(0x14_2309) != 0 {
        return None;
    }
    while m.r8(0x12_AC00) != 0 {
        h.drain(m);
    }
    if m.r8(REFUSES) != 0 {
        let o = m.r32(TALKED_TO);
        m.w8(o.wrapping_add(0x1A), m.r8(o.wrapping_add(0x1A)) | 0x80);
        if m.r8(m.r32(TALKED_TO)) == 0x35 {
            let o = m.r32(TALKED_TO);
            m.w8(o.wrapping_add(0x1D), m.r8(o.wrapping_add(0x1D)) | 1);
        }
    }
    free_block(m, FACE, 0x2F8);
    m.w8(FACE_LOADED, 0);
    free_block(m, IMAGES[0], 0x2FA);
    free_block(m, IMAGES[1], 0x2FB);
    free_block(m, SCREEN, 0x2FC);
    free_block(m, IMAGES[2], 0x2FD);
    m.w8(MODE, 0);
    m.w8(0x19_6272, 0);
    m.w8(0x18_7CA8, 1);
    Some(())
}

/// 14AE8: talk with `obj`: a guard's if the guards are after the player
/// (41347 bit 1: sent for, 40C87); else the window's state, topics, log,
/// the person's face, then the first words - a rumour about them
/// (rumour.rs 1D46A, RUMOR.DAT read into [195C44]), or the greeting (a refusal ends it with a message box), or
/// by disposition. 1 while talking (mode 0Ch); straight 1 if already in
/// a conversation's sub-mode (19626F 0Ch, mode 8). None where the
/// original faults or ends the game.
pub fn converse(m: &mut Machine, h: &mut impl TalkHooks, obj: u32) -> Option<u32> {
    m.guard(|m| opened(m, h, obj)).flatten()
}

fn opened(m: &mut Machine, h: &mut impl TalkHooks, obj: u32) -> Option<u32> {
    if m.r8(PREV_MODE) == 0xC && m.r8(MODE) == 8 {
        return Some(1);
    }
    if obj != 0 {
        if m.r8(m.r32(FACTION).wrapping_add(0x36)) == 4 && h.crime_seen(m) & 2 != 0 {
            m.w8(0x19_627F, m.r8(0x19_627F) & 2);
            m.w8(0x19_627E, 7);
            h.send_guards(m, 0);
            return Some(0);
        }
        m.w8(0x19_66B4, 0);
        m.w8(REFUSES, 0);
        m.w8(FEE_ACTIVE, 0);
        m.w32(TALKED_TO, obj);
        h.mode(m, 4);
        m.w8(MODE, 0xC);
        for (at, name) in IMAGES.iter().zip([0x17_03C9, 0x17_03D6, 0x17_03E3]) {
            let p = h.load_image(m, name);
            m.w32(*at, p);
        }
        let p = alloc(m, 0xFA00, TALK_C, 0xE1);
        m.w32(SCREEN, p);
        m.w8(0x19_6272, 1);
        m.w8(0x19_66BB, 0);
        m.w8(TONE, 1);
        m.w8(PAGE, 1);
        m.w8(CATEGORY, 0);
        m.w32(FIRST_SHOWN, 0);
        m.w32(LAST_SHOWN, 0xD);
        m.w32(CHOSEN, 0);
        m.w8(0x19_66B3, 1);
        m.w16(0x19_66A4, 0);
        m.w8(0x19_66B7, 0);
        m.w16(STANDING, 0);
        m.w32(ROLLED + 8, 0);
        m.w32(ROLLED + 4, 0);
        m.w32(ROLLED, 0);
        m.w32(0x19_5D28, 0x19_65FC);
        let p = m.r32(0x19_5C44).wrapping_add(0xFD00);
        m.w32(TOPICS, p);
        mark_quest_buildings(m, h);
        m.w8(0x19_66B0, 1);
        place_topics(m, h)?;
        m.w8(0x19_66AA, m.r8(0x19_66AA) | 2);
        m.w8(0x18_7CA8, 0);
        m.w8(HEADING, 0);
        reset_log(m);
        let seed = rand(m);
        m.w32(0x19_65C8, seed);
        if m.r8(FACE_LOADED) == 0 {
            h.person_face(m, m.r32(TALKED_TO), m.r32(FACE));
        }
        let rumour = crate::rumour::about_person(m, h, m.r32(m.r32(TALKED_TO).wrapping_add(0x1F)))?;
        let own = m.r32(OWN_FACTION);
        let of = if matches!(m.r8(own), 0xE | 0xF) { own } else { m.r32(FACTION) };
        let id = m.r16(of.wrapping_add(0x21)) as u32;
        let sk = m.r8(of.wrapping_add(0x36)) as u32;
        let social = match if sk < 5 { sk } else { 1 } {
            1 => 0,
            0 => 1,
            s => s,
        };
        m.w32(0x19_65A4, social);
        let r = reaction(m);
        m.w32(0x19_65BC, r);
        if rumour != 0 {
            say(m, rumour, (0x3AE, 0x3B0));
        } else {
            let g = greeting(m, id);
            if g != 0 {
                if m.r8(REFUSES) != 0 {
                    end(m, h)?;
                    h.message(m, sx16(g));
                    return Some(0);
                }
                say_record(m, h, g)?;
            } else {
                let d = m.r32(DISPOSITION) as i32;
                let id = if d < 0 {
                    0x1C26
                } else if d < 10 {
                    0x1C27
                } else if d < 0x1E {
                    0x1C28
                } else {
                    0x1C29
                };
                say_record(m, h, id)?;
            }
        }
    }
    Some((m.r8(MODE) == 0xC) as u32)
}
