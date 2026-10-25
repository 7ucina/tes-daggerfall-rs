//! links.c's per-frame motion: 64708 runs every moving link (the list at
//! links::ACTIVE) once a frame, 6480F moves one link record by its kind,
//! and the small links.c helpers it calls: 6530C (a text record shown a
//! line at a time), 65398 (a riddle's answer checked), 6546F (a spell
//! effect put on the player), 65864 (a spell record by its id).
//!
//! State and 3D: everything here is game state - a moving record's
//! timing (+19h start tick, +11h speed, +05 duration), its direction and
//! done flags (+0Ch), the object's position (+07/+0B/+0F dwords) or angle
//! (+01/+03/+05 words), the movement it reports (+1Dh, three words, read
//! by 657B2), the locks and groups ([1A3A80]/[1A3A81], +0Bh, +04 high
//! nibble), the trap timer [195798] and the player's figures it touches.
//! Collision is not done here at all (the movement words are left for the
//! collision code to read). Presentation and the game systems the kinds
//! trigger go through `LinkHooks::call` (see its doc): sound, messages,
//! the riddle's screen and typed answer, the camera move, a door started,
//! damage, diseases, spells cast or applied, text records loaded.

use crate::cstring::{memcpy_at, stricmp, strlen};
use crate::links::{ACTIVE, ACTIVE_COUNT, SIZE, set_direction};
use crate::machine::Machine;
use crate::object::{create_child, delete_tree};
use crate::random::range;

const LINKS_C: u32 = 0x17_5962;
/// The BIOS tick count.
const TICKS: u32 = 0x46C;
/// The lock bits a moving link sets for the others ([1A3A81] the mask
/// kept, [1A3A80] the bits set).
const LOCK_MASK: u32 = 0x1A_3A81;
const LOCK_SET: u32 = 0x1A_3A80;
/// The traps' shared countdown, and the frame's ticks taken from it.
const TRAP_TIMER: u32 = 0x19_5798;
const FRAME_TICKS: u32 = 0x19_5AB0;
const FRAME_COUNT: u32 = 0x19_59AC;
const PLAYER: u32 = 0x19_5AA0;
const PLAYER_REC: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
const TEXT_BUF: u32 = 0x19_5C44;
const ANSWERS: u32 = 0x19_0FE4;
const WORK: u32 = 0x14_7954;
const SCREEN: u32 = 0x14_3550;
const SPELLS: u32 = 0x19_5B04;
const EFFECTS_ROOT: u32 = 0x19_5AC4;
/// The trap's spell: a record built at 1957CD..19622A for 5AAE4.
const TRAP_LEVEL: u32 = 0x19_57CD;
const TRAP_SPELL: u32 = 0x19_621B;

/// The callees reached by address, with their arguments in register
/// order (EAX, EDX, EBX, ECX, then the stack); the answer is EAX:
/// 69938(sound, obj, 6Eh) a sound at an object; 3F09F(id, 1) a message;
/// 5AAE4(caster, target, id) a spell cast; 65864's record is found here;
/// 4A82A(id, buffer) a text record loaded; 7CBA1(text) a line shown (its
/// answer a pointer: the riddle's input line); 142790(), 8C566(line, 10h),
/// 8C5C9() (nonzero: typed), 7CC66(), CDD81(1) the riddle's typing loop;
/// 4A6B5(id, 0, 0) the riddle's answers expanded into 190FE4; 8DEB4(cam,
/// x, y, z, a1, a2, a3) the camera moved; 99922(door, closing) a door
/// started (nonzero: it moves); 2E914(target, amount, 0) damage;
/// 65A8C(target, kind, 0) and 65937(target, 0, which, 0) diseases;
/// 89035(obj, 0, player) a spell effect applied.
pub trait LinkHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// A hook call unless the original has already faulted (it stops there).
fn call(m: &mut Machine, h: &mut impl LinkHooks, addr: u32, args: &[u32]) -> Option<u32> {
    if m.faulted() {
        return None;
    }
    Some(h.call(m, addr, args))
}

