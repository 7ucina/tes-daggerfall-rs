//! crime.c: arrest and the court.
//!
//! The court is a small state machine (the step byte 190D18) run once a
//! frame by 2118B after 20C87 opens a case:
//!   1  the plea: 196271 = 1 pleads guilty, otherwise 8 (debate)
//!   2  "pay what you can" message, then 3
//!   3  prison: 217E7 serves the days, vitals restored, 100
//!   5  set free; 6/7 thrown out; 8 the persuasion roll; 9 refused;
//!   100 end of the court (21680).
//! Region records are 50h bytes at 18F08C: +1 flags (1 pardoned, 2
//! banished), +2 the legal reputation (word). The region is [196268].
//!
//! Sentences: crime records at 179EE0, 8 bytes: +0 multiplier byte, +2
//! base, +4 minimum, +6 maximum (words). The sentence is the base plus
//! reputation times multiplier whatever the reputation's sign - a good
//! reputation lengthens it as much as a bad one (kept) - clamped (every
//! shipped minimum is below its base, so only the maximum ever bites;
//! crimes 9 and 10 have a maximum of 0 and cost nothing), then
//! dealt out 40 at a time by coin flips: heads 40 gold of fine, tails 3
//! days of prison; fine the player cannot pay becomes days, 40 to a day.
//!
//! Player record (block): +20/+28 strength/endurance, +2A personality,
//! +7C/+7E health and maximum, +8D/+8F spell points and maximum, +9B
//! fatigue, +A3/+A9 the values of skills 1 and 2.

use crate::character::add_skill_uses;
use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::random::{rand, range};

pub const PLAYER: u32 = 0x19_5BE0;
pub const REGION: u32 = 0x19_6268;
pub const REGIONS: u32 = 0x18_F08C;
pub const MODE: u32 = 0x19_6274;
pub const STEP: u32 = 0x19_0D18;
pub const CRIME: u32 = 0x19_0D17;
pub const DEFENCE: u32 = 0x19_0D16;
pub const PLEA: u32 = 0x19_6271;
pub const FINE: u32 = 0x19_0CAC;
pub const DAYS: u32 = 0x19_0DC8;
pub const SEVERITY: u32 = 0x19_6B08;
pub const IMAGE: u32 = 0x19_5BE8;
/// Where the court picture is copied (XnGine's back buffer pointer).
pub const SCREEN: u32 = 0x14_3550;
pub const WORLD: u32 = 0x19_5AC4;
const CRIMES: u32 = 0x17_9EE0;
const SEVERITIES: u32 = 0x17_9EAC;
const FILE: u32 = 0x17_06E1;
const FREED: u32 = 0x9797_9797;

/// Routines outside crime.c the court reaches.
pub trait CrimeHooks {
    /// 6974E: a sound.
    fn sound(&mut self, m: &mut Machine, s: u32);
    /// 876AD (region, 1, the world's word +1B, 0) indoors-to-court.
    fn leave_building(&mut self, m: &mut Machine, region: u32, a: u32, b: u32, c: u32);
    /// 7F349: gold the player has (carried and in the bank).
    fn gold(&mut self, m: &mut Machine) -> u32;
    /// 6CB53: load a picture; returns its buffer.
    fn load_image(&mut self, m: &mut Machine, name: u32, b: u32) -> u32;
    /// CDD81: present the screen.
    fn show(&mut self, m: &mut Machine, a: u32);
    /// 702A0: the player's item of a special kind (pointer to its byte), or 0.
    fn find_item(&mut self, m: &mut Machine, kind: u32) -> u32;
    /// 3F09F: a message.
    fn message(&mut self, m: &mut Machine, id: u32, a: u32);
    /// 8E3F7: walk the world's objects with the callback 20C55.
    fn walk(&mut self, m: &mut Machine, root: u32, callback: u32);
    /// 7D723: after the walk.
    fn after_walk(&mut self, m: &mut Machine);
    /// 7D62B: a question box (7 arguments, 3 of them on the stack).
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]);
    /// 7F2A8 / 7F558 / 7F1E3 / 7F638: can afford, wealth, take gold,
    /// the debt that becomes days.
    fn can_afford(&mut self, m: &mut Machine, gold: u32) -> u32;
    fn wealth(&mut self, m: &mut Machine) -> u32;
    fn take_gold(&mut self, m: &mut Machine, gold: u32);
    fn owe(&mut self, m: &mut Machine, days: u32, rest: u32);
    /// 9A744: put the player out of the court (where = 4, 8, 0Ch).
    fn put_out(&mut self, m: &mut Machine, world: u32, where_: u32);
    /// 217E7: serve `days` in prison (draws on the VGA page at A0000h,
    /// which the port's flat layout cannot host).
    fn serve(&mut self, m: &mut Machine, days: u32);
    /// 191DA: the faction of a region (kind 0Fh); 1B470: its reputation event.
    fn region_faction(&mut self, m: &mut Machine, region: u32, kind: u32) -> u32;
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32);
    /// 4AB2F: time passes (minutes).
    fn pass_time(&mut self, m: &mut Machine, minutes: u32);
    /// A0024: free a heap block (file, line).
    fn release(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32);
    /// 8DA91: delete an object and its tree.
    fn delete_object(&mut self, m: &mut Machine, obj: u32);
}

