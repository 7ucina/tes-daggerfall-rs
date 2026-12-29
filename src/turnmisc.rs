//! Small routines the frame (1025B) and the walk call every turn, until
//! now answered by address:
//!
//! - 26476: the night's events: at most once per 1400..1700 minutes
//!   (7D6AE, for real) outside a dungeon, the scheduled call 26508 for a
//!   due time.
//! - 3FCBD: the town's people kept about the camera: one too far away is
//!   deleted (8DA91) while there are more than wanted, else stepped aside
//!   (401F1); one that did not move (3FDD2) turns.
//! - 4259C: the sheet's key (42F0F(23h)) or a forced opening: the
//!   message 16h and the sheet (3C4DE).
//! - 44E89: the answer a pick popup gave ([199728] waiting): CAE1C.
//! - 4BAE2: the guild halls (kind 0Eh) under the area's world, each one
//!   noted (29958).
//! - 5DA1D: a click at the bottom of the screen: the interface's own
//!   buttons (5D2DE), the arrow's save (8059B); 1 where it took the click.
//! - 6A54B: the heap checked (a debug switch [187CAD]).
//! - 7EED8: XnGine's mouse read (7EF86(5301h)) when the mouse is on.
//! - 685EC: a frame of the haggling screen (mode 0Dh, which only the
//!   uncalled 684E9 sets): the offer settled (686DA), taken back (68731)
//!   or the next asked (68845).
//!
//! Everything they reach goes to `BuildingHooks::call` by address.

use crate::building::BuildingHooks;
use crate::machine::Machine;

const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const NOW: u32 = 0x19_5BF4;
const CAMERA: u32 = 0x19_5AA4;

/// 26476: outside a dungeon ([1789FA] 3), once the next time [19599C]
/// is not past the minutes (unsigned): the next set 1400..1700 minutes on
/// (7D6AE(578h, 6A4h)); then 62 times over the same slot (the block at
/// [195A04] +47h, its +8 dword) 26508 for a time set and past. The slots
/// are the banks' accounts (bank.rs), one a region: the collectors of a
/// loan overdue, but the original never leaves the first region's
/// (`LoanCollectors` does).
pub fn night_events(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(0x17_89FA) == 3 || m.r32(0x19_599C) > m.r32(NOW) {
        return;
    }
    let n = crate::random::range(m, 0x578, 0x6A4).unwrap_or(0) as u32;
    m.w32(0x19_599C, m.r32(NOW).wrapping_add(n));
    let mut slot = m.r32(0x19_5A04).wrapping_add(0x47);
    let step = if m.fix(&crate::fixes::LOAN_COLLECTORS) { 0xD } else { 0 };
    for _ in 0..0x3E {
        let t = m.r32(slot.wrapping_add(8));
        if m.faulted() {
            return;
        }
        if t != 0 && t < m.r32(NOW) {
            h.call(m, 0x2_6508, &[t]);
        }
        slot = slot.wrapping_add(step);
    }
}

/// 3FCBD: with people about ([1996F4] of them at 199670..), [1996EC]
/// cleared; each person (signed count) its distance from the camera
/// (C7FD9). Past the range [1996F0] (signed): with more people than
/// wanted ([1996E8]) deleted (8DA91) and its slot cleared; else it steps
/// aside (401F1). One that did not move (3FDD2(person, distance) 0) faces
/// on: +1Bh word's low 7 bits 5, and its high bits 18Fh moved by 10.
pub fn people_about(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r32(0x19_96F4) == 0 {
        return;
    }
    m.w32(0x19_96EC, 0);
    let mut i = 0i32;
    while i < m.r32(0x19_96F4) as i32 {
        let at = 0x19_9670u32.wrapping_add((i as u32) << 2);
        let o = m.r32(at);
        if m.faulted() {
            return;
        }
        if o != 0 {
            let cam = m.r32(CAMERA);
            let args = [m.r32(o + 7), m.r32(o + 0xF), m.r32(cam + 7), m.r32(cam + 0xF)];
            if m.faulted() {
                return;
            }
            let d = h.call(m, 0xC_7FD9, &args);
            let mut gone = false;
            if d as i32 > m.r32(0x19_96F0) as i32 {
                if m.r32(0x19_96F4) as i32 > m.r32(0x19_96E8) as i32 {
                    h.call(m, 0x8_DA91, &[o]);
                    m.w32(at, 0);
                    gone = true;
                } else {
                    h.call(m, 0x4_01F1, &[o]);
                }
            }
            if !gone && h.call(m, 0x3_FDD2, &[o, d]) == 0 {
                let w = (m.r16(o + 0x1B) & 0xFF80).wrapping_add(5);
                m.w16(o + 0x1B, w);
                if (m.r16(o + 0x1B) as u32) >> 7 == 0x18F {
                    m.w16(o + 0x1B, m.r16(o + 0x1B).wrapping_add(10));
                }
            }
            if m.faulted() {
                return;
            }
        }
        i += 1;
    }
}

