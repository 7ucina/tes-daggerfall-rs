//! The travel map's opening, closing and buttons (travel.c): 9A993 opens
//! it (the rules against travel, the art loaded, mode 13h), 9B2E2 closes
//! it (or goes back from a region's map to the whole map, 9BE38); on the
//! whole map a click picks the region under the mouse (9BD31, 9B81A: its
//! map loaded and the known places plotted on it, 9B647), on a region's
//! map it plans the journey (9CC3F) and the right button zooms (9D515);
//! the sub-map buttons (9D487, 9D3D2), the "where am I" button (9D6F8,
//! 9B97D), the known-regions quarters (9D8BD); and in the dialog the
//! options (9BEA6), cancel (9C229 / 9C27F), teleport (9C29C) and the
//! journey itself (9C3E7: paid, travelled, arrived, time passed, the
//! player placed by the location's entrance 874C0).
use crate::cstring::memset_at;
use crate::heap::{mc_site, release};
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::screen;
use crate::travel::{self, DEST_X, DEST_Z, JOURNEY, LOCATIONS, LOCATION_COUNT, MAP_FLAGS, OPTIONS, PLAYER, POSITION, SELECTED};
use crate::travelmap::{
    BACKGROUND, BLINK_START, BORDER, DIALOG, DIALOG_PIC, KIND, KNOWN, LABELS, MAP, MARK_X, MARK_Y, NOTHING, ORIGINS,
    REGION, REGION_BIT, STRIP, SUBMAP, SUBMAPS, SUBMAP_ORIGINS, TICKS, TYPED, WHOLE_MAP, ZOOMED, ZOOM_X, ZOOM_Y,
};

/// What the travel map's buttons reach by address: 69938 (a sound),
/// 6CB53 (a file loaded: its name and destination; the block returned),
/// CD367 (the palette at a pointer, its bytes quartered and set), CDD81
/// (a frame shown), 4FF2E, 1DD39 / 1DF08 (a region's locations, their
/// names), 1DFA2 (the names forgotten), 3EC2A (a box), 3F09F (a
/// message), 7DDC9 (a yes/no question, its answer in [196271]), 7F2A8
/// (whether the gold reaches a sum), 7F1E3 (the gold taken), 9CC3F (the
/// journey planned), 9CEC4 (a journey's minutes; travelled with `go`),
/// 876AD (a location entered), 9A6D0 (the player put at a marker),
/// 14B45B (the ground's height), 4AB2F (time passing), 3CCA3, 3C6F1,
/// and A0040 when it clears the VGA page (A0000h: inside the code object
/// in the flat layout).
pub trait ButtonHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const TRAVEL_C: u32 = 0x17_743D;
const FREED: u32 = 0x9797_9797;
const MODE: u32 = 0x19_6274;
const PREV_MODE: u32 = 0x19_626F;
const SHOWN: u32 = 0x19_6272;
const PAUSED: u32 = 0x18_7CA8;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HOME_REGION: u32 = 0x19_6268;
/// The region picked on the whole map, the place chosen ([1889BD]).
const PICKED: u32 = 0x18_89BC;
const REGION_NAMES: u32 = 0x18_37E8;
/// The file name a region's map is printed into.
const MAP_NAME: u32 = 0x19_03A4;
const CLIP_BOTTOM: u32 = 0x14_294C;

fn sb(m: &Machine, a: u32) -> i32 {
    m.r8(a) as i8 as i32
}

fn sw(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

/// The left button newly down (not held from before).
fn clicked(m: &Machine) -> bool {
    m.r8(MOUSE) & 1 != 0 && m.r8(HELD) & 1 == 0
}

fn click_sound(m: &mut Machine, h: &mut impl ButtonHooks) {
    let source = m.r32(POSITION);
    h.call(m, 0x6_9938, &[0xCB, source, 0x6E]);
}

/// A block freed (A0024) unless 0 or already freed, then marked freed.
fn free(m: &mut Machine, at: u32, line: u32) -> Option<()> {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        release(m, p, TRAVEL_C, line);
        m.w32(at, FREED);
    }
    if m.stopped() { None } else { Some(()) }
}

