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
//! reputation lengthens it as much as a bad one (kept; the fix
//! SentenceRepSign takes it off instead) - clamped (every
//! shipped minimum is below its base, so only the maximum ever bites;
//! crimes 9 and 10 have a maximum of 0 and cost nothing), then
//! dealt out 40 at a time by coin flips: heads 40 gold of fine, tails 3
//! days of prison; fine the player cannot pay becomes days, 40 to a day.
//!
//! Player record (block): +20/+28 strength/endurance, +2A personality,
//! +7C/+7E health and maximum, +8D/+8F spell points and maximum, +9B
//! fatigue, +A3/+A9 the values of skills 1 and 2.

use crate::character::add_skill_uses;
use crate::cstring::memset_at;
use crate::fixes;
use crate::damage::ScreenHooks;
use crate::heap::mc_site;
use crate::object::post_order;
use crate::printf::sprintf_args;
use crate::cstring::memcpy_at;
use crate::guild::membership;
use crate::machine::Machine;
use crate::time::{TimeHooks, pass_minutes};
use crate::money;
use crate::politics::region_faction;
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
/// Time passing (time.rs) runs for real; its own unported callees go to
/// TimeHooks::call.
/// The presentation crime.c and its callees reach (the VGA page's clears,
/// the palette, the prison's text box, the music's loader) goes to
/// ScreenHooks::screen by address.
pub trait CrimeHooks: TimeHooks + ScreenHooks {
    /// 876AD(region, 1, the world's word +1Bh, 0): out of the building
    /// before the court - enter.rs's relocate by default, through
    /// `CrimeEnter` (its unported callees by TimeHooks::call). None where
    /// it faults or ends the game.
    fn leave_building(&mut self, m: &mut Machine, region: u32, a: u32, b: u32, c: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::enter::relocate(m, &mut CrimeEnter(self), region, a, b, c)
    }
    /// 1EC32 inside that 876AD (the port's townblock.rs by default).
    fn court_town_blocks(&mut self, m: &mut Machine) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::town_blocks(m, &mut CrimeEnter(self))
    }
    /// 35D6D inside that 876AD (the port's dungeonblock.rs by default).
    fn court_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::dungeon_block(m, &mut CrimeEnter(self), rec)
    }
    /// 6CB53: load a picture; returns its buffer.
    fn load_image(&mut self, m: &mut Machine, name: u32, b: u32) -> u32;
    /// CDD81: present the screen.
    fn show(&mut self, m: &mut Machine, a: u32);
    /// 3F09F: a message.
    fn message(&mut self, m: &mut Machine, id: u32, a: u32);
    /// 7D723: after the walk.
    fn after_walk(&mut self, m: &mut Machine);
    /// 7D62B: a question box (7 arguments, 3 of them on the stack).
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]);
    /// 1B470: the reputation event of the region's faction (kind 0Fh).
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32);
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
/// the other way (the fix SentenceFavour: the same way).
pub fn convict(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    favour(m, h)?;
    m.w32(0x1A_4A74, 0);
    m.w32(0x1A_4A70, 0);
    m.w8(0x19_62B2, 1);
    Some(())
}

/// 21603's reputations.
fn favour(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    let sev = m.r32(SEVERITY);
    let at = rep_at(m);
    m.w16(at, m.r16(at).wrapping_add(sev.wrapping_sub(1) as u16));
    let f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
    let back = sev.wrapping_sub(1) as i32;
    let delta = if m.fix(&fixes::SENTENCE_FAVOUR) { back / 2 } else { back.wrapping_neg() / 2 };
    h.faction_event(m, f, delta as u32);
    Some(())
}