fn rep_at(m: &Machine) -> u32 {
    REGIONS + 2 + m.r8(REGION) as u32 * 0x50
}

fn legal_rep(m: &Machine) -> i32 {
    m.r16(rep_at(m)) as i16 as i32
}

/// 20BBB: a persona's coin flips (gender from the player's when `player`).
pub fn persona(m: &mut Machine, player: u32) {
    let r = rand(m);
    m.w8(0x19_0D1F, (r & 1) as u8);
    let female = if player != 0 {
        m.w32(0x19_0CD4, 0);
        m.r8(m.r32(PLAYER) + 0x40) & 1
    } else {
        let r = rand(m);
        m.w32(0x19_0CD4, r);
        (rand(m) & 1) as u8
    };
    m.w8(0x19_0D20, female);
    let r = rand(m);
    m.w32(0x19_0CD8, r);
    m.w8(0x19_0D21, (female == 0) as u8);
    let r = rand(m);
    m.w32(0x19_0CDC, r);
    m.w8(0x19_0D22, 0);
}

/// 21775: health and spell points to their maxima, fatigue to
/// (strength + endurance) * 64.
pub fn restore(m: &mut Machine) {
    let p = m.r32(PLAYER);
    let v = m.r16(p + 0x7E);
    m.w16(p + 0x7C, v);
    let v = m.r16(p + 0x8F);
    m.w16(p + 0x8D, v);
    let f = m.r16(p + 0x20).wrapping_add(m.r16(p + 0x28)).wrapping_shl(6);
    m.w16(p + 0x9B, f);
    m.w32(0x19_5D7C, 0);
}

/// 21603: the crime counts against the region: legal reputation moves by
/// severity - 1 (whose sign the table decides), its faction by half that
/// the other way.
pub fn convict(m: &mut Machine, h: &mut impl CrimeHooks) {
    let sev = m.r32(SEVERITY);
    let at = rep_at(m);
    m.w16(at, m.r16(at).wrapping_add(sev.wrapping_sub(1) as u16));
    let f = h.region_faction(m, m.r8(REGION) as u32, 0xF);
    let delta = (sev.wrapping_sub(1) as i32).wrapping_neg() / 2;
    h.faction_event(m, f, delta as u32);
    m.w32(0x1A_4A74, 0);
    m.w32(0x1A_4A70, 0);
    m.w8(0x19_62B2, 1);
}

/// 21597: a lesser offence of kind [19627E]: legal reputation down by its
/// table word, the region's faction by half its dword.
pub fn offence(m: &mut Machine, h: &mut impl CrimeHooks) {
    let entry = 0x17_9EA8 + 4 * m.r8(0x19_627E) as u32;
    let at = rep_at(m);
    m.w16(at, m.r16(at).wrapping_sub(m.r16(entry)));
    let f = h.region_faction(m, m.r8(REGION) as u32, 0xF);
    let delta = ((m.r32(entry) as i32) >> 1).wrapping_neg();
    h.faction_event(m, f, delta as u32);
}

/// 2171A: delete the court's people (the list at 190504, [195B14] of
/// them) except the player.
pub fn clear_people(m: &mut Machine, h: &mut impl CrimeHooks) {
    let mut i = 0i32;
    while i < m.r32(0x19_5B14) as i32 {
        let obj = m.r32(0x19_0504u32.wrapping_add((i as u32).wrapping_mul(4)));
        if obj != m.r32(0x19_5AA0) {
            h.delete_object(m, obj);
        }
        i += 1;
    }
}

/// 21680: the court ends: four hours pass (fatigue kept), the picture is
/// freed, the people cleared.
pub fn end_court(m: &mut Machine, h: &mut impl CrimeHooks) {
    let p = m.r32(PLAYER);
    let fatigue = m.r16(p + 0x9B);
    h.pass_time(m, 0xF0);
    let p = m.r32(PLAYER);
    m.w16(p + 0x9B, fatigue);
    m.w8(0x18_7CA8, 1);
    m.w8(MODE, 0);
    m.w8(0x19_6272, 0);
    let img = m.r32(IMAGE);
    if img != 0 && img != FREED {
        h.release(m, img, FILE, 0x15E);
        m.w32(IMAGE, FREED);
    }
    clear_people(m, h);
    m.w8(0x19_40D5, m.r8(0x19_40D5) & 0xBF);
}