/// 9A993: 1 at once while a box is up over the map ([19626F] 13h under
/// mode 8); 0 unless travel is allowed ([1789FA] 1). With `kind` set it
/// opens: not from a dungeon or a building's inside with [196280] set
/// (a box), nor with enemies near ([195B14]); the inn and ship options
/// dropped where the fare (9D61E) can't be paid; the art loaded (the
/// dialog's TELE00I0 for kind 100, teleporting, else TRAV0I04), the
/// palette FMAP_PAL.COL into the work buffer and set; the blink's start,
/// the sub-maps, the region, the dialog and the map cleared, mode 13h,
/// shown, not paused, nothing typed. Then whether the mode is 13h.
pub fn open(m: &mut Machine, h: &mut impl ButtonHooks, kind: u32) -> Option<u32> {
    if m.r8(PREV_MODE) == 0x13 && m.r8(MODE) == 8 {
        return Some(1);
    }
    if m.r8(0x17_89FA) != 1 {
        return Some(0);
    }
    if kind != 0 {
        let inside = m.r8(m.r32(PLAYER).wrapping_add(0x43)) == 8
            || m.r16(m.r32(travel::CLASS).wrapping_add(4)) & 0x10 != 0;
        if m.stopped() {
            return None;
        }
        if inside && m.r8(0x19_6280) != 0 {
            h.call(m, 0x3_EC2A, &[0x17_7364, 1]);
            return Some(0);
        }
        if m.r32(0x19_5B14) != 0 {
            let text = m.r32(0x18_507B);
            h.call(m, 0x3_EC2A, &[text, 1]);
            return Some(0);
        }
        if m.r16(OPTIONS) & 0x10 != 0 {
            let fare = travel::journey_fare(m);
            if h.call(m, 0x7_F2A8, &[fare]) == 0 {
                m.w8(OPTIONS, m.r8(OPTIONS) ^ 0x30);
            }
        }
        if m.r16(OPTIONS) & 8 != 0 {
            let own_ship = m.r32(m.r32(PLAYER).wrapping_add(0x78));
            if m.stopped() {
                return None;
            }
            if own_ship == 0 {
                let fare = travel::journey_fare(m);
                if h.call(m, 0x7_F2A8, &[fare]) == 0 {
                    m.w8(OPTIONS, m.r8(OPTIONS) ^ 0xC);
                }
            }
        }
        m.w8(KIND, kind as u8);
        let mut load = |m: &mut Machine, name: u32, at: u32| {
            let p = h.call(m, 0x6_CB53, &[name, 0]);
            m.w32(at, p);
        };
        load(m, 0x17_7394, BACKGROUND);
        load(m, if kind == 100 { 0x17_73A1 } else { 0x17_73AE }, DIALOG_PIC);
        load(m, 0x17_73BB, WHOLE_MAP);
        load(m, 0x17_73C8, LABELS);
        load(m, 0x17_73D5, LABELS + 4);
        load(m, 0x17_73E2, BORDER);
        load(m, 0x17_73EF, 0x1A_A64C);
        load(m, 0x17_73FC, 0x1A_A650);
        load(m, 0x17_7409, 0x1A_A654);
        load(m, 0x17_7416, 0x1A_A658);
        load(m, 0x17_7423, STRIP);
        let work = m.r32(0x19_5C44);
        h.call(m, 0x6_CB53, &[0x17_7430, work]);
        let work = m.r32(0x19_5C44);
        h.call(m, 0xC_D367, &[work.wrapping_add(8)]);
        m.w32(BLINK_START, m.r32(TICKS));
        m.w8(SUBMAP, 0);
        m.w8(SUBMAPS, 0);
        m.w8(REGION, 0);
        m.w8(DIALOG, 0);
        m.w32(MAP, 0);
        m.w8(MODE, 0x13);
        m.w8(SHOWN, 1);
        m.w8(PAUSED, 0);
        m.w8(TYPED, 0);
    }
    if m.stopped() {
        return None;
    }
    Some((m.r8(MODE) == 0x13) as u32)
}

/// 9BE38: back to the whole map: a region's map freed (the cross hairs
/// with it), region and zoom cleared.
pub fn whole_map(m: &mut Machine) -> Option<()> {
    if m.r32(MAP) != 0 {
        free(m, MAP, 0x25D)?;
        m.w32(MARK_X, u32::MAX);
    }
    m.w8(REGION, 0);
    m.w8(ZOOMED, 0);
    Some(())
}