/// 4259C(force): forced (its low word), or no screen up and the sheet's
/// key held (42F0F(23h)): [12B508] 92h, the message 16h (3F09F(16h, 1))
/// and the sheet (3C4DE).
pub fn sheet_key(m: &mut Machine, h: &mut impl BuildingHooks, force: u32) {
    if force as u16 == 0 && (m.r8(MODE) != 0 || h.call(m, 0x4_2F0F, &[0x23]) == 0) {
        return;
    }
    m.w8(0x12_B508, 0x92);
    h.call(m, 0x3_F09F, &[0x16, 1]);
    h.call(m, 0x3_C4DE, &[]);
}

/// 44E89: a pick popup waiting ([199728]) with the mouse's bit 4 of
/// [1940D4]: its answer (392AD); a row picked (not negative) ends the
/// wait and the screen ([196274], [196272]) and goes to CAE1C.
pub fn pick_answered(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(0x19_9728) == 0 || m.r8(0x19_40D4) & 4 == 0 {
        return;
    }
    let v = h.call(m, 0x3_92AD, &[]);
    if (v as i32) > -1 {
        m.w8(0x19_9728, 0);
        m.w8(MODE, 0);
        m.w8(SHOWN, 0);
        h.call(m, 0xC_AE1C, &[v]);
    }
}

/// 4BAE2: unless [1962A9], each guild hall (kind 0Eh) among the area's
/// world's children ([195A00] +3Fh, linked by +37h, the next read first):
/// [195D00] the hall, [199780] its block (+47h), [19976C] the first block
/// where none yet, then 29958(block).
pub fn guild_halls(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(0x19_62A9) != 0 {
        return;
    }
    let mut o = m.r32(m.r32(0x19_5A00).wrapping_add(0x3F));
    while o != 0 && !m.faulted() {
        let next = m.r32(o.wrapping_add(0x37));
        if m.r8(o) == 0xE {
            m.w32(0x19_5D00, o);
            m.w32(0x19_9780, o.wrapping_add(0x47));
            if m.r32(0x19_976C) == 0 {
                m.w32(0x19_976C, m.r32(0x19_9780));
            }
            let b = m.r32(0x19_9780);
            h.call(m, 0x2_9958, &[b]);
        }
        if m.faulted() {
            return;
        }
        o = next;
    }
}

/// 5DA1D: the cursor at row 9Ah or below (signed), no screen shown and
/// the interface not hidden (word at [195BF8] bit 0): a button pressed
/// (5D2DE(0)) or let go (5D2DE(1)) - [12AC00] against last frame's
/// [196279], bits 0..1 - then, the mouse-look off ([195E7A] 0, or 1 with
/// [195E7F]), the arrow's save (8059B): 1 where no arrow is up ([1A5B32]
/// -1), else 0.
pub fn bottom_click(m: &mut Machine, h: &mut impl BuildingHooks) -> u32 {
    if (m.r16(0x12_AC06) as i16 as i32) < 0x9A || m.r8(SHOWN) != 0 || m.r16(m.r32(0x19_5BF8)) & 1 != 0 {
        return 0;
    }
    if m.r8(0x12_AC00) & 3 != 0 && m.r8(0x19_6279) & 3 == 0 {
        h.call(m, 0x5_D2DE, &[0]);
    }
    if m.r8(0x12_AC00) & 3 == 0 && m.r8(0x19_6279) & 3 != 0 {
        h.call(m, 0x5_D2DE, &[1]);
    }
    let look = m.r8(0x19_5E7A);
    if look != 0 && (look != 1 || m.r8(0x19_5E7F) == 0) {
        return 0;
    }
    h.call(m, 0x8_059B, &[]);
    (m.r16(0x1A_5B32) as i16 == -1) as u32
}

