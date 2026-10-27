//! The town map (automap.c): the screen 27A10 the automap key opens
//! outdoors in a town, its frame 27E4F (the town's map scaled up, the
//! notes, the player blinking), the pan 2814E, a click 28547 (a note
//! added, edited, picked or moved), the notes' helpers (2830F, 2839E,
//! 283FD, 28210, the labels 286F6) and 28940, the old map files pruned.
//!
//! The notes are the at%05d.atf file of the world root's id kind under the
//! hard-disk root, held in the 50000-byte buffer [195C44]: a clock dword,
//! then per note its x and y words and its name (keep.rs's 281AF/284DA/
//! 2829B). The buttons are the automap's (17A0BC: the four pans, the exit
//! and a click), run through automap.rs's handlers, which outdoors reach
//! the pan and the click here by address.

use crate::automap::{self, AutomapHooks};
use crate::cstring::{memcpy_at, memset_at, strcpy_at, strlen};
use crate::machine::Machine;

const AREA: u32 = 0x17_89FA;
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
/// The town's location record: +20h its width, +21h its height in blocks
/// (64 of the map's cells each), +22h its kind.
const LOCATION: u32 = 0x19_5BDC;
const SCREEN: u32 = 0x14_3550;
const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const LAST_MOUSE: u32 = 0x19_6279;
const ESCAPE: u32 = 0x14_2309;
const COLOUR: u32 = 0x12_B508;
/// The pictures: the background (a whole screen) and the town's panel.
const BACKGROUND: u32 = 0x19_0DE4;
const PANEL: u32 = 0x19_6D9C;
/// The map's top-left cell shown (x, y), the pan's offsets (y, x) and the
/// note picked (1-based, 0 none).
const LEFT: u32 = 0x19_6D88;
const TOP: u32 = 0x19_6D8C;
const PAN_Y: u32 = 0x19_6D90;
const PAN_X: u32 = 0x19_6D98;
const PICKED: u32 = 0x19_6D94;
/// The town's map: a byte per cell, its width the location's x 64.
const CELLS: u32 = 0x19_6DA4;
/// The cells' colours.
const COLOURS: u32 = 0x17_A103;
/// The notes buffer and the file name (and the edited note's text).
const NOTES: u32 = 0x19_5C44;
const NAME: u32 = 0x19_03A4;
const NOTE_X: u32 = 0x19_0D68;
const NOTE_Y: u32 = 0x19_0D6A;
const CHANGED: u32 = 0x19_0CE5;
const CLOCK: u32 = 0x19_5BF4;
const HD_PATH: u32 = 0x19_17E4;
/// "at%05d.atf", "%sat*.atf", "%sat*.amf".
const FMT_NOTES: u32 = 0x17_07B8;
const FMT_ATF: u32 = 0x17_07D0;
const FMT_AMF: u32 = 0x17_07DA;
/// "Automap not available here." (a pointer).
const NOT_HERE: u32 = 0x18_507F;
/// The buttons: x0, y0, x1, y1 (words) and the handler, 0Ch each.
const BUTTONS: u32 = 0x17_A0BC;
const FREED: u32 = 0x9797_9797;
/// "automap.c", for the checked library calls.
const FILE: u32 = 0x17_07AE;
/// 28940's locals (its find_t and the clock read): stack in the original.
const LOCAL_FIND: u32 = crate::disk::SCRATCH + 0x6100;
const LOCAL_CLOCK: u32 = crate::disk::SCRATCH + 0x6140;
/// find_t: the file name.
const FOUND_NAME: u32 = 0x1E;