/// 9B2E2: the exit button (or `n` 100, the journey's own close): on a
/// region's map back to the whole map (9BE38); on the whole map, closed:
/// a sound, the screen cleared and shown, 4FF2E, [195D48] 2710h, the
/// home region's locations back (1DD39) and the names forgotten (1DFA2),
/// the art freed (lines 17Ch..188h), mode 0, not shown.
pub fn exit(m: &mut Machine, h: &mut impl ButtonHooks, n: u32) -> Option<()> {
    if n != 100 && !clicked(m) {
        return Some(());
    }
    if m.r8(REGION) != 0 {
        return whole_map(m);
    }
    click_sound(m, h);
    let scr = m.r32(screen::SCREEN);
    memset_at(m, scr, 0, 0xFA00, TRAVEL_C, 0x16F, 4);
    if m.stopped() {
        return None;
    }
    h.call(m, 0xC_DD81, &[1]);
    h.call(m, 0x4_FF2E, &[]);
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    m.w8(PAUSED, 1);
    let home = m.r8(HOME_REGION) as u32;
    h.call(m, 0x1_DD39, &[home]);
    h.call(m, 0x1_DFA2, &[]);
    for (at, line) in [
        (BACKGROUND, 0x17C),
        (DIALOG_PIC, 0x17D),
        (WHOLE_MAP, 0x17E),
        (STRIP, 0x17F),
        (BORDER, 0x180),
        (0x1A_A64C, 0x181),
        (0x1A_A650, 0x182),
        (0x1A_A654, 0x183),
        (0x1A_A658, 0x184),
        (LABELS, 0x185),
        (LABELS + 4, 0x186),
        (MAP, 0x188),
    ] {
        free(m, at, line)?;
    }
    m.w8(MODE, 0);
    m.w8(SHOWN, 0);
    Some(())
}

/// The map's origin in world units (x, z): the region's (or the shown
/// sub-map's) words, x times 8000h, z from row 1F3h.
fn world_origin(m: &Machine) -> (u32, u32) {
    let (ox, oz) = if m.r8(SUBMAPS) < 2 {
        let r = sb(m, REGION) as u32;
        (sw(m, ORIGINS.wrapping_add(r.wrapping_mul(4))), sw(m, ORIGINS.wrapping_add(r.wrapping_mul(4)).wrapping_add(2)))
    } else {
        let t = m.r32(SUBMAP_ORIGINS).wrapping_add(m.r8(SUBMAP) as u32 * 4);
        (sw(m, t), sw(m, t.wrapping_add(2)))
    };
    ((ox as u32).wrapping_shl(15), (0x1F3i32.wrapping_sub(oz) as u32).wrapping_shl(15))
}

fn small(m: &Machine) -> bool {
    let r = sb(m, REGION);
    r == 0x3E || r == 0x14
}

/// A134C (XnGine): a pixel at (x, y) in `colour` inside the clip
/// rectangle, the pen left there.
pub(crate) fn pixel(m: &mut Machine, x: i32, y: i32, colour: u8) {
    let c = |i: u32| m.r32(0x14_2940 + 4 * i) as i32;
    if x < c(0) || y < c(1) || x >= c(2) || y >= c(3) {
        return;
    }
    m.w32(0x14_2928, x as u32);
    m.w32(0x14_292C, y as u32);
    let row = m.r32(0x14_2950u32.wrapping_add((y as u32).wrapping_mul(4)));
    let at = row.wrapping_add(m.r32(screen::SCREEN)).wrapping_add(x as u32);
    m.w8(at, colour);
}

/// 9B647: the known places plotted onto the screen (a region's map, as
/// the callers point it): with the clip's bottom word at A0h, each
/// location in a known region, shown (or the whole map known), at its
/// pixel from the map's origin (x4 on the small regions) moved (0Ch, 1)
/// in its kind's colour (188774). A place at (8Bh, A5h) counts [196808].
pub fn plot(m: &mut Machine) -> Option<()> {
    let saved = m.r16(CLIP_BOTTOM);
    m.w16(CLIP_BOTTOM, 0xA0);
    let (ox, oz) = world_origin(m);
    let mut rec = m.r32(LOCATIONS);
    let mut i = 0i32;
    while i < m.r32(LOCATION_COUNT) as i32 {
        let f = m.r8(rec.wrapping_add(7));
        let shown = m.r8(MAP_FLAGS) & 8 != 0 || (f & 0x40 != 0 && f & 0x80 == 0);
        if shown {
            let kind = (m.r32(rec.wrapping_add(4)) << 2) >> 27;
            let bit = m.r8(REGION_BIT + kind) as u32 & 0x1F;
            if m.r8(KNOWN) as u32 & (1 << bit) != 0 {
                let mut x = (m.r32(rec.wrapping_add(4)) & 0x1FF_FFFF).wrapping_sub(ox) >> 15;
                let mut z = (m.r32(rec.wrapping_add(8)) & 0xFF_FFFF).wrapping_sub(oz).wrapping_neg() >> 15;
                if small(m) {
                    x = x.wrapping_shl(2).wrapping_sub(2);
                    z = z.wrapping_shl(2).wrapping_sub(6);
                }
                if x == 0x8B && z == 0xA5 {
                    m.w32(0x19_6808, m.r32(0x19_6808).wrapping_add(1));
                }
                let colour = m.r8(0x18_8774 + ((m.r32(rec.wrapping_add(4)) << 2) >> 27));
                let px = x.wrapping_add(0xC) as u16 as i16 as i32;
                let py = z.wrapping_add(1) as u16 as i16 as i32;
                pixel(m, px, py, colour);
            }
        }
        if m.stopped() {
            return None;
        }
        i = i.wrapping_add(1);
        rec = rec.wrapping_add(0x11);
    }
    m.w16(CLIP_BOTTOM, saved);
    Some(())
}