fn sx16(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// 64708: each moving link (the records from each pointer in the moving
/// list, +0Ah + 1 of them) moved one frame by 6480F; a record that asks
/// to stop the link (+0Ch bit 10h: a wrong riddle answer) clears that bit
/// and stops the rest. A link none of whose records moved (all done)
/// leaves the list: the later pointers copied down over it (A1023) and
/// the count less one. None where the original faults or the game ends.
pub fn frame(m: &mut Machine, h: &mut impl LinkHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl LinkHooks) -> Option<()> {
    let mut i: i32 = 0;
    while i < m.r32(ACTIVE_COUNT) as i32 {
        let mut rec = m.r32(ACTIVE.wrapping_add((i as u32).wrapping_shl(2)));
        let n = m.r8(rec.wrapping_add(0xA)) as u32 + 1;
        let mut moved = 0u32;
        for _ in 0..n {
            moved = moved.wrapping_add(step_body(m, h, rec)?);
            if m.r8(rec.wrapping_add(0xC)) & 0x10 != 0 {
                moved = 0;
                m.w8(rec.wrapping_add(0xC), m.r8(rec.wrapping_add(0xC)) & 0xEF);
                break;
            }
            rec = rec.wrapping_add(SIZE);
        }
        if m.faulted() {
            return None;
        }
        if moved == 0 {
            let count = m.r32(ACTIVE_COUNT) as i32;
            if count.wrapping_sub(1) > i {
                let at = ACTIVE.wrapping_add((i as u32).wrapping_shl(2));
                let len = (count.wrapping_sub(i) as u32).wrapping_shl(2).wrapping_sub(4);
                memcpy_at(m, at, at.wrapping_add(4), len, LINKS_C, 0xBB, 4);
            }
            m.w32(ACTIVE_COUNT, m.r32(ACTIVE_COUNT).wrapping_sub(1));
            i = i.wrapping_sub(1);
        }
        i = i.wrapping_add(1);
    }
    Some(())
}

/// 6480F: link record `rec` moved one frame; 1 if it did anything, 0 when
/// it is done (+0Ch bit 0) or is a door kind (12h/14h) with +04 bit 8
/// that is going back (+0Ch bit 2). Its movement words (+1Dh..) start at
/// 0; once its time (+05, signed) has passed since its start (+19h) it is
/// marked done, its start moved on by the time, its direction (+0Ch bit
/// 2) turned round and given to the records of its object (65748). Its
/// sound (+03, at its object) plays once (+0Ch bit 4); its object (unless
/// a kind-20h one) is stamped with the frame number (+2Bh). Then by kind:
/// - 1 (81h when the lock nibbles of +0Bh, after the moving locks, agree):
///   slide - the object's x, y or z (by the axis +04: 1/2, 3/4, 5/6, the
///   even ones backwards) is the start (+0Dh) +/- the time gone times the
///   speed (+11h, 16.16), the change noted in +1Dh/+1Fh/+21h; the
///   object's mount (via +33h, its parent's +3Fh, that one's +33h) takes
///   the new position (A1023, 0Ch bytes);
/// - 8 (82h likewise): turn - the angle word (+01/+03/+05) is the start
///   +/- the time times the speed, kept to 11 bits;
/// - 9: a trap's spell (every 1000 ticks of [195798]): the player's level
///   and 35 fifties into the trap's record at 1957CD.., the object's
///   place (y less 28h) into 196222.., then the spell +03 (65864) cast by
///   the player on itself, or by the trap's record when its +7 is set;
/// - 0Bh: message 2198h + sound; 0Ch: a riddle - the screen kept (A1023
///   from A0000h), [1940DA] bit 0 while the question (6530C(1518h+snd))
///   is shown and an answer typed (8C566 .. 8C5C9), then a wrong answer
///   (65398(1618h+snd)) sets +0Ch bit 10h;
/// - 0Eh: the camera moved to the next record's object (keeping its
///   angles); 0Fh: the object's +17h word set to +04;
/// - 10h..14h: a door: 10h starts it opening if +15h bit 40h (then +16h
///   bit 0 set), 11h sets +15h bit 40h, 12h starts it (then +15h |=
///   140h), 13h/14h start it closing if +15h bit 100h (then +16h bit 0
///   cleared), 14h also clears +15h bit 40h;
/// - 15h: damage every 1000 ticks, (+03..+04) times the level (or the
///   level for 0); 16h..19h: an effect (6546F of 3, 0, 1, 2 with +04);
/// - 1Ah: a werebeast or vampire curse (65A8C, 80h..8Bh), 1Bh: a disease
///   (65937, 0..10h), both every 1000 ticks;
/// - 1Ch: the player's +8Dh word less +04 (or 1); 1Eh: the sound again;
///   1Fh: [1952EC + +04] = 1; 63h: in a dungeon ([196276] 1) text 1E14h
///   + sound shown, elsewhere [19628C] = +04;
/// - 0Ah, 0Dh, 1Dh and the rest: nothing more.
///
/// Lastly a group in +04's high nibble locks the others: [1A3A81] its
/// complement, [1A3A80] the group (0 going back). None where the
/// original faults or the game ends.
pub fn step(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<u32> {
    m.guard(|m| step_body(m, h, rec)).flatten()
}

fn step_body(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<u32> {
    let flags = |m: &Machine| m.r8(rec.wrapping_add(0xC));
    if flags(m) & 1 != 0 {
        return Some(0);
    }
    let kind = m.r8(rec.wrapping_add(9));
    if (kind == 0x12 || kind == 0x14) && m.r8(rec.wrapping_add(4)) & 8 != 0 && flags(m) & 2 != 0 {
        return Some(0);
    }
    m.w16(rec.wrapping_add(0x21), 0);
    m.w16(rec.wrapping_add(0x1F), 0);
    m.w16(rec.wrapping_add(0x1D), 0);
    let time = sx16(m.r16(rec.wrapping_add(5)));
    if m.r32(TICKS).wrapping_sub(m.r32(rec.wrapping_add(0x19))) > time {
        m.w8(rec.wrapping_add(0xC), flags(m) | 1);
        m.w32(rec.wrapping_add(0x19), m.r32(TICKS).wrapping_sub(time));
        m.w8(rec.wrapping_add(0xC), flags(m) ^ 2);
        set_direction(m, sx16(m.r16(rec)), flags(m) as u32)?;
    }
    let obj = m.r32(rec.wrapping_add(0x23));
    if flags(m) & 4 == 0 {
        let snd = m.r8(rec.wrapping_add(3)) as u32;
        if snd != 0 && obj != 0 {
            call(m, h, 0x6_9938, &[snd, obj, 0x6E])?;
        }
        m.w8(rec.wrapping_add(0xC), flags(m) | 4);
    }
    let obj = m.r32(rec.wrapping_add(0x23));
    if obj != 0 && m.r8(obj) != 0x20 {
        m.w32(obj.wrapping_add(0x2B), m.r32(FRAME_COUNT));
    }
    let snd = |m: &Machine| m.r8(rec.wrapping_add(3)) as u32;
    let arg = |m: &Machine| m.r8(rec.wrapping_add(4)) as u32;
    let obj = |m: &Machine| m.r32(rec.wrapping_add(0x23));
    match m.r8(rec.wrapping_add(9)) {
        0x81 if locked(m, rec) => {}
        0x81 | 1 => slide(m, rec),
        0x82 if locked(m, rec) => {}
        0x82 | 8 => turn(m, rec),
        9 => {
            if trap_ready(m) {
                let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81));
                m.w8(TRAP_LEVEL, lvl);
                for k in 0..0x23u32 {
                    m.w16(0x19_57E9 + 6 * k, 0x32);
                }
                let o = obj(m);
                m.w32(0x19_6222, m.r32(o.wrapping_add(7)));
                m.w32(0x19_6226, m.r32(o.wrapping_add(0xB)).wrapping_sub(0x28));
                m.w32(0x19_622A, m.r32(o.wrapping_add(0xF)));
                let id = snd(m);
                let s = spell_of(m, id)?;
                let player = m.r32(PLAYER);
                let caster = if m.r8(s.wrapping_add(7)) == 0 { player } else { TRAP_SPELL };
                call(m, h, 0x5_AAE4, &[caster, player, id])?;
            }
        }
        0xB => {
            call(m, h, 0x3_F09F, &[snd(m) + 0x2198, 1])?;
        }
        0xC => riddle(m, h, rec)?,
        0xE => {
            let next = m.r32(rec.wrapping_add(SIZE + 0x23));
            let cam = m.r32(CAMERA);
            let args = [
                cam,
                m.r32(next.wrapping_add(7)),
                m.r32(next.wrapping_add(0xB)),
                m.r32(next.wrapping_add(0xF)),
                sx16(m.r16(cam.wrapping_add(1))),
                sx16(m.r16(cam.wrapping_add(3))),
                sx16(m.r16(cam.wrapping_add(5))),
            ];
            call(m, h, 0x8_DEB4, &args)?;
        }
        0xF => {
            let a = arg(m) as u16;
            m.w16(obj(m).wrapping_add(0x17), a);
        }
        0x10 => {
            let o = obj(m);
            if m.r16(o.wrapping_add(0x15)) & 0x40 != 0 && call(m, h, 0x9_9922, &[o, 0])? != 0 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) | 1);
            }
        }
        0x11 => {
            let o = obj(m);
            m.w8(o.wrapping_add(0x15), m.r8(o.wrapping_add(0x15)) | 0x40);
        }
        0x12 => {
            let o = obj(m);
            if call(m, h, 0x9_9922, &[o, 0])? != 0 {
                let o = obj(m);
                m.w16(o.wrapping_add(0x15), m.r16(o.wrapping_add(0x15)) | 0x140);
            }
        }
        k @ (0x13 | 0x14) => {
            let o = obj(m);
            if m.r16(o.wrapping_add(0x15)) & 0x100 != 0 && call(m, h, 0x9_9922, &[o, 1])? != 0 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) & 0xFE);
            }
            if k == 0x14 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x15), m.r8(o.wrapping_add(0x15)) & 0xBF);
            }
        }
        0x15 => {
            if trap_ready(m) {
                let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
                let mut d = (range(m, snd(m) as i32, arg(m) as i32)? as u32).wrapping_mul(lvl);
                if d == 0 {
                    d = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
                }
                let player = m.r32(PLAYER);
                call(m, h, 0x2_E914, &[player, d, 0])?;
            }
        }
        0x16 => effect(m, h, 3, arg(m))?,
        0x17 => effect(m, h, 0, arg(m))?,
        0x18 => effect(m, h, 1, arg(m))?,
        0x19 => effect(m, h, 2, arg(m))?,
        0x1A => {
            if trap_ready(m) {
                let k = range(m, 0, 0xB)? as u32;
                let player = m.r32(PLAYER);
                call(m, h, 0x6_5A8C, &[player, k.wrapping_add(0x80), 0])?;
            }
        }
        0x1B => {
            if trap_ready(m) {
                let k = range(m, 0, 0x10)? as u32;
                let player = m.r32(PLAYER);
                call(m, h, 0x6_5937, &[player, 0, k, 0])?;
            }
        }
        0x1C => {
            let at = m.r32(PLAYER_REC).wrapping_add(0x8D);
            let by = if arg(m) != 0 { arg(m) as u16 } else { 1 };
            m.w16(at, m.r16(at).wrapping_sub(by));
        }
        0x1E => {
            let s = snd(m);
            if s != 0 {
                let o = obj(m);
                call(m, h, 0x6_9938, &[s, o, 0x6E])?;
            }
        }
        0x1F => {
            let a = arg(m);
            m.w8(0x19_52EC + a, 1);
        }
        0x63 => {
            if m.r8(0x19_6276) == 1 {
                let s = snd(m);
                if s != 0 {
                    show(m, h, s + 0x1E14)?;
                }
            } else {
                let a = arg(m) as u8;
                m.w8(0x19_628C, a);
            }
        }
        _ => {}
    }
    if m.faulted() {
        return None;
    }
    let group = arg(m) >> 4;
    if group != 0 {
        m.w8(LOCK_MASK, !(group as u8));
        let set = if flags(m) & 2 != 0 { 0 } else { group as u8 };
        m.w8(LOCK_SET, set);
    }
    Some(1)
}