fn sx16(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

fn s(m: &Machine, a: u32) -> i32 {
    m.r32(a) as i32
}

/// The next note after `p`'s name.
fn next(m: &Machine, p: u32) -> u32 {
    p.wrapping_add(strlen(m, p.wrapping_add(4))).wrapping_add(5)
}

/// 2814E: the pan by button `n` (0 up, 1 down, 2 left, 3 right).
pub fn pan(m: &mut Machine, n: u32) {
    match n {
        0 => m.w32(PAN_Y, m.r32(PAN_Y).wrapping_sub(1)),
        1 => m.w32(PAN_Y, m.r32(PAN_Y).wrapping_add(1)),
        2 => m.w32(PAN_X, m.r32(PAN_X).wrapping_sub(1)),
        3 => m.w32(PAN_X, m.r32(PAN_X).wrapping_add(1)),
        _ => {}
    }
}

/// 2830F: note `n` (0-based; or the last before the end) taken out, the
/// rest of the 50000 bytes moved down over it (a checked memcpy).
pub fn remove(m: &mut Machine, mut n: u32) {
    let buf = m.r32(NOTES);
    let mut p = buf.wrapping_add(4);
    while m.r8(p) != 0 && n != 0 {
        p = next(m, p);
        n = n.wrapping_sub(1);
    }
    let from = next(m, p);
    let count = m.r32(NOTES).wrapping_add(49999).wrapping_sub(from);
    memcpy_at(m, p, from, count, FILE, 0x347, 4);
}

/// 2839E: note `n` (0-based), or the end marker - each tested by its word.
pub fn nth(m: &Machine, mut n: u32) -> u32 {
    let mut p = m.r32(NOTES).wrapping_add(4);
    while m.r16(p) != 0 && n != 0 {
        p = next(m, p);
        n = n.wrapping_sub(1);
    }
    p
}

/// A note's place on the screen: twice its cell from the top-left, 10 in.
fn place(m: &Machine, p: u32) -> (i32, i32) {
    let x = (m.r16(p) as u32).wrapping_sub(m.r32(LEFT)).wrapping_mul(2).wrapping_add(10);
    let y = (m.r16(p.wrapping_add(2)) as u32).wrapping_sub(m.r32(TOP)).wrapping_mul(2).wrapping_add(10);
    (x as i32, y as i32)
}

/// 283FD: the note (1-based) whose label holds (x, y): from its place to
/// its width (5A4A9) across and 6 down; 0 for none.
pub fn at(m: &Machine, x: i32, y: i32) -> u32 {
    let mut n = 0u32;
    let mut p = m.r32(NOTES).wrapping_add(4);
    loop {
        if m.r16(p) == 0 || m.faulted() {
            return 0;
        }
        let (lx, ly) = place(m, p);
        if x >= lx
            && y >= ly
            && crate::talk::text_width(m, p.wrapping_add(4)).wrapping_add(lx as u32) as i32 >= x
            && ly.wrapping_add(6) >= y
        {
            return n.wrapping_add(1);
        }
        n = n.wrapping_add(1);
        p = next(m, p);
    }
}

/// 28210: the note's text edited in 1903A4: `text` copied there (or the
/// buffer cleared when 0), the colour 92h, the editor 8C2D7 (at 2, BFh,
/// 12Ch wide, 9, 32h long).
fn edit<H: AutomapHooks>(m: &mut Machine, h: &mut H, text: u32) {
    m.w8(COLOUR, 0x92);
    if text != 0 {
        strcpy_at(m, NAME, text, 0xA0, FILE, 0x329);
    } else {
        memset_at(m, NAME, 0, 0x50, FILE, 0x32B, 0xA0);
    }
    if m.stopped() {
        return;
    }
    h.call(m, 0x8_C2D7, &[NAME, 2, 0xBF, 0x12C, 9, 0x32]);
}

/// 28547: a click on the map. The cell under the mouse ((x - 10) / 2 from
/// the top-left, truncating) is noted at [190D68], [190D6A]. With a note
/// picked and the right button off any label, the picked note moves
/// there; the right button on a label picks it; the left on a label edits
/// it (taken out and added again at its place, unless emptied); else a
/// new note there is edited and added unless empty.
pub fn click<H: AutomapHooks>(m: &mut Machine, h: &mut H) {
    let (mx, my) = (sx16(m, MOUSE_X), sx16(m, MOUSE_Y));
    m.w16(NOTE_X, (mx.wrapping_sub(10) / 2).wrapping_add(s(m, LEFT)) as u16);
    m.w16(NOTE_Y, (my.wrapping_sub(10) / 2).wrapping_add(s(m, TOP)) as u16);
    let hit = at(m, mx, my);
    if m.faulted() {
        return;
    }
    let right = m.r8(MOUSE) & 2 != 0;
    if m.r32(PICKED) != 0 && hit == 0 && right {
        m.w8(CHANGED, 1);
        let p = nth(m, m.r32(PICKED).wrapping_sub(1));
        m.w16(p, m.r16(NOTE_X));
        m.w16(p.wrapping_add(2), m.r16(NOTE_Y));
    } else if hit != 0 && right {
        m.w32(PICKED, hit);
    } else {
        if hit != 0 {
            m.w8(CHANGED, 1);
            let p = nth(m, hit.wrapping_sub(1));
            m.w16(NOTE_X, m.r16(p));
            m.w16(NOTE_Y, m.r16(p.wrapping_add(2)));
            strcpy_at(m, NAME, p.wrapping_add(4), 0xA0, FILE, 0x399);
            remove(m, hit.wrapping_sub(1));
        } else {
            memset_at(m, NAME, 0, 0x50, FILE, 0x3A0, 0xA0);
        }
        if m.stopped() {
            return;
        }
        edit(m, h, NAME);
        if m.stopped() {
            return;
        }
        if m.r8(NAME) != 0 {
            crate::keep::add_note(m, NAME);
        }
    }
}

/// 286F6: the notes' labels (5A54A at their places, those 0ADh down or
/// more left out), the picked one in F4h, the rest 92h; until a note whose
/// first byte is 0.
fn labels(m: &mut Machine) -> Option<()> {
    let mut n = 0u32;
    let mut p = m.r32(NOTES).wrapping_add(4);
    while m.r8(p) != 0 {
        let (x, y) = place(m, p);
        m.w8(COLOUR, if n.wrapping_add(1) == m.r32(PICKED) { 0xF4 } else { 0x92 });
        if y < 0xAD {
            crate::screen::text(m, x as i16 as i32, y as i16 as i32, p.wrapping_add(4))?;
        }
        p = next(m, p);
        n = n.wrapping_add(1);
        if m.faulted() {
            return None;
        }
    }
    if m.faulted() { None } else { Some(()) }
}

/// 27E4F: a frame. The background copied; the top-left cell put at the
/// player's less (25h, 14h) plus the pan, kept on the map by moving the
/// pan back (the left and top clamped to 0; the right and bottom only
/// moving the pan, for the next frame); the town's cells from there drawn
/// two pixels wide on two rows each, from (10, 10) up to (136h, AAh),
/// those 0, FAh and FBh left out, the rest in their colours (17A103);
/// the labels; with the clock's bit 3 the player a 2x2 square in 91h
/// unless it falls 0A9h down or more.
pub fn draw(m: &mut Machine) -> Option<()> {
    memcpy_at(m, m.r32(SCREEN), m.r32(BACKGROUND), 64000, FILE, 0x2B7, 4);
    if m.stopped() {
        return None;
    }
    let (cam, root, loc) = (m.r32(CAMERA), m.r32(WORLD), m.r32(LOCATION));
    let px = (m.r32(cam.wrapping_add(7)).wrapping_sub(m.r32(root.wrapping_add(7))) as i32) >> 6;
    let pz = (m.r32(cam.wrapping_add(0xF)).wrapping_sub(m.r32(root.wrapping_add(0xF))) as i32) >> 6;
    let tall = (m.r8(loc.wrapping_add(0x21)) as i32) << 6;
    let py = tall.wrapping_sub(pz).wrapping_sub(1);
    m.w32(LEFT, px.wrapping_sub(0x25) as u32);
    m.w32(TOP, py.wrapping_sub(0x14) as u32);
    m.w32(LEFT, m.r32(LEFT).wrapping_add(m.r32(PAN_X)));
    m.w32(TOP, m.r32(TOP).wrapping_add(m.r32(PAN_Y)));
    let tall = (m.r8(loc.wrapping_add(0x21)) as i32) << 6;
    let wide = (m.r8(loc.wrapping_add(0x20)) as i32) << 6;
    if s(m, LEFT) < 0 {
        m.w32(PAN_X, m.r32(PAN_X).wrapping_sub(m.r32(LEFT)));
        m.w32(LEFT, 0);
    }
    if wide.wrapping_sub(0x26) < s(m, LEFT) {
        let over = s(m, LEFT).wrapping_sub(wide.wrapping_sub(0x26));
        m.w32(PAN_X, m.r32(PAN_X).wrapping_sub(over as u32));
    }
    if s(m, TOP) < 0 {
        m.w32(PAN_Y, m.r32(PAN_Y).wrapping_sub(m.r32(TOP)));
        m.w32(TOP, 0);
    }
    if tall.wrapping_sub(10) < s(m, TOP) {
        let over = s(m, TOP).wrapping_sub(tall.wrapping_sub(10));
        m.w32(PAN_Y, m.r32(PAN_Y).wrapping_sub(over as u32));
    }
    let mut row = 10i32;
    let mut y = s(m, TOP);
    while row < 0xAA && y < tall {
        for _ in 0..2 {
            let mut x = s(m, LEFT);
            let mut col = 10i32;
            while col < 0x136 && x < wide {
                let at = m.r32(CELLS).wrapping_add(wide.wrapping_mul(y).wrapping_add(x) as u32);
                let c = m.r8(at);
                if c != 0 && c != 0xFB && c != 0xFA {
                    let v = m.r8(COLOURS.wrapping_add(c as u32));
                    let to = m.r32(SCREEN).wrapping_add(row.wrapping_mul(0x140).wrapping_add(col) as u32);
                    m.w8(to, v);
                    m.w8(to.wrapping_add(1), v);
                }
                if m.faulted() {
                    return None;
                }
                col = col.wrapping_add(2);
                x = x.wrapping_add(1);
            }
            row = row.wrapping_add(1);
        }
        y = y.wrapping_add(1);
    }
    labels(m)?;
    if m.r8(0x46C) & 8 != 0 {
        let col = px.wrapping_sub(s(m, LEFT)).wrapping_mul(2).wrapping_add(10);
        let row = py.wrapping_sub(s(m, TOP)).wrapping_mul(2).wrapping_add(10);
        if row < 0xA9 {
            let (c0, c1) = (col as i16 as i32, col.wrapping_add(1) as i16 as i32);
            let (r0, r1) = (row as i16 as i32, row.wrapping_add(1) as i16 as i32);
            crate::travelbuttons::pixel(m, c0, r0, 0x91);
            crate::travelbuttons::pixel(m, c1, r0, 0x91);
            crate::travelbuttons::pixel(m, c0, r1, 0x91);
            crate::travelbuttons::pixel(m, c1, r1, 0x91);
        }
    }
    if m.faulted() { None } else { Some(()) }
}

/// A picture freed (line `line`) unless 0 or already freed.
fn free(m: &mut Machine, at: u32, line: u32) -> Option<()> {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        crate::heap::release(m, p, FILE, line);
        if m.stopped() {
            return None;
        }
        m.w32(at, FREED);
    }
    Some(())
}