/// The map's file name printed (A0F5C at line `line`) and the file
/// loaded into a new block (6CB53), the places plotted onto it (9B647
/// with the screen pointed there).
fn load_map(m: &mut Machine, h: &mut impl ButtonHooks, line: u32, fmt: u32, args: &[u32]) -> Option<()> {
    mc_site(m, TRAVEL_C, line);
    sprintf_args(m, MAP_NAME, fmt, args)?;
    let p = h.call(m, 0x6_CB53, &[MAP_NAME, 0]);
    m.w32(MAP, p);
    Some(())
}

fn plot_on_map(m: &mut Machine) -> Option<()> {
    let scr = m.r32(screen::SCREEN);
    m.w32(screen::SCREEN, m.r32(MAP));
    plot(m)?;
    m.w32(screen::SCREEN, scr);
    Some(())
}

/// 9D3D2: the shown sub-map's file (FMAP%c%03d.IMG: 'a' plus the sub-map
/// bits, the region less 1) loaded over the old one, the places plotted.
pub fn load_submap(m: &mut Machine, h: &mut impl ButtonHooks) -> Option<()> {
    free(m, MAP, 0x45F)?;
    let region = (sb(m, REGION) as u32).wrapping_sub(1);
    let letter = m.r8(SUBMAP) as u32 + 0x61;
    load_map(m, h, 0x461, 0x17_7493, &[letter, region])?;
    let scr = m.r32(screen::SCREEN);
    m.w32(screen::SCREEN, m.r32(MAP));
    let r = plot(m);
    m.w32(screen::SCREEN, scr);
    r
}

/// 9B97D: the player's place marked with the cross hairs when `region`
/// is the one the player is in ([196268]): the world position from the
/// map's origin (signed, truncating), x4 less (2, 6) on the small
/// regions, y down 0Dh, the blink restarted; else no cross hairs.
pub fn mark_player(m: &mut Machine, region: u32) {
    if m.r8(HOME_REGION) as u32 != region {
        m.w32(MARK_X, u32::MAX);
        return;
    }
    let (ox, oz) = world_origin(m);
    let pos = m.r32(POSITION);
    let mut x = (m.r32(pos.wrapping_add(7)).wrapping_sub(ox) as i32) / 0x8000;
    let mut z = (m.r32(pos.wrapping_add(0xF)).wrapping_sub(oz).wrapping_neg() as i32) / 0x8000;
    if small(m) {
        x = x.wrapping_shl(2).wrapping_sub(2);
        z = z.wrapping_shl(2).wrapping_sub(6);
    }
    m.w32(MARK_X, x as u32);
    m.w32(MARK_Y, z.wrapping_add(0xD) as u32);
    m.w32(BLINK_START, m.r32(TICKS));
}

/// 9B81A: region `region` shown (the byte region + 1), its sub-maps
/// cleared. Regions 0, 1 and 10h have sub-maps: their locations and names
/// loaded (1DD39, 1DF08) and the first sub-map's file (9D3D2); else the
/// region's FMAP%03d.IMG loaded over the old map, its locations and
/// names, and the places plotted. The sub-maps' count and origins (2 at
/// 188994 for 0, 4 at 18899C for 1, 4 at 1889AC for 10h, else none),
/// then the player marked (9B97D).
pub fn show_region(m: &mut Machine, h: &mut impl ButtonHooks, region: u32) -> Option<()> {
    m.w8(REGION, (region as u8).wrapping_add(1));
    m.w8(SUBMAP, 0);
    m.w8(SUBMAPS, 0);
    if region == 0 || region == 1 || region == 0x10 {
        h.call(m, 0x1_DD39, &[region]);
        h.call(m, 0x1_DF08, &[region]);
        load_submap(m, h)?;
    } else {
        free(m, MAP, 0x1CC)?;
        load_map(m, h, 0x1CD, 0x17_7446, &[region])?;
        h.call(m, 0x1_DD39, &[region]);
        h.call(m, 0x1_DF08, &[region]);
        plot_on_map(m)?;
    }
    let (n, table) = match region {
        0 => (2, 0x18_8994),
        1 => (4, 0x18_899C),
        0x10 => (4, 0x18_89AC),
        _ => (0, 0),
    };
    m.w8(SUBMAPS, n);
    if n != 0 {
        m.w32(SUBMAP_ORIGINS, table);
    }
    mark_player(m, region);
    Some(())
}