/// The way out by a special item (20FE1 and 21079): message, vitals,
/// conviction, the walk, the end of the court.
fn escape(m: &mut Machine, h: &mut impl CrimeHooks, msg: u32) {
    h.message(m, msg, 1);
    restore(m);
    convict(m, h);
    m.w32(0x19_5D68, 0);
    let w = m.r32(WORLD);
    h.walk(m, w, 0x2_0C55);
    h.after_walk(m);
    m.w32(0x19_5B14, 0);
    end_court(m, h);
}

/// 20C87: open a case for crime `crime` (from 1), or with 0 only ask
/// whether the court is in session. Returns whether it is.
pub fn open_case(m: &mut Machine, h: &mut impl CrimeHooks, crime: u32) -> u32 {
    if m.r8(MODE) == 0x15 || m.r8(0x19_626F) == 0x15 {
        return 1;
    }
    if crime != 0 {
        let c = crime.wrapping_sub(1);
        let snd = m.r32(m.r32(0x1A_4FA0) + 4);
        h.sound(m, snd);
        m.w8(0x19_629C, 1);
        m.w8(CRIME, c as u8);
        let sev = (m.r32(SEVERITIES.wrapping_add(c.wrapping_mul(4))) as i32) >> 1;
        m.w32(SEVERITY, sev as u32);
        if m.r8(0x17_89FA) == 2 {
            let w = m.r16(m.r32(WORLD) + 0x1B) as u32;
            h.leave_building(m, m.r8(REGION) as u32, 1, w, 0);
        }
        let (mut full, mut half) = (0, 0);
        let rep = legal_rep(m);
        if rep < 0 {
            full = (-rep).min(0x4B);
            half = ((-rep) / 2).min(0x4B);
        }
        // the second roll only when the first misses
        let heard = range(m, 1, 100).unwrap() <= half || range(m, 1, 100).unwrap() <= full;
        let defence = if heard { 0 } else { 2 };
        m.w8(DEFENCE, defence);
        let rec = CRIMES.wrapping_add(c.wrapping_mul(8));
        let mult = m.r8(rec) as i32;
        let base = m.r16(rec + 2) as i16 as i32;
        let rep = legal_rep(m);
        let mut s = if rep < 0 {
            base.wrapping_sub(rep.wrapping_mul(mult))
        } else {
            base.wrapping_add(rep.wrapping_mul(mult))
        };
        let (lo, hi) = (m.r16(rec + 4) as i16 as i32, m.r16(rec + 6) as i16 as i32);
        if lo > s {
            s = lo;
        } else if hi < s {
            s = hi;
        }
        let chunks = s / 0x28;
        m.w16(DAYS, 0);
        let mut fine = 0i32;
        for _ in 0..chunks.max(0) {
            if rand(m) & 1 != 0 {
                fine = fine.wrapping_add(0x28);
            } else {
                m.w16(DAYS, m.r16(DAYS).wrapping_add(3));
            }
        }
        let gold = h.gold(m) as i32;
        if gold < fine {
            let gold = h.gold(m) as i32;
            let over = fine.wrapping_sub(gold);
            let days = (m.r16(DAYS) as i16 as i32).wrapping_add(over / 0x28);
            m.w16(DAYS, days as u16);
            fine = fine.wrapping_sub(over);
        }
        m.w8(MODE, 0x15);
        m.w8(0x19_6272, 1);
        let img = h.load_image(m, 0x17_06D4, 0);
        m.w32(IMAGE, img);
        let screen = m.r32(SCREEN);
        memcpy_at(m, screen, img, 64000, FILE, 0x72, 4);
        h.show(m, 1);
        m.w32(FINE, fine as u32);
        m.w8(0x18_7CA8, 0);
        m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x40);
        m.w16(0x19_5F34, 0xC2);
        let p = h.find_item(m, 0);
        let crime_b = m.r8(CRIME) as i8 as i32;
        if (crime_b == 4 || crime_b == 3) && p != 0 {
            let b = m.r8(p) as i32;
            if b >= range(m, 0, 0x13).unwrap() {
                escape(m, h, 0x227);
                return 0;
            }
        }
        let p = h.find_item(m, 3);
        let crime_b = m.r8(CRIME) as i8 as i32;
        if (crime_b <= 2 || crime_b == 0xB) && p != 0 {
            let b = m.r8(p) as i32;
            if b >= range(m, 0, 0x13).unwrap() {
                escape(m, h, 0x226);
                return 0;
            }
        }
        m.w8(PLEA, 0);
        // the original asks the same question on all three paths
        h.ask(m, [0x1F72, 0x10, 0x11, 0, 0x67, 0x6E, 0]);
        m.w8(STEP, 1);
    }
    (m.r8(MODE) == 0x15) as u32
}