/// The notes file's name (A0ED9 at `line`, the sprintf of at%05d.atf with
/// the world root's id kind) into 1903A4.
fn notes_name(m: &mut Machine, line: u32) -> Option<()> {
    crate::heap::mc_site(m, FILE, line);
    let kind = m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16;
    crate::printf::sprintf_args(m, NAME, FMT_NOTES, &[kind])?;
    if m.stopped() { None } else { Some(()) }
}

/// 27A10: the town map. Outdoors only: off the town's area (8661C), or in
/// a location of kind 4, 7 or 9 up, "Automap not available here." (7CBA1).
/// Else: the pan and the pick cleared, the notes buffer cleared and the
/// notes file (opened under the hard-disk root) read into it, its clock
/// set to now and written back (its first 4 bytes); the mouse cleared,
/// AMAP00I0 and TOWN00I0 loaded; then frames (the cursor hidden, 27E4F,
/// the town's panel at its place, the cursor shown, the mouse read and
/// its cursor drawn) until escape or a button answers nonzero: the arrows
/// pan, a click on a button (the sound CBh when newly pressed) runs its
/// handler (each button under the mouse in turn, the last one's answer
/// kept). After escape is let go: the pictures freed, and with the notes
/// changed the file written (6CD10, 281AF bytes).
pub fn screen<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    if m.r8(AREA) != 1 {
        return Some(());
    }
    let cam = m.r32(CAMERA);
    let (cx, cz) = (m.r32(cam.wrapping_add(7)), m.r32(cam.wrapping_add(0xF)));
    let kind = m.r8(m.r32(LOCATION).wrapping_add(0x22));
    if m.faulted() {
        return None;
    }
    if !crate::arrive::in_area(m, cx, cz) || kind == 7 || kind == 4 || kind >= 9 {
        h.call(m, 0x7_CBA1, &[m.r32(NOT_HERE)]);
        return if m.stopped() { None } else { Some(()) };
    }
    m.w32(PAN_Y, 0);
    m.w32(PAN_X, 0);
    m.w32(PICKED, 0);
    m.w8(CHANGED, 0);
    memset_at(m, m.r32(NOTES), 0, 50000, FILE, 0x270, 4);
    if m.stopped() {
        return None;
    }
    notes_name(m, 0x271)?;
    let fd = crate::disk::open_hd(m, NAME)?;
    if fd != u32::MAX {
        crate::clib::read(m, fd, m.r32(NOTES), 50000);
        m.w32(m.r32(NOTES), m.r32(CLOCK));
        crate::clib::lseek(m, fd, 0, 0);
        crate::clib::write(m, fd, m.r32(NOTES), 4);
        crate::clib::close(m, fd);
        if m.stopped() {
            return None;
        }
    }
    m.w8(LAST_MOUSE, 0);
    m.w8(MOUSE, 0);
    let mode = m.r8(0x19_6272);
    m.w8(0x19_6272, 1);
    let bg = h.call(m, 0x6_CB53, &[0x17_0794, 0]);
    m.w32(BACKGROUND, bg);
    let panel = h.call(m, 0x6_CB53, &[0x17_07C3, 0]);
    m.w32(PANEL, panel);
    if m.stopped() {
        return None;
    }
    let mut quit = 0;
    while quit == 0 {
        h.call(m, 0x12_B2EB, &[]);
        if m.stopped() {
            return None;
        }
        draw(m)?;
        let p = m.r32(PANEL);
        let args = [
            m.r16(p) as u32,
            m.r16(p.wrapping_add(2)) as u32,
            m.r16(p.wrapping_add(4)) as u32,
            m.r16(p.wrapping_add(6)) as u32,
            p.wrapping_add(0xC),
        ];
        if m.faulted() {
            return None;
        }
        h.call(m, 0x14_4F68, &args);
        h.call(m, 0x12_B3ED, &[]);
        m.w8(LAST_MOUSE, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        h.call(m, 0x12_B2D3, &[sx16(m, MOUSE_X) as u32, sx16(m, MOUSE_Y) as u32]);
        if m.stopped() {
            return None;
        }
        if m.r8(0x14_2353) != 0 {
            automap::button(m, h, 0x2_72F6, 2);
        } else if m.r8(0x14_2355) != 0 {
            automap::button(m, h, 0x2_7385, 3);
        } else if m.r8(0x14_2350) != 0 {
            automap::button(m, h, 0x2_71D8, 0);
        } else if m.r8(0x14_2358) != 0 {
            automap::button(m, h, 0x2_7267, 1);
        }
        if m.stopped() {
            return None;
        }
        if m.r8(ESCAPE) != 0 {
            quit = 1;
        }
        if m.r8(MOUSE) & 3 != 0 {
            for i in 0..6 {
                let b = BUTTONS + i * 0xC;
                let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
                let w = |m: &Machine, k: u32| m.r16(b + k) as i16;
                if !(x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6)) {
                    continue;
                }
                if m.r8(MOUSE) & 1 != 0 && m.r8(LAST_MOUSE) & 1 == 0 {
                    h.call(m, 0x6_9938, &[0xCB, m.r32(CAMERA), 0x64]);
                }
                quit = automap::button(m, h, m.r32(b + 8), i);
                if m.stopped() {
                    return None;
                }
            }
        }
        h.call(m, 0x1_3A52, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
    }
    if m.r8(ESCAPE) != 0 {
        h.release_key(m);
    }
    free(m, BACKGROUND, 0x2A7)?;
    free(m, PANEL, 0x2A8)?;
    m.w8(0x19_6272, mode);
    if m.r8(CHANGED) != 0 {
        notes_name(m, 0x2AE)?;
        let n = crate::keep::notes_length(m);
        crate::disk::write_hd(m, NAME, m.r32(NOTES), n)?;
    }
    if m.stopped() { None } else { Some(()) }
}

