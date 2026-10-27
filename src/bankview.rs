//! The bank's 3D view of the house or ship on offer (bank.c's 6C29B,
//! drawn by both offer pages after their text): XnGine's camera straight
//! ahead at a distance the zoom keys change, the offer's block records
//! moved round their last house's (or ship's) place, the first record
//! whose model loads queued, the frame drawn, the records moved back.
//!
//! XnGine's pieces go through view.rs's routes (the view set-up, the
//! queue 1401D4, the frame 12A870); the fog through fog.rs; 8523E (the
//! model by its parts) by address, as the Engine answers it.

use crate::machine::Machine;
use crate::picture::PictureHooks;
use crate::view::{self, ViewHooks};

/// The records: a word kind (houses below 0Bh, ships 19Fh), a byte the
/// model's number, +4 the model, +24h.. the place (x, y, z), +34h the
/// time the model was drawn; 42h bytes each.
pub const RECORD: u32 = 0x42;
/// The view's distance, kept from frame to frame: 64h..7D0h.
pub const DISTANCE: u32 = 0x1A_41E0;
/// The zoom keys held: in (the distance less 8), out (more).
const ZOOM_IN: u32 = 0x14_2314;
const ZOOM_OUT: u32 = 0x14_2315;
/// XnGine's camera: pitch, heading, roll, then the eye (x, y, z).
const XN_VIEW: u32 = 0xC_23B8;
const MATRIX: u32 = 0x13_6E00;
const LIGHT_SCALE: u32 = 0x13_6911;
/// XnGine's far plane (the scale of its depth).
const FAR: u32 = 0xC_EA24;
/// The frame refused (the textures dropped and loaded again).
const REFUSED: u32 = 0x13_2F58;
/// The BIOS clock's ticks.
const CLOCK: u32 = 0x46C;

/// The run over: a fault, a stop, or the fatal box ending the game (a
/// model the archive hasn't: "Code: %d not found in arch3d.bsa").
fn done(m: &Machine) -> bool {
    m.stopped() || m.faulted() || m.exit_code.is_some()
}

/// An XnGine routine through view.rs's routes, else by address.
fn xn(m: &mut Machine, h: &mut impl ViewHooks, addr: u32, args: &[u32]) -> u32 {
    match view::route(m, h, addr, args) {
        Some(r) => r,
        None => PictureHooks::call(h, m, addr, args),
    }
}

/// 6C29B(count, records): the view. The records' centre is the last one
/// of a house's kind (below 0Bh) or a ship's (19Fh); with none the
/// original's three locals hold whatever the stack left (`stale`).
pub fn view(m: &mut Machine, h: &mut impl ViewHooks, count: u32, recs: u32, stale: (u32, u32, u32)) -> Option<()> {
    let count = count as i32;
    m.w32(FAR, 0x10_0000);
    crate::fog::fog(m, 0xFFFF_FFFF);
    m.w32(LIGHT_SCALE, 0x3F00);
    m.w32(XN_VIEW + 0xC, 0);
    m.w32(XN_VIEW + 0x10, 0xFFFF_FF9C);
    if m.r8(ZOOM_IN) != 0 {
        m.w32(DISTANCE, m.r32(DISTANCE).wrapping_sub(8));
    } else if m.r8(ZOOM_OUT) != 0 {
        m.w32(DISTANCE, m.r32(DISTANCE).wrapping_add(8));
    }
    if (m.r32(DISTANCE) as i32) < 0x64 {
        m.w32(DISTANCE, 0x64);
    } else if (m.r32(DISTANCE) as i32) > 0x7D0 {
        m.w32(DISTANCE, 0x7D0);
    }
    m.w32(XN_VIEW + 0x14, m.r32(DISTANCE).wrapping_neg());
    m.w32(XN_VIEW, 0);
    m.w32(XN_VIEW + 4, 0);
    m.w32(XN_VIEW + 8, 0);
    if m.faulted() {
        return None;
    }
    xn(m, h, 0x13_5E90, &[]);
    xn(m, h, 0x12_A4F0, &[]);
    xn(m, h, 0x13_6AB4, &[]);
    let (a, b, c) = (m.r32(XN_VIEW), m.r32(XN_VIEW + 4), m.r32(XN_VIEW + 8));
    xn(m, h, 0x13_7000, &[a, b, c, MATRIX]);
    xn(m, h, 0x13_7725, &[MATRIX, MATRIX + 0x24]);
    if done(m) {
        return None;
    }
    let mut centre = stale;
    let mut rec = recs;
    for _ in 0..count.max(0) {
        let kind = m.r16(rec) as u32;
        if kind <= 0xA || kind == 0x19F {
            centre = (m.r32(rec.wrapping_add(0x24)), m.r32(rec.wrapping_add(0x28)), m.r32(rec.wrapping_add(0x2C)));
        }
        if m.faulted() {
            return None;
        }
        rec = rec.wrapping_add(RECORD);
    }
    shift(m, count, recs, centre, u32::wrapping_sub);
    if m.faulted() {
        return None;
    }
    let mut rec = recs;
    for _ in 0..count.max(0) {
        let variant = ((m.r8(0x19_627B) as u32) << 2)
            .wrapping_add(m.r8(0x19_5E2A + m.r8(0x19_6268) as u32) as u32);
        let kind = m.r16(rec) as u32;
        let n = m.r8(rec.wrapping_add(2)) as u32;
        if m.faulted() {
            return None;
        }
        let model = PictureHooks::call(h, m, 0x8_523E, &[kind, n, variant]);
        if done(m) {
            return None;
        }
        m.w32(rec.wrapping_add(4), model);
        if m.r32(rec.wrapping_add(4)) != 0 {
            let t = (m.r32(CLOCK) & 0x7FF) << 4 & 0x7FF;
            m.w32(rec.wrapping_add(0x34), t);
            if m.faulted() {
                return None;
            }
            view::queue_model(m, rec.wrapping_add(4), 0);
            break;
        }
        if m.faulted() {
            return None;
        }
        rec = rec.wrapping_add(RECORD);
    }
    if done(m) {
        return None;
    }
    let r = xn(m, h, 0x12_A870, &[2]);
    if done(m) {
        return None;
    }
    if r != 0 || m.r8(REFUSED) != 0 {
        m.w8(REFUSED, 0);
        xn(m, h, 0x13_5E39, &[]);
        if done(m) {
            return None;
        }
    }
    shift(m, count, recs, centre, u32::wrapping_add);
    if done(m) { None } else { Some(()) }
}

/// Each record's place moved by `op` with the centre.
fn shift(m: &mut Machine, count: i32, recs: u32, centre: (u32, u32, u32), op: fn(u32, u32) -> u32) {
    let mut rec = recs;
    for _ in 0..count.max(0) {
        for (off, v) in [(0x24, centre.0), (0x28, centre.1), (0x2C, centre.2)] {
            let a = rec.wrapping_add(off);
            let x = m.r32(a);
            m.w32(a, op(x, v));
        }
        if m.faulted() {
            return;
        }
        rec = rec.wrapping_add(RECORD);
    }
}