/// 9D515: the zoom toggled, its corner the mouse less (28h, 20h), kept
/// within (0..EFh, 0..6Ch).
pub fn zoom(m: &mut Machine) {
    m.w8(ZOOMED, m.r8(ZOOMED) ^ 1);
    m.w16(ZOOM_X, m.r16(MOUSE_X).wrapping_sub(0x28));
    m.w16(ZOOM_Y, m.r16(MOUSE_Y).wrapping_sub(0x20));
    if sw(m, ZOOM_X) < 0 {
        m.w16(ZOOM_X, 0);
    }
    if sw(m, ZOOM_Y) < 0 {
        m.w16(ZOOM_Y, 0);
    }
    if sw(m, ZOOM_X) + 0x50 > 0x13F {
        m.w16(ZOOM_X, 0xEF);
    }
    if sw(m, ZOOM_Y) + 0x28 > 0x94 {
        m.w16(ZOOM_Y, 0x6C);
    }
}

/// 9BD31: the map itself clicked. The right button newly down on a
/// region's map zooms (9D515); the left newly down on a region's map
/// plans the journey to the place picked (9CC3F), on the whole map (zoom
/// off, a sound) picks the region of the pixel's colour (80h..FEh) - its
/// name the "nothing" text, its map shown (9B81A).
pub fn map_click(m: &mut Machine, h: &mut impl ButtonHooks) -> Option<()> {
    if m.r8(MOUSE) & 2 != 0 && m.r8(HELD) & 2 == 0 && m.r8(REGION) != 0 {
        zoom(m);
        return Some(());
    }
    if !clicked(m) {
        return Some(());
    }
    if m.r8(REGION) != 0 {
        h.call(m, 0x9_CC3F, &[]);
        return Some(());
    }
    m.w8(ZOOMED, 0);
    click_sound(m, h);
    let at = sw(m, MOUSE_Y).wrapping_mul(0x140).wrapping_add(sw(m, MOUSE_X)) as u32;
    let c = m.r8(m.r32(WHOLE_MAP).wrapping_add(at)) as u32;
    if m.stopped() {
        return None;
    }
    if c < 0x80 || c == 0xFF {
        return Some(());
    }
    let region = c.wrapping_sub(0x80) & 0xFF;
    m.w8(PICKED, region as u8);
    m.w32(NOTHING, m.r32(REGION_NAMES + region * 4));
    show_region(m, h, region)
}

/// The fare checked: 9D61E's gold against the wealth (7F2A8).
fn affordable(m: &mut Machine, h: &mut impl ButtonHooks) -> bool {
    let fare = travel::journey_fare(m);
    h.call(m, 0x7_F2A8, &[fare]) != 0
}

/// A journey's minutes (or -1) with 9CEC4 from the player to the
/// destination, `go` travelling it.
fn journey(m: &mut Machine, h: &mut impl ButtonHooks, go: u32) -> u32 {
    let pos = m.r32(POSITION);
    let (x, z) = (m.r32(pos.wrapping_add(7)), m.r32(pos.wrapping_add(0xF)));
    let (dx, dz) = (m.r32(DEST_X), m.r32(DEST_Z));
    h.call(m, 0x9_CEC4, &[x, z, dx, dz, go])
}

/// Reckless travel (options 3 = 2) halves the minutes (truncating).
fn reckless(m: &mut Machine) {
    if m.r16(OPTIONS) & 3 == 2 {
        let v = m.r32(JOURNEY).wrapping_shl(7) as i32 / 0x100;
        m.w32(JOURNEY, v as u32);
    }
}

/// 9BEA6: dialog button `n`: 0, 1 the speed (options bits 0, 1); 2, 3 the
/// transport (bits 2, 3: by ship without one's own, if the fare can't be
/// paid it flips back and message 1C6h says so); 4.. the inns (bits 4,
/// 5, likewise). Then the journey's minutes again (9CEC4), halved when
/// reckless.
pub fn option(m: &mut Machine, h: &mut impl ButtonHooks, n: u32) -> Option<()> {
    if !clicked(m) {
        return Some(());
    }
    click_sound(m, h);
    let refused = |m: &mut Machine, h: &mut dyn FnMut(&mut Machine, u32, &[u32]) -> u32, bits: u8| {
        m.w8(OPTIONS, m.r8(OPTIONS) ^ bits);
        m.w8(0x12_B508, 0x92);
        h(m, 0x3_F09F, &[0x1C6, 1]);
    };
    if (n as i32) < 2 {
        m.w8(OPTIONS, m.r8(OPTIONS) ^ 3);
    } else if (n as i32) < 4 {
        m.w8(OPTIONS, m.r8(OPTIONS) ^ 0xC);
        if m.r16(OPTIONS) & 8 != 0 {
            let own_ship = m.r32(m.r32(PLAYER).wrapping_add(0x78));
            if m.stopped() {
                return None;
            }
            if own_ship == 0 && !affordable(m, h) {
                refused(m, &mut |m, a, args| h.call(m, a, args), 0xC);
            }
        }
    } else {
        m.w8(OPTIONS, m.r8(OPTIONS) ^ 0x30);
        if m.r16(OPTIONS) & 0x10 != 0 && !affordable(m, h) {
            refused(m, &mut |m, a, args| h.call(m, a, args), 0x30);
        }
    }
    let t = journey(m, h, 0);
    m.w32(JOURNEY, t);
    reckless(m);
    if m.stopped() { None } else { Some(()) }
}