/// 28940: the automap files ("%sat*.atf", then "%sat*.amf" under the
/// hard-disk root) older than 1FA40h clock ticks pruned: each found one
/// opened where 6D13E says, its first dword (the clock it was last seen)
/// read, and when the clock now less it is above 1FA40h the *pattern*
/// removed (A1004 of 1903A4: the original's slip - a wildcard name, which
/// removes nothing).
pub fn prune(m: &mut Machine) -> Option<()> {
    for (line, fmt) in [(0x3E4, FMT_ATF), (0x3F0, FMT_AMF)] {
        crate::heap::mc_site(m, FILE, line);
        crate::printf::sprintf_args(m, NAME, fmt, &[HD_PATH])?;
        let mut r = crate::clib::dos_findfirst(m, NAME, 0, LOCAL_FIND);
        while r == 0 {
            let fd = crate::disk::open(m, LOCAL_FIND + FOUND_NAME)?;
            crate::clib::read(m, fd, LOCAL_CLOCK, 4);
            crate::clib::close(m, fd);
            if m.r32(CLOCK).wrapping_sub(m.r32(LOCAL_CLOCK)) > 0x1_FA40 {
                crate::clib::remove(m, NAME);
            }
            r = crate::clib::dos_findnext(m, LOCAL_FIND);
            if m.stopped() {
                return None;
            }
        }
    }
    Some(())
}