/// Where 6A54B's heap-walk entry (its local at [ebp-2Ch]) lives in the
/// port: a stand-in for its stack, next to sprintf_args's.
pub const WALK_ENTRY: u32 = crate::printf::SCRATCH_VA + 0x400;

/// 6A54B(site): with the heap check on ([187CAD]), a report (A0ED9 with
/// jmem.c's name 175AD4 and line 15Dh),
/// the heap walked (A2A2B, then A2A76 on the entry - pointer and selector
/// cleared first - until it answers); a bad heap (2, 3 or 5) is fatal
/// (50069 "Invalid memory heap"). The original spins on an answer of 0;
/// past 1M answers the port stops there, a bound.
pub fn heap_check(m: &mut Machine, h: &mut impl BuildingHooks, _site: u32) {
    if m.r32(0x18_7CAD) == 0 {
        return;
    }
    h.call(m, 0xA_0ED9, &[0x15D, 0x17_5AD4]);
    h.call(m, 0xA_2A2B, &[]);
    m.w16(WALK_ENTRY + 4, 0);
    m.w32(WALK_ENTRY, 0);
    let mut r = 0;
    let mut n = 0;
    while r == 0 {
        if n == 1_000_000 {
            m.bound_stop();
            return;
        }
        r = h.call(m, 0xA_2A76, &[WALK_ENTRY]);
        n += 1;
    }
    if matches!(r, 2 | 3 | 5) {
        h.call(m, 0x5_0069, &[0x17_5C18]);
    }
}

/// 7EED8: with the mouse on ([196281]), its 0Ch-byte request zeroed
/// (support.c's checked memset A0040(local, 0, 0Ch, file, line 414h, 4):
/// the local left out of the arguments) and XnGine's mouse read
/// (7EF86(5301h, 0)).
pub fn mouse_poll(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(0x19_6281) != 0 {
        h.call(m, 0xA_0040, &[0, 0xC, 0x17_6A10]);
        h.call(m, 0x7_EF86, &[0x5301, 0]);
    }
}

/// x87's FISTP of a value chopped (A167C): out of range 80000000h.
fn chop(v: f64) -> u32 {
    let t = v.trunc();
    if (-2147483648.0..2147483648.0).contains(&t) { t as i32 as u32 } else { 0x8000_0000 }
}

/// 685EC: in haggling (mode or [19626F] 0Dh): [12B508] 92h; no offer up
/// ([190D63] 0): the button pressed ([196271]) 1 settles at the price
/// (the double at [1A3AB4] chopped, 686DA), 2 at none (686DA(0)), 3
/// shows the offer ([190D63] 1, 687C5); with an offer up in mode 0Dh its
/// answer (68845([195B8C])): -1 none (686DA(0)), 0 taken back ([190D63]
/// 0, 68731), else settled at it.
pub fn haggle(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(MODE) != 0xD && m.r8(0x19_626F) != 0xD {
        return;
    }
    m.w8(0x12_B508, 0x92);
    if m.r8(0x19_0D63) == 0 {
        match m.r8(0x19_6271) {
            1 => {
                let bits = m.r32(0x1A_3AB4) as u64 | (m.r32(0x1A_3AB8) as u64) << 32;
                let v = chop(f64::from_bits(bits));
                h.call(m, 0x6_86DA, &[v]);
            }
            2 => {
                h.call(m, 0x6_86DA, &[0]);
            }
            3 => {
                m.w8(0x19_0D63, 1);
                h.call(m, 0x6_87C5, &[]);
            }
            _ => {}
        }
    } else if m.r8(MODE) == 0xD {
        let a = m.r32(0x19_5B8C);
        match h.call(m, 0x6_8845, &[a]) {
            0xFFFF_FFFF => {
                h.call(m, 0x6_86DA, &[0]);
            }
            0 => {
                m.w8(0x19_0D63, 0);
                h.call(m, 0x6_8731, &[]);
            }
            v => {
                h.call(m, 0x6_86DA, &[v]);
            }
        }
    }
}