/// 2118B: one step of the court.
pub fn court_step(m: &mut Machine, h: &mut impl CrimeHooks) {
    if open_case(m, h, 0) == 0 {
        return;
    }
    let screen = m.r32(SCREEN);
    let img = m.r32(IMAGE);
    memcpy_at(m, screen, img, 64000, FILE, 0xAC, 4);
    if m.r8(MODE) == 8 {
        return;
    }
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x40);
    m.w16(0x19_5F34, 0xC2);
    match m.r8(STEP) {
        1 => {
            if m.r8(PLEA) == 1 {
                let d = m.r8(DEFENCE) as i8;
                if d == 0 {
                    m.w8(STEP, 5);
                } else if d == 1 {
                    m.w8(STEP, 6);
                } else {
                    m.w32(FINE, ((m.r32(FINE) as i32) >> 1) as u32);
                    m.w16(DAYS, ((m.r16(DAYS) as i16) >> 1) as u16);
                    let fine = m.r32(FINE);
                    if h.can_afford(m, fine) != 0 {
                        h.take_gold(m, fine);
                        convict(m, h);
                        if m.r16(DAYS) != 0 {
                            m.w8(STEP, 3);
                        } else {
                            h.put_out(m, m.r32(WORLD), 8);
                            end_court(m, h);
                        }
                    } else {
                        let w = h.wealth(m);
                        let debt = (w.wrapping_sub(m.r32(FINE)) as i32).wrapping_neg();
                        let q = (debt / 0x28).wrapping_add(1);
                        m.w16(0x19_0DCA, q as u16);
                        m.w16(DAYS, m.r16(DAYS).wrapping_add(q as u16));
                        h.owe(m, q as u32, (debt % 0x28) as u32);
                        convict(m, h);
                        h.message(m, 0x1F74, 1);
                        m.w8(STEP, 2);
                    }
                }
            } else {
                h.ask(m, [0x1F80, 0x12, 0x13, 0, 0x6C, 0x64, 0]);
                m.w8(STEP, 8);
            }
        }
        2 => {
            h.message(m, 0x1F77, 1);
            m.w8(STEP, 3);
        }
        3 => {
            h.put_out(m, m.r32(WORLD), 8);
            let days = m.r16(DAYS) as i16 as i32 as u32;
            h.serve(m, days);
            restore(m);
            convict(m, h);
            m.w8(STEP, 100);
        }
        5 => {
            h.message(m, 0x1F7F, 1);
            let at = rep_at(m) - 1;
            m.w8(at, m.r8(at) | 1);
            h.put_out(m, m.r32(WORLD), 8);
            m.w8(STEP, 100);
        }
        6 => {
            h.message(m, 0x1F7C, 1);
            let at = rep_at(m) - 1;
            m.w8(at, m.r8(at) | 2);
            m.w8(STEP, 7);
        }
        7 => {
            h.put_out(m, m.r32(WORLD), 4);
            m.w8(STEP, 100);
        }
        8 => {
            let p = m.r32(PLAYER);
            // the skill's value goes where its number belongs (kept)
            let skill = if m.r8(PLEA) == 2 { m.r16(p + 0xA9) } else { m.r16(p + 0xA3) } as i16 as i32;
            add_skill_uses(m, skill, 1);
            let p = m.r32(PLAYER);
            let pers = m.r16(p + 0x2A) as i16 as i32;
            let chance = ((pers.wrapping_add(skill)) / 2).wrapping_add(legal_rep(m)).clamp(5, 0x5F);
            if range(m, 1, 100).unwrap() <= chance {
                h.message(m, 0x1F7E, 1);
                m.w8(STEP, 9);
            } else {
                let d = m.r8(DEFENCE) as i8;
                if d == 0 {
                    m.w8(STEP, 5);
                } else if d == 1 {
                    m.w8(STEP, 6);
                } else {
                    let r = range(m, 1, 100).unwrap().wrapping_add(legal_rep(m));
                    if r > 0x4B {
                        m.w32(FINE, ((m.r32(FINE) as i32) >> 1) as u32);
                    } else if r < 0x19 {
                        m.w32(FINE, m.r32(FINE).wrapping_shl(1));
                    }
                    m.w8(STEP, 2);
                }
            }
        }
        9 => {
            h.put_out(m, m.r32(WORLD), 0xC);
            m.w8(STEP, 100);
        }
        100 => end_court(m, h),
        _ => {}
    }
}