/// 9C229 (and 9C27F, which only calls it): the dialog's cancel: a sound,
/// the dialog down.
pub fn cancel(m: &mut Machine, h: &mut impl ButtonHooks) {
    if clicked(m) {
        click_sound(m, h);
        m.w8(DIALOG, 0);
    }
}

/// The eighth of the compass (0..7) from the player to the chosen place
/// (C808D's heading / 4, plus 20h, within 200h, / 40h).
fn eighth(m: &mut Machine) -> Option<u32> {
    let rec = m.r32(LOCATIONS).wrapping_add(m.r32(SELECTED).wrapping_mul(0x11));
    let (x1, z1) = (m.r32(rec.wrapping_add(4)) & 0x1FF_FFFF, m.r32(rec.wrapping_add(8)) & 0xFF_FFFF);
    let pos = m.r32(POSITION);
    let (x0, z0) = (m.r32(pos.wrapping_add(7)), m.r32(pos.wrapping_add(0xF)));
    if m.stopped() {
        return None;
    }
    let a = crate::text::heading(m, x0, z0, x1, z1)?;
    Some((((a as i32 >> 2).wrapping_add(0x20) & 0x1FF) >> 6) as u32)
}

/// The journey under way: [1962A9], [196294] set, paused, the player's
/// heading word (+9Bh) noted; 9CEC4 travels it; the map closed (9BE38,
/// 9B2E2(100)); arrived, the place entered (876AD).
fn travel(m: &mut Machine, h: &mut impl ButtonHooks, set_a8: bool) -> Option<(u32, u16)> {
    click_sound(m, h);
    m.w8(DIALOG, 0);
    whole_map(m)?;
    m.w8(0x19_62A9, 1);
    m.w8(0x19_6294, 1);
    m.w8(PAUSED, 1);
    if set_a8 {
        m.w8(0x19_62A8, 1);
    }
    let heading = m.r16(m.r32(PLAYER).wrapping_add(0x9B));
    if m.stopped() {
        return None;
    }
    if set_a8 {
        m.w32(0x1A_A698, 1);
    }
    let t = journey(m, h, 1);
    if set_a8 {
        m.w32(0x1A_A698, 0);
    }
    whole_map(m)?;
    exit(m, h, 100)?;
    if t != u32::MAX {
        let (region, place) = (m.r8(PICKED) as u32, m.r32(SELECTED));
        h.call(m, 0x8_76AD, &[region, 1, place, 0]);
    }
    Some((t, heading))
}

/// 9C29C: teleport: straight to the place (9CEC4 with no time), the map
/// closed, the place entered and the player put at its entrance on the
/// side it was approached from (874C0).
pub fn teleport(m: &mut Machine, h: &mut impl ButtonHooks) -> Option<()> {
    let side = eighth(m)?;
    if !clicked(m) {
        return Some(());
    }
    let (t, _) = travel(m, h, false)?;
    if t != u32::MAX {
        place_player(m, h, side)?;
    }
    m.w8(0x19_62A9, 0);
    m.w8(0x19_6294, 0);
    Some(())
}