/// The lock test of kinds 81h/82h: +0Bh keeps the moving locks' mask
/// ([1A3A81], high nibble always) and takes their bits ([1A3A80]); the
/// link waits (true) unless its two nibbles then agree.
fn locked(m: &mut Machine, rec: u32) -> bool {
    let at = rec.wrapping_add(0xB);
    m.w8(at, m.r8(at) & (m.r8(LOCK_MASK) | 0xF0));
    m.w8(at, m.r8(at) | m.r8(LOCK_SET));
    let b = m.r8(at);
    b & 0xF != b >> 4
}

/// The time gone since the start times the speed, 16.16.
fn travelled(m: &Machine, rec: u32) -> u32 {
    let gone = m.r32(TICKS).wrapping_sub(m.r32(rec.wrapping_add(0x19)));
    (gone.wrapping_mul(m.r32(rec.wrapping_add(0x11))) as i32 >> 16) as u32
}

fn slide(m: &mut Machine, rec: u32) {
    let v = travelled(m, rec);
    let axis = m.r8(rec.wrapping_add(4)).wrapping_sub(1);
    if axis <= 5 {
        let start = m.r32(rec.wrapping_add(0xD));
        let pos = if axis & 1 == 0 { v.wrapping_add(start) } else { start.wrapping_sub(v) };
        let (off, moved) = match axis >> 1 {
            0 => (7, 0x1D),
            1 => (0xB, 0x1F),
            _ => (0xF, 0x21),
        };
        let o = m.r32(rec.wrapping_add(0x23));
        let was = m.r16(o.wrapping_add(off)) as u32;
        m.w16(rec.wrapping_add(moved), pos.wrapping_sub(was) as u16);
        let o = m.r32(rec.wrapping_add(0x23));
        m.w32(o.wrapping_add(off), pos);
    }
    let o = m.r32(rec.wrapping_add(0x23));
    if o != 0 && m.r32(o.wrapping_add(0x33)) != 0 {
        let p = m.r32(m.r32(o.wrapping_add(0x33)).wrapping_add(0x3F));
        if p != 0 && m.r32(p.wrapping_add(0x33)) != 0 {
            let dst = m.r32(p.wrapping_add(0x33)).wrapping_add(7);
            let src = m.r32(rec.wrapping_add(0x23)).wrapping_add(7);
            memcpy_at(m, dst, src, 0xC, LINKS_C, 0x108, 4);
        }
    }
}