/// 21597: a lesser offence of kind [19627E]: legal reputation down by its
/// table word, the region's faction by half its dword.
pub fn offence(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    let entry = 0x17_9EA8 + 4 * m.r8(0x19_627E) as u32;
    let at = rep_at(m);
    m.w16(at, m.r16(at).wrapping_sub(m.r16(entry)));
    let f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
    let delta = ((m.r32(entry) as i32) >> 1).wrapping_neg();
    h.faction_event(m, f, delta as u32);
    Some(())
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

/// 9A744(root, kind): the player put out of the court at a random marker
/// of `kind` under `root` (9A139): the camera ([195AA4] +7/+0Bh/+0Fh)
/// takes the marker's position and the view is marked moved ([1940D5]
/// bit 2). 0 with no such marker. None where the marker walk faults.
pub fn put_out(m: &mut Machine, root: u32, kind: u32) -> Option<u32> {
    let found = m.guard(|m| crate::objcode::random(m, root, kind))?;
    if found == 0 {
        return Some(0);
    }
    for k in [7u32, 0xB, 0xF] {
        let v = m.r32(0x19_5F6A + k);
        let cam = m.r32(0x19_5AA4);
        m.w32(cam.wrapping_add(k), v);
    }
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    Some(1)
}

/// The walk of the world's objects (8E3F7, post-order from the world
/// itself) with the callback 20C55: every kind-12h object (a creature) is
/// queued for deletion (7D6EA). None where the walk faults.
pub fn clear_guards(m: &mut Machine, world: u32) -> Option<()> {
    m.guard(|m| {
        post_order(m, world, &mut |m, o| {
            if m.r8(o) == 0x12 {
                money::queue_delete(m, o);
            }
            0
        })
    })
}

/// 217E7: `days` in prison. The prison picture (PRIS00I0.IMG) is loaded,
/// its palette brightened (each of 300h bytes after the 64000-byte image
/// times 4) and set; then a day passes at a time (4AB2F(5A0h)), the
/// picture copied to the back buffer and the days left printed into
/// 1903A4h for the text box; at the end both screens are cleared, the
/// picture freed, the play flags restored, the shake stopped (10FF4) and
/// the vitals restored (21775). A negative count runs on as the
/// original's does. None where time passing or the picture (a freed or
/// wild buffer) faults.
pub fn serve(m: &mut Machine, h: &mut impl CrimeHooks, days: u32) -> Option<()> {
    m.guard(|m| serve_(m, h, days))?
}

/// The checked memcpy (A1023) of a picture to the screen [143550], from
/// crime.c line `line`; to the VGA page A0000h a call (ScreenHooks), as
/// its clears are: in this flat layout A0000h is game code.
fn to_screen(m: &mut Machine, h: &mut impl CrimeHooks, screen: u32, img: u32, n: u32, line: u32) {
    if screen == crate::damage::VGA {
        h.screen(m, 0xA_1023, &[screen, img, n, FILE, line, 4]);
    } else {
        memcpy_at(m, screen, img, n, FILE, line, 4);
    }
}

fn serve_(m: &mut Machine, h: &mut impl CrimeHooks, days: u32) -> Option<()> {
    m.w8(0x19_62B0, 1);
    m.w8(0x19_62A4, 1);
    m.w8(0x19_62A5, 0);
    m.w8(0x19_6294, 1);
    let img = h.load_image(m, 0x17_06E9, 0);
    h.screen(m, 0xA_0040, &[crate::damage::VGA, 0, 0xFA00, FILE, 0x180, 4]);
    for i in 0..0x300u32 {
        let a = img.wrapping_add(i).wrapping_add(0xFA00);
        m.w8(a, m.r8(a).wrapping_shl(2));
    }
    h.screen(m, 0xC_D33A, &[img.wrapping_add(0xFA00), 0, 0x100]);
    let mut left = days;
    while left != 0 {
        pass_minutes(m, h, 0x5A0)?;
        let screen = m.r32(SCREEN);
        to_screen(m, h, screen, img, 0xFA00, 0x187);
        mc_site(m, FILE, 0x188);
        sprintf_args(m, 0x19_03A4, 0x17_06F6, &[left])?;
        h.screen(m, 0x7_CA85, &[0x19_03A4, 0x9C, 0xA5, 0xBE, 0xDB]);
        h.show(m, 0);
        left = left.wrapping_sub(1);
    }
    h.screen(m, 0xA_0040, &[crate::damage::VGA, 0, 0xFA00, FILE, 0x18D, 4]);
    let screen = m.r32(SCREEN);
    if screen == crate::damage::VGA {
        h.screen(m, 0xA_0040, &[screen, 0, 0xFA00, FILE, 0x18E, 4]);
    } else {
        memset_at(m, screen, 0, 0xFA00, FILE, 0x18E, 4);
    }
    h.screen(m, 0x4_FF2E, &[]);
    if img != 0 && img != FREED {
        h.release(m, img, FILE, 0x190);
    }
    m.w8(0x19_6294, 0);
    m.w8(0x19_62A5, 1);
    m.w8(0x19_62B0, 0);
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    m.w8(0x19_62A4, 0);
    // 10FF4: the shake stopped
    m.w32(0x18_DC00, 0);
    restore(m);
    Some(())
}

/// 21680: the court ends: four hours pass (fatigue kept), the picture is
/// freed, the people cleared.
pub fn end_court(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    let fatigue = m.r16(p + 0x9B);
    pass_minutes(m, h, 0xF0)?;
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
    Some(())
}

/// The way out by a special item (20FE1 and 21079): message, vitals,
/// conviction, the walk, the end of the court.
fn escape(m: &mut Machine, h: &mut impl CrimeHooks, msg: u32) -> Option<()> {
    h.message(m, msg, 1);
    restore(m);
    convict(m, h)?;
    m.w32(0x19_5D68, 0);
    let w = m.r32(WORLD);
    clear_guards(m, w)?;
    h.after_walk(m);
    m.w32(0x19_5B14, 0);
    end_court(m, h)
}

/// 20C87's sentence for crime index `c` (from 0): the crime record's base
/// plus the region's legal reputation times its multiplier, the sign
/// dropped (kept; the fix SentenceRepSign: base - rep * mult whatever the
/// sign, a good name shortening it as a bad one lengthens it), then
/// clamped to the record's minimum and maximum.
pub fn sentence(m: &Machine, c: u32) -> i32 {
    let rec = CRIMES.wrapping_add(c.wrapping_mul(8));
    let mult = m.r8(rec) as i32;
    let base = m.r16(rec + 2) as i16 as i32;
    let rep = legal_rep(m);
    let mut s = if rep < 0 || m.fix(&fixes::SENTENCE_REP_SIGN) {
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
    s
}

/// 20C87: open a case for crime `crime` (from 1), or with 0 only ask
/// whether the court is in session. Returns whether it is.
pub fn open_case(m: &mut Machine, h: &mut impl CrimeHooks, crime: u32) -> Option<u32> {
    if m.r8(MODE) == 0x15 || m.r8(0x19_626F) == 0x15 {
        return Some(1);
    }
    if crime != 0 {
        let c = crime.wrapping_sub(1);
        let snd = m.r32(m.r32(0x1A_4FA0) + 4);
        crate::sound::play_music(m, h, snd);
        m.w8(0x19_629C, 1);
        m.w8(CRIME, c as u8);
        let sev = (m.r32(SEVERITIES.wrapping_add(c.wrapping_mul(4))) as i32) >> 1;
        m.w32(SEVERITY, sev as u32);
        to_court(m, h)?;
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
        let s = sentence(m, c);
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
        let gold = money::wealth(m) as i32;
        if gold < fine {
            let gold = money::wealth(m) as i32;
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
        to_screen(m, h, screen, img, 64000, 0x72);
        h.show(m, 1);
        m.w32(FINE, fine as u32);
        m.w8(0x18_7CA8, 0);
        m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x40);
        m.w16(0x19_5F34, 0xC2);
        let p = membership(m, 0);
        let crime_b = m.r8(CRIME) as i8 as i32;
        if (crime_b == 4 || crime_b == 3) && p != 0 {
            let b = m.r8(p) as i32;
            if b >= range(m, 0, 0x13).unwrap() {
                escape(m, h, 0x227)?;
                return Some(0);
            }
        }
        let p = membership(m, 3);
        let crime_b = m.r8(CRIME) as i8 as i32;
        if (crime_b <= 2 || crime_b == 0xB) && p != 0 {
            let b = m.r8(p) as i32;
            if b >= range(m, 0, 0x13).unwrap() {
                escape(m, h, 0x226)?;
                return Some(0);
            }
        }
        m.w8(PLEA, 0);
        // the original asks the same question on all three paths
        h.ask(m, [0x1F72, 0x10, 0x11, 0, 0x67, 0x6E, 0]);
        m.w8(STEP, 1);
    }
    Some((m.r8(MODE) == 0x15) as u32)
}

/// 2118B: one step of the court.
pub fn court_step(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    if open_case(m, h, 0)? == 0 {
        return Some(());
    }
    let screen = m.r32(SCREEN);
    let img = m.r32(IMAGE);
    to_screen(m, h, screen, img, 64000, 0xAC);
    if m.r8(MODE) == 8 {
        return Some(());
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
                    if money::can_afford(m, fine) != 0 {
                        money::take_gold(m, fine)?;
                        // (the prison's step 3 does so again: the fix
                        // SentenceFavour leaves it to that)
                        if m.r16(DAYS) == 0 || !m.fix(&fixes::SENTENCE_FAVOUR) {
                            convict(m, h)?;
                        }
                        if m.r16(DAYS) != 0 {
                            m.w8(STEP, 3);
                        } else {
                            if m.fix(&fixes::COURT_VITALS) {
                                restore(m);
                            }
                            put_out(m, m.r32(WORLD), 8)?;
                            end_court(m, h)?;
                        }
                    } else {
                        let w = money::wealth(m);
                        let debt = (w.wrapping_sub(m.r32(FINE)) as i32).wrapping_neg();
                        let q = (debt / 0x28).wrapping_add(1);
                        m.w16(0x19_0DCA, q as u16);
                        m.w16(DAYS, m.r16(DAYS).wrapping_add(q as u16));
                        // 7F638 with (days, debt % 40) in its registers,
                        // which it ignores: the player loses all gold and
                        // every letter of credit
                        money::lose_all(m)?;
                        if !m.fix(&fixes::SENTENCE_FAVOUR) {
                            convict(m, h)?;
                        }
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
            put_out(m, m.r32(WORLD), 8)?;
            let days = m.r16(DAYS) as i16 as i32 as u32;
            serve(m, h, days)?;
            restore(m);
            convict(m, h)?;
            m.w8(STEP, 100);
        }
        5 => {
            h.message(m, 0x1F7F, 1);
            let at = rep_at(m) - 1;
            m.w8(at, m.r8(at) | 1);
            put_out(m, m.r32(WORLD), 8)?;
            m.w8(STEP, 100);
        }
        6 => {
            h.message(m, 0x1F7C, 1);
            let at = rep_at(m) - 1;
            m.w8(at, m.r8(at) | 2);
            m.w8(STEP, 7);
        }
        7 => {
            put_out(m, m.r32(WORLD), 4)?;
            m.w8(STEP, 100);
        }
        8 => {
            let p = m.r32(PLAYER);
            // the skill's value goes where its number belongs (kept; the
            // fix PleaSkillByValue practises the skill itself, Etiquette 1
            // or Streetwise 2)
            let skill = if m.r8(PLEA) == 2 { m.r16(p + 0xA9) } else { m.r16(p + 0xA3) } as i16 as i32;
            let practised = if m.fix(&fixes::PLEA_SKILL_BY_VALUE) { if m.r8(PLEA) == 2 { 2 } else { 1 } } else { skill };
            add_skill_uses(m, practised, 1);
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
            put_out(m, m.r32(WORLD), 0xC)?;
            if m.fix(&fixes::SENTENCE_FAVOUR) {
                favour(m, h)?;
            }
            m.w8(STEP, 100);
        }
        100 => {
            // after a prison term the vitals are whole already; the other
            // ways here leave the arrest's 1 health (the fix CourtVitals)
            if m.fix(&fixes::COURT_VITALS) {
                restore(m);
            }
            end_court(m, h)?
        }
        _ => {}
    }
    Some(())
}

/// 20D09..20D33 in 20C87: inside a building ([1789FA] = 2), out of it
/// first - 876AD(region, 1, the world's word +1Bh, 0). None where that
/// faults or ends the game.
pub fn to_court(m: &mut Machine, h: &mut impl CrimeHooks) -> Option<()> {
    if m.r8(0x17_89FA) == 2 {
        let w = m.r16(m.r32(WORLD) + 0x1B) as u32;
        h.leave_building(m, m.r8(REGION) as u32, 1, w, 0)?;
    }
    if m.stopped() { None } else { Some(()) }
}

/// The arrival code's hooks for a `CrimeHooks` (the court's 876AD): its
/// unported callees by address through TimeHooks::call, the fatal box as
/// 50069, the discovery bits 1DC12 (ported, map.rs) and the new region's
/// load 1DF7F by address; leaving the region (86314) runs ported; the
/// block builders through `court_town_blocks` / `court_dungeon_block`.
pub struct CrimeEnter<'a, H: CrimeHooks>(pub &'a mut H);

impl<H: CrimeHooks> crate::archive::ArchiveHooks for CrimeEnter<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: CrimeHooks> crate::map::RegionHooks for CrimeEnter<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        crate::enter::leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.call(m, 0x1_DF7F, &[region]);
    }
}

impl<H: CrimeHooks> crate::map::MapHooks for CrimeEnter<'_, H> {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        crate::map::save_bits(m, self, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.call(m, 0xC_2D81, &[x, z])
    }
}

impl<H: CrimeHooks> crate::enter::EnterHooks for CrimeEnter<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.0.court_town_blocks(m)
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.0.court_dungeon_block(m, rec)
    }
}