/// 9C3E7: the journey: unless 3C6F1 (something to leave behind) or
/// [1962A2] asks first (7DDC9 3F2h, yes needed): the fare paid (7F1E3)
/// if it can be, else the player's +85h cleared; travelled (as 9C29C);
/// arrived on foot at an inn's hours ([195BF4] mod 5A0h, by day to 172h,
/// by night to 712h) outside a dungeon, or in a dungeon or a building at
/// night with [196280] to 442h (4AB2F); the heading word cautious-set
/// (+20h + +28h, x40h) or put back; the player placed (874C0); a level's
/// worth of hours (more than 168h since [195998]) 3CCA3; the screens
/// cleared, the flags down, [195D48] 2710h.
pub fn begin(m: &mut Machine, h: &mut impl ButtonHooks) -> Option<()> {
    let side = eighth(m)?;
    if !clicked(m) {
        return Some(());
    }
    let left = h.call(m, 0x3_C6F1, &[]);
    if left != 0 || m.r8(0x19_62A2) != 0 {
        h.call(m, 0x7_DDC9, &[0x3F2]);
        if m.r8(0x19_6271) != 1 {
            return Some(());
        }
    }
    if affordable(m, h) {
        let fare = travel::journey_fare(m);
        h.call(m, 0x7_F1E3, &[fare]);
    } else {
        let p = m.r32(PLAYER);
        m.w32(p.wrapping_add(0x85), 0);
    }
    if m.stopped() {
        return None;
    }
    let (mut t, heading) = travel(m, h, true)?;
    if t != u32::MAX
        && m.r16(OPTIONS) & 3 == 1
        && m.r8(0x19_6280) == 0
        && m.r8(m.r32(PLAYER).wrapping_add(0x43)) != 8
        && !m.stopped()
    {
        t = m.r32(0x19_5BF4) % 0x5A0;
        let wait = if (t as i32) < 0x438 { 0x172u32.wrapping_sub(t) } else { 0x712u32.wrapping_sub(t) };
        h.call(m, 0x4_AB2F, &[wait]);
    }
    if m.r8(0x19_6280) != 0 {
        let inside = m.r8(m.r32(PLAYER).wrapping_add(0x43)) == 8
            || m.r16(m.r32(travel::CLASS).wrapping_add(4)) & 0x10 != 0;
        if m.stopped() {
            return None;
        }
        if inside {
            t = m.r32(0x19_5BF4) % 0x5A0;
            if (t as i32) < 0x438 {
                h.call(m, 0x4_AB2F, &[0x442u32.wrapping_sub(t)]);
            }
        }
    }
    let p = m.r32(PLAYER);
    if m.r16(OPTIONS) & 3 == 1 {
        let v = m.r16(p.wrapping_add(0x20)).wrapping_add(m.r16(p.wrapping_add(0x28))).wrapping_shl(6);
        m.w16(p.wrapping_add(0x9B), v);
    } else {
        m.w16(p.wrapping_add(0x9B), heading);
    }
    if m.stopped() {
        return None;
    }
    if t != u32::MAX {
        place_player(m, h, side)?;
    }
    if m.r32(0x19_5BF4).wrapping_sub(m.r32(0x19_5998)) > 0x168 {
        m.w32(0x19_5998, m.r32(0x19_5BF4));
        h.call(m, 0x3_CCA3, &[]);
    }
    h.call(m, 0xA_0040, &[crate::damage::VGA, 0, 0xFA00, TRAVEL_C, 0x30E, 4]);
    let scr = m.r32(screen::SCREEN);
    memset_at(m, scr, 0, 0xFA00, TRAVEL_C, 0x30F, 4);
    if m.stopped() {
        return None;
    }
    m.w8(0x19_6294, 0);
    m.w8(0x19_62A8, 0);
    m.w8(0x19_62A9, 0);
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    Some(())
}

/// 9D487: sub-map button `n` (3: the second bit, if there are more than
/// two; else the first) on a region's map with sub-maps: flipped, a
/// sound, the sub-map loaded (9D3D2).
pub fn submap(m: &mut Machine, h: &mut impl ButtonHooks, n: u32) -> Option<()> {
    if !clicked(m) || m.r8(REGION) == 0 || m.r8(SUBMAPS) < 2 {
        return Some(());
    }
    if n == 3 {
        if m.r8(SUBMAPS) > 2 {
            m.w8(SUBMAP, m.r8(SUBMAP) ^ 2);
        }
    } else {
        m.w8(SUBMAP, m.r8(SUBMAP) ^ 1);
    }
    click_sound(m, h);
    load_submap(m, h)
}

/// 9D6F8: "where am I": on the whole map the cross hairs at 0 and the
/// blink restarted; on a region's map the player marked (9B97D).
pub fn where_am_i(m: &mut Machine) {
    if !clicked(m) {
        return;
    }
    if m.r8(REGION) == 0 {
        m.w32(MARK_X, 0);
        m.w32(BLINK_START, m.r32(TICKS));
    } else {
        let home = m.r8(HOME_REGION) as u32;
        mark_player(m, home);
    }
}