fn turn(m: &mut Machine, rec: u32) {
    let v = travelled(m, rec);
    let axis = (m.r8(rec.wrapping_add(4)) as u32).wrapping_sub(1);
    if axis > 5 {
        return;
    }
    let start = m.r16(rec.wrapping_add(0xD));
    let a = if axis & 1 == 0 { (v as u16).wrapping_add(start) } else { start.wrapping_sub(v as u16) } & 0x7FF;
    let o = m.r32(rec.wrapping_add(0x23));
    m.w16(o.wrapping_add(1 + 2 * (axis >> 1)), a);
}

/// The traps' countdown: the frame's ticks taken off; when it runs out it
/// starts again at 1000 and the trap acts (true).
fn trap_ready(m: &mut Machine) -> bool {
    m.w32(TRAP_TIMER, m.r32(TRAP_TIMER).wrapping_sub(m.r32(FRAME_TICKS)));
    if m.r32(TRAP_TIMER) as i32 > 0 {
        return false;
    }
    m.w32(TRAP_TIMER, 1000);
    true
}

fn riddle(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<()> {
    let work = m.r32(WORK);
    memcpy_at(m, work, 0xA_0000, 0xFA00, LINKS_C, 0x13B, 4);
    m.w8(0x19_40DA, m.r8(0x19_40DA) | 1);
    let s = m.r8(rec.wrapping_add(3)) as u32;
    show(m, h, s + 0x1518)?;
    let line = call(m, h, 0x7_CBA1, &[0x17_596A])?;
    m.w8(line.wrapping_add(3), 0);
    call(m, h, 0x14_2790, &[])?;
    call(m, h, 0x8_C566, &[line.wrapping_add(2), 0x10])?;
    while call(m, h, 0x8_C5C9, &[])? == 0 {
        let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
        memcpy_at(m, screen, work, 0xFA00, LINKS_C, 0x144, 4);
        call(m, h, 0x7_CC66, &[])?;
        call(m, h, 0xC_DD81, &[1])?;
    }
    m.w8(0x19_40DA, m.r8(0x19_40DA) & 0xFE);
    let s = m.r8(rec.wrapping_add(3)) as u32;
    if answer(m, h, s + 0x1618, line.wrapping_add(2))? == 0 {
        m.w8(rec.wrapping_add(0xC), m.r8(rec.wrapping_add(0xC)) | 0x10);
    }
    Some(())
}

/// 6530C: text record `id` loaded into [195C44] (4A82A) and shown a line
/// at a time (7CBA1): each line ends at a zero, FCh or FDh, which is made
/// zero. Kept: after the last line the next is looked for past its zero,
/// so whatever follows in the buffer is shown too, up to an empty line.
pub fn show(m: &mut Machine, h: &mut impl LinkHooks, id: u32) -> Option<()> {
    let buf = m.r32(TEXT_BUF);
    call(m, h, 0x4_A82A, &[id, buf])?;
    let mut p = m.r32(TEXT_BUF);
    while m.r8(p) != 0 && !m.faulted() {
        let mut q = p;
        while !matches!(m.r8(q), 0 | 0xFC | 0xFD) {
            q = q.wrapping_add(1);
        }
        m.w8(q, 0);
        call(m, h, 0x7_CBA1, &[p])?;
        p = q.wrapping_add(1);
    }
    if m.faulted() { None } else { Some(()) }
}

/// 65398: is `s` one of riddle `id`'s answers? The record expanded into
/// 190FE4 (4A6B5), its commas and quotes from the second byte on made
/// zeros (and a zero put after the end), then each piece from the second
/// byte compared without case (A0E3B): 1 on a match, else 0.
pub fn answer(m: &mut Machine, h: &mut impl LinkHooks, id: u32, s: u32) -> Option<u32> {
    call(m, h, 0x4_A6B5, &[id, 0, 0])?;
    let len = strlen(m, ANSWERS) as i32;
    let mut k: i32 = 1;
    while k < len {
        let at = ANSWERS.wrapping_add(k as u32);
        if matches!(m.r8(at), b',' | b'"') {
            m.w8(at, 0);
        }
        k += 1;
    }
    m.w8(ANSWERS.wrapping_add(1).wrapping_add(k as u32), 0);
    let mut k: u32 = 1;
    while m.r8(ANSWERS.wrapping_add(k)) != 0 && !m.faulted() {
        let at = ANSWERS.wrapping_add(k);
        if stricmp(m, at, s) == 0 {
            return Some(1);
        }
        k = k.wrapping_add(strlen(m, at).wrapping_add(1));
    }
    if m.faulted() { None } else { Some(0) }
}

/// 65864: the first spell record (59h bytes from [195B04]) in use (+2Fh)
/// whose +49h is `id`. With none it runs on through memory to a fault.
pub fn spell_of(m: &mut Machine, id: u32) -> Option<u32> {
    let mut k: u32 = 0;
    loop {
        let rec = k.wrapping_mul(0x59).wrapping_add(m.r32(SPELLS));
        if m.r8(rec.wrapping_add(0x2F)) != 0 && m.r8(rec.wrapping_add(0x49)) as u32 == id {
            return Some(rec);
        }
        if m.faulted() {
            return None;
        }
        k = k.wrapping_add(1);
    }
}

/// 6546F: an effect of kind `kind` and strength `strength` times the
/// player's level put on the player: a new 59h-byte object under
/// [195AC4] (8DCE3), its +47h block's +50h word the strength, +1 zero,
/// +6 the kind, applied (89035) and deleted again (8DA91).
pub fn effect(m: &mut Machine, h: &mut impl LinkHooks, kind: u32, strength: u32) -> Option<()> {
    let o = create_child(m, m.r32(EFFECTS_ROOT), 0, 0x59)?;
    let e = o.wrapping_add(0x47);
    let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
    m.w16(e.wrapping_add(0x50), strength.wrapping_mul(lvl) as u16);
    m.w8(e.wrapping_add(1), 0);
    m.w8(e.wrapping_add(6), kind as u8);
    let player = m.r32(PLAYER);
    call(m, h, 0x8_9035, &[o, 0, player])?;
    delete_tree(m, o)?;
    Some(())
}