/// 9D8BD: on a region's map, a quarter of the known-regions byte flipped
/// by where the mouse is (above row BAh: bits 0 or 1 left or right of
/// column 95h; below: 2 or 3), the region shown again (9B81A).
pub fn known_quarter(m: &mut Machine, h: &mut impl ButtonHooks) -> Option<()> {
    if !clicked(m) || m.r8(REGION) == 0 {
        return Some(());
    }
    let left = sw(m, MOUSE_X) < 0x95;
    let bit = match (sw(m, MOUSE_Y) < 0xBA, left) {
        (true, true) => 1,
        (true, false) => 2,
        (false, true) => 4,
        (false, false) => 8,
    };
    m.w8(KNOWN, m.r8(KNOWN) ^ bit);
    let region = (sb(m, REGION) as u32).wrapping_sub(1);
    show_region(m, h, region)
}

/// 874C0: the player put by the location's entrance on side `side` (0, 1
/// south of it facing 0; 2, 3 west, 200h; 4, 5 north past its depth,
/// 400h; 6, 7 east past its width, 600h; else not moved): x and z from
/// the location object's (+7, +0Fh) and the block's size (+20h, +21h
/// bytes, x800h or x1000h) 100h out; the camera's heading word with it.
/// Then 9A6D0 at the location's marker 8 unless the block has one
/// (+22h), and the ground's height (14B45B) into +0Bh.
pub fn place_player(m: &mut Machine, h: &mut impl ButtonHooks, side: u32) -> Option<()> {
    let pos = m.r32(POSITION);
    let block = m.r32(0x19_5BDC);
    let loc = m.r32(0x19_5AC4);
    let w = |m: &Machine| m.r8(block.wrapping_add(0x20)) as u32;
    let d = |m: &Machine| m.r8(block.wrapping_add(0x21)) as u32;
    let lx = |m: &Machine| m.r32(loc.wrapping_add(7));
    let lz = |m: &Machine| m.r32(loc.wrapping_add(0xF));
    // x is written before z is read (a fault reading z leaves x placed)
    let facing = match side {
        0 | 1 => {
            m.w32(pos.wrapping_add(7), w(m).wrapping_shl(11).wrapping_add(lx(m)));
            m.w32(pos.wrapping_add(0xF), lz(m).wrapping_sub(0x100));
            Some(0)
        }
        2 | 3 => {
            m.w32(pos.wrapping_add(7), lx(m).wrapping_sub(0x100));
            m.w32(pos.wrapping_add(0xF), d(m).wrapping_shl(11).wrapping_add(lz(m)));
            Some(0x200)
        }
        4 | 5 => {
            m.w32(pos.wrapping_add(7), w(m).wrapping_shl(11).wrapping_add(lx(m)));
            m.w32(pos.wrapping_add(0xF), d(m).wrapping_shl(12).wrapping_add(lz(m)).wrapping_add(0x100));
            Some(0x400)
        }
        6 | 7 => {
            m.w32(pos.wrapping_add(7), w(m).wrapping_shl(12).wrapping_add(lx(m)).wrapping_add(0x100));
            m.w32(pos.wrapping_add(0xF), d(m).wrapping_shl(11).wrapping_add(lz(m)));
            Some(0x600)
        }
        _ => None,
    };
    if m.stopped() {
        return None;
    }
    if let Some(facing) = facing {
        let cam = m.r32(0x19_5A98);
        m.w16(cam.wrapping_add(3), facing);
        m.w16(pos.wrapping_add(3), m.r16(cam.wrapping_add(3)));
        if m.stopped() {
            return None;
        }
    }
    if m.r8(m.r32(0x19_5BDC).wrapping_add(0x22)) == 0 {
        let marker = m.r32(m.r32(0x19_5AC4).wrapping_add(0x3F));
        h.call(m, 0x9_A6D0, &[marker, 8]);
    }
    if m.stopped() {
        return None;
    }
    let pos = m.r32(POSITION);
    let (x, z) = (m.r32(pos.wrapping_add(7)), m.r32(pos.wrapping_add(0xF)));
    let y = h.call(m, 0x14_B45B, &[x, z]);
    let pos = m.r32(POSITION);
    m.w32(pos.wrapping_add(0xB), y);
    if m.stopped() { None } else { Some(()) }
}

/// A button's handler by its address, run as the port; false for one
/// that isn't the travel map's.
pub fn button(m: &mut Machine, h: &mut impl ButtonHooks, handler: u32, n: u32) -> Option<bool> {
    match handler {
        0x9_B2E2 => exit(m, h, n)?,
        0x9_BD31 => map_click(m, h)?,
        0x9_BEA6 => option(m, h, n)?,
        0x9_C229 | 0x9_C27F => cancel(m, h),
        0x9_C29C => teleport(m, h)?,
        0x9_C3E7 => begin(m, h)?,
        0x9_D487 => submap(m, h, n)?,
        0x9_D6F8 => where_am_i(m),
        0x9_D8BD => known_quarter(m, h)?,
        _ => return Some(false),
    }
    Some(true)
}
