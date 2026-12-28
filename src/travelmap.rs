//! The travel map's screen (travel.c 9AC43): when open (9A993, a hook)
//! the background [195BE8], the region labels (9D764), on a region's map
//! the map [1AA668] (plain with the border MBRD00I0, or zoomed 4x, 9D5AC)
//! and the sub-map buttons; then either the travel dialog (9C00A: the
//! options, gold, fare, days and destination) or the name under the
//! mouse (9BAC1, the nearest known location 9C860) and the found place
//! blinking (the whole map's region in colour F4h, CDD6C; on a region's
//! map cross hairs, XnGine's lines 1532B4). Then the screen's input: a
//! place found by name (9CACB) after the find prompt (9C73D), the
//! journey's question when its moment comes, the find key, and the
//! buttons the mouse is strictly inside (their handlers are hooks; the
//! find button's is 9C73D itself).
use crate::attack::across;
use crate::cstring::{memcpy_at, strlen, strnicmp, strcpy_at};
use crate::heap::mc_site;
use crate::input::key_pressed;
use crate::machine::Machine;
use crate::printf::{itoa, sprintf_args};
use crate::screen::{self, text_centred_in, text_in};
use crate::travel::{self, LOCATIONS, LOCATION_COUNT, LOCATION_NAMES, MAP_FLAGS, OPTIONS, SELECTED};
use crate::xnline::{self, line_to};

/// The travel map's hooks: opening it, the messages and the journey's
/// question, planning the journey (9CC3F, travel.rs), the buttons'
/// handlers, and the find prompt's sound, input field and message box.
pub trait MapHooks {
    /// 9A993: open the map (`forced` 0: only if it is already up); 1
    /// while it is open.
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32;
    /// 3F09F: message `id`.
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32);
    /// 7DDC9: the yes/no question `id` (the answer in [196271]).
    fn question(&mut self, m: &mut Machine, id: u32);
    /// 9CC3F: plan the journey to the selected place.
    fn plan(&mut self, m: &mut Machine);
    /// A button's handler, called with its number.
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// 142790 (XnGine): before the prompt.
    fn flush(&mut self, m: &mut Machine);
    /// 8C566: the input field `buf` (`n` long) for the message box.
    fn field(&mut self, m: &mut Machine, buf: u32, n: u32);
    /// 3EC2A: the message box with `s`.
    fn message_box(&mut self, m: &mut Machine, s: u32, kind: u32);
    /// The spin at `at` ([`KEY_TYPED`], [`KEY_FOUND`]) while Enter is
    /// down: the keyboard interrupt lets it go. Left down (the default)
    /// the original spins for ever.
    fn release_key(&mut self, _: &mut Machine, _at: u32) {}
}

/// 9AC43's spins on [142324] (Enter): before the typed name is looked up,
/// and once its place is found.
pub const KEY_TYPED: u32 = 0x9_AF85;
pub const KEY_FOUND: u32 = 0x9_B0F6;

pub const BACKGROUND: u32 = 0x19_5BE8;
/// The region shown (signed byte; 0 the whole map), zoomed, the dialog
/// up, a name typed at the prompt.
pub const REGION: u32 = 0x19_0CE4;
pub const DIALOG: u32 = 0x19_0CE5;
pub const TYPED: u32 = 0x19_0CE7;
pub const ZOOMED: u32 = 0x19_0CE8;
/// The zoomed view's corner (words, in map pixels).
pub const ZOOM_X: u32 = 0x19_0D64;
pub const ZOOM_Y: u32 = 0x19_0D66;
/// When the blinking began (ticks).
pub const BLINK_START: u32 = 0x19_0CAC;
/// The region's map (an IMG record) and the border (a picture record).
pub const MAP: u32 = 0x1A_A668;
pub const BORDER: u32 = 0x1A_A670;
/// The sub-maps: how many (byte), which shown (bits), their buttons
/// (picture records: second off/on at 1AA654/1AA658, third at
/// 1AA64C/1AA650) and their origins (a table of word pairs).
pub const SUBMAPS: u32 = 0x1A_A6A4;
pub const SUBMAP: u32 = 0x1A_A6A5;
pub const SUBMAP_ORIGINS: u32 = 0x1A_A684;
/// The whole map's picture (its regions in colours 80h..BFh), the
/// dialog's picture record, the labels' pictures (lit, dim), the label
/// strip.
pub const WHOLE_MAP: u32 = 0x1A_A66C;
pub const DIALOG_PIC: u32 = 0x1A_A6A0;
pub const LABELS: u32 = 0x1A_A65C;
pub const STRIP: u32 = 0x19_5B5C;
/// The dialog's kind (100: teleport).
pub const KIND: u32 = 0x1A_A6A6;
/// The found place's cross hairs (x; -1 none, y) and when its journey
/// question comes (ticks; 0 none).
pub const MARK_X: u32 = 0x1A_A688;
pub const MARK_Y: u32 = 0x1A_A68C;
pub const ASK_AT: u32 = 0x1A_A694;
/// The name typed at the prompt, the text buffer, the "nothing here"
/// text.
pub const NAME: u32 = 0x19_0FE4;
pub const TEXT: u32 = 0x19_03A4;
pub const NOTHING: u32 = 0x1A_A664;
/// The regions known (bits), each region's bit number (by its index in
/// the location's +4 bits 25..29).
pub const KNOWN: u32 = 0x17_88E3;
pub const REGION_BIT: u32 = 0x18_8782;
/// Each region's map origin (word pairs, map pixels).
pub const ORIGINS: u32 = 0x18_8898;
pub const BUTTONS: u32 = 0x18_87A0;
pub const DIALOG_BUTTONS: u32 = 0x18_87F4;
/// The option markers' places (word pairs, 8 bytes apart).
pub const MARKERS: u32 = 0x18_886C;
pub const TICKS: u32 = 0x46C;
const TRAVEL_C: u32 = 0x17_743D;
const REGION_NAMES: u32 = 0x18_37E4;
const COLOUR_NAMES: u32 = 0x18_35E8;
const KEY_WAIT: u32 = 0x14_2324;

fn sb(m: &Machine, a: u32) -> i32 {
    m.r8(a) as i8 as i32
}

fn sw(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

/// 144F68 with a picture record's x, y, width and height words.
fn blit_record(m: &mut Machine, rec: u32) -> Option<()> {
    let w = |m: &Machine, i: u32| m.r16(rec.wrapping_add(2 * i)) as i32;
    screen::blit(m, w(m, 0), w(m, 1), w(m, 2), w(m, 3), rec.wrapping_add(0xC))
}

/// 9D764: the label strip (the whole map's half of it at row BAh, a
/// region's at AFh), then the four labels row by row from the lit or dim
/// picture (lit when the region bit is known), 63h or 50h wide.
pub fn labels(m: &mut Machine) -> Option<()> {
    let strip = m.r32(STRIP);
    if m.r8(REGION) == 0 {
        screen::blit(m, 3, 0xBA, 0x2D, 0xB, strip.wrapping_add(0x1EF))?;
    } else {
        screen::blit(m, 3, 0xAF, 0x2D, 0x16, strip)?;
    }
    for i in 0..4u32 {
        let dim = (m.r8(KNOWN) as u32 & (1 << i) == 0) as u32;
        let w = if i & 1 != 0 { 0x50 } else { 0x63 };
        let x = sw(m, 0x18_8790 + 2 * i);
        for r in 0..0xBi32 {
            let y = sw(m, 0x18_8798 + 2 * i).wrapping_add(r);
            let src = (y.wrapping_sub(0xAF).wrapping_mul(0xB3) as u32)
                .wrapping_add(m.r32(LABELS + 4 * dim))
                .wrapping_add(x.wrapping_sub(0x32) as u32);
            let dst = m.r32(screen::SCREEN).wrapping_add(y.wrapping_mul(0x140) as u32).wrapping_add(x as u32);
            memcpy_at(m, dst, src, w, TRAVEL_C, 0x4C6, 4);
            if m.stopped() {
                return None;
            }
        }
    }
    Some(())
}

/// 9D5AC: the map at `src` zoomed 4x into `dst`: 28h rows of 50h pixels
/// from the corner [190D64], [190D66], each pixel 4 x 4 (CDD49).
pub fn zoom(m: &mut Machine, dst: u32, src: u32) -> Option<()> {
    let src = src.wrapping_add((sw(m, ZOOM_Y).wrapping_mul(0x140)) as u32).wrapping_add(sw(m, ZOOM_X) as u32);
    m.guard(|m| {
        for r in 0..0x28u32 {
            let s = src.wrapping_add(r * 0x140);
            let d = dst.wrapping_add(r * 0x500);
            for k in 0..4u32 {
                for i in 0..0x50u32 {
                    let b = m.r8(s.wrapping_add(i));
                    for j in 0..4 {
                        m.w8(d.wrapping_add(k * 0x140 + 4 * i + j), b);
                    }
                    if m.stopped() {
                        return;
                    }
                }
            }
        }
    })?;
    if m.stopped() { None } else { Some(()) }
}

/// CDD6C: every pixel of `map` in colour `c` set to F4h on `dst`, `n`
/// bytes.
pub fn blink(m: &mut Machine, map: u32, dst: u32, c: u8, n: u32) -> Option<()> {
    m.guard(|m| {
        for i in 0..n {
            if m.r8(map.wrapping_add(i)) == c {
                m.w8(dst.wrapping_add(i), 0xF4);
            }
            if m.stopped() {
                return;
            }
        }
    })?;
    if m.stopped() { None } else { Some(()) }
}

/// The map's origin (world units): the region's, or the shown sub-map's
/// when the region has two or more.
fn origin(m: &Machine) -> (u32, u32) {
    let (x, y) = if m.r8(SUBMAPS) < 2 {
        let at = ORIGINS.wrapping_add((sb(m, REGION) as u32).wrapping_mul(4));
        (sw(m, at), sw(m, at.wrapping_add(2)))
    } else {
        let at = m.r32(SUBMAP_ORIGINS).wrapping_add(m.r8(SUBMAP) as u32 * 4);
        (sw(m, at), sw(m, at.wrapping_add(2)))
    };
    ((x as u32).wrapping_shl(15), (0x1F3i32.wrapping_sub(y) as u32).wrapping_shl(15))
}

/// A location's map pixel from the origin (unsigned shifts).
fn pixel(m: &Machine, rec: u32, (ox, oz): (u32, u32)) -> (u32, u32) {
    let x = (m.r32(rec + 4) & 0x1FF_FFFF).wrapping_sub(ox) >> 15;
    let z = (m.r32(rec + 8) & 0xFF_FFFF).wrapping_sub(oz).wrapping_neg() >> 15;
    (x, z)
}

/// Whether the location's region is known.
fn region_known(m: &Machine, rec: u32) -> bool {
    let n = (m.r32(rec + 4) & 0x3FFF_FFFF) >> 25;
    let bit = m.r8(REGION_BIT + n) as u32 & 0x1F;
    m.r8(KNOWN) as u32 & (1 << bit) != 0
}

/// A location shown on the map unless the whole map is known: known
/// (+7 bit 40h) and not hidden (80h).
fn shown(m: &Machine, rec: u32) -> bool {
    let f = m.r8(rec + 7);
    f & 0x40 != 0 && f & 0x80 == 0
}

/// The two small regions (3Eh and 14h) drawn at 4x.
fn small(m: &Machine) -> bool {
    let r = sb(m, REGION);
    r == 0x3E || r == 0x14
}

/// 9C860: the location under the mouse on a region's map: none while a
/// journey question waits or below the map; else the first shown
/// location in a known region within 2 of the mouse's map pixel (C7FD9),
/// its index noted at [1889BD] and [1889C1], or -1 there if none comes
/// that near. (A negative count runs no loop and finds location 0.)
pub fn pick(m: &mut Machine) -> u32 {
    if m.r32(ASK_AT) != 0 || sw(m, 0x12_AC06) > 0xAB {
        return u32::MAX;
    }
    let (mx, my) = (sw(m, 0x12_AC04), sw(m, 0x12_AC06));
    let (mut cx, mut cz) = if m.r8(ZOOMED) != 0 {
        ((mx >> 2).wrapping_add(sw(m, ZOOM_X)), (my.wrapping_sub(0xC) >> 2).wrapping_add(sw(m, ZOOM_Y)))
    } else {
        (mx, my.wrapping_sub(0xC))
    };
    let o = origin(m);
    if small(m) {
        cz = (cz >> 2).wrapping_add(2);
        cx = (cx >> 2).wrapping_add(2);
    }
    let count = m.r32(LOCATION_COUNT) as i32;
    let mut rec = m.r32(LOCATIONS);
    let mut best = 0x7FFFi32;
    let mut i = 0i32;
    while i < count {
        if region_known(m, rec) && (m.r8(MAP_FLAGS) & 8 != 0 || shown(m, rec)) {
            let (x, z) = pixel(m, rec, o);
            let d = across(x, z, cx as u32, cz as u32) as i32;
            if d < best {
                best = d;
            }
            if best < 2 {
                break;
            }
        }
        i = i.wrapping_add(1);
        rec = rec.wrapping_add(0x11);
    }
    let found = if i == count { u32::MAX } else { i as u32 };
    m.w32(SELECTED, found);
    m.w32(0x18_89C1, found);
    found
}

/// 9BAC1: on the map (mouse above row ACh), the name under the mouse at
/// the top: on the whole map the region of the pixel's colour (80h..BFh,
/// else nothing); on a region's map the location picked - "region :
/// place" when its region is known and (unless the whole map is) it is
/// shown, else the "nothing" text [1AA664].
pub fn hover(m: &mut Machine) -> Option<()> {
    if sw(m, 0x12_AC06) > 0xAB {
        return Some(());
    }
    if m.r8(REGION) == 0 {
        let at = (sw(m, 0x12_AC06).wrapping_mul(0x140)).wrapping_add(sw(m, 0x12_AC04)) as u32;
        let c = m.guard(|m| m.r8(m.r32(WHOLE_MAP).wrapping_add(at)))?;
        if m.stopped() {
            return None;
        }
        if !(0x80..=0xBF).contains(&c) {
            return Some(());
        }
        mc_site(m, TRAVEL_C, 0x232);
        let name = m.r32(COLOUR_NAMES + 4 * c as u32);
        sprintf_args(m, TEXT, 0x17_745D, &[name])?;
    } else {
        let i = pick(m);
        if i == u32::MAX {
            strcpy_at(m, TEXT, m.r32(NOTHING), 0xA0, TRAVEL_C, 0x22A);
        } else {
            let rec = m.r32(LOCATIONS).wrapping_add(i.wrapping_mul(0x11));
            let all = m.r8(MAP_FLAGS) & 8 != 0;
            let named = if all {
                region_known(m, rec)
            } else {
                let f = m.r8(rec + 7);
                !(f & 0x40 == 0 && f & 0x80 != 0) && region_known(m, rec)
            };
            if named {
                mc_site(m, TRAVEL_C, if all { 0x21D } else { 0x224 });
                let place = i.wrapping_shl(5).wrapping_add(m.r32(LOCATION_NAMES)).wrapping_add(4);
                let region = m.r32(REGION_NAMES.wrapping_add((sb(m, REGION) as u32).wrapping_mul(4)));
                sprintf_args(m, TEXT, 0x17_7455, &[region, place])?;
            } else {
                strcpy_at(m, TEXT, m.r32(NOTHING), 0xA0, TRAVEL_C, if all { 0x21F } else { 0x226 });
            }
        }
        if m.stopped() {
            return None;
        }
    }
    if m.r8(TEXT) != 0 {
        text_centred_in(m, TEXT, 0xA0, 2, 0x91, 0x9C)?;
    }
    Some(())
}

/// The selected place's name into the text buffer (A0AD9).
fn place_name(m: &mut Machine, line: u32) -> Option<()> {
    let s = m.r32(SELECTED).wrapping_shl(5).wrapping_add(m.r32(LOCATION_NAMES)).wrapping_add(4);
    strcpy_at(m, TEXT, s, 0xA0, TRAVEL_C, line);
    if m.stopped() { None } else { Some(()) }
}

/// 9C00A: the travel dialog: its picture; teleporting, the place's name
/// in the middle; else the chosen options' markers (4 x 4 in C7h), the
/// gold carried, the fare (9D61E), the days (the journey's minutes /
/// 5A0h + 1) and the place's name at the top.
pub fn dialog(m: &mut Machine) -> Option<()> {
    blit_record(m, m.r32(DIALOG_PIC))?;
    if m.r8(KIND) == 0x64 {
        place_name(m, 0x28E)?;
        return text_centred_in(m, TEXT, 0xA0, 0x4A, 0x91, 0x9C);
    }
    m.w8(screen::COLOUR, 0xC7);
    for i in 0..6u32 {
        if m.r16(OPTIONS) as u32 & (1 << i) != 0 {
            let (x, y) = (sw(m, MARKERS + 8 * i), sw(m, MARKERS + 8 * i + 2));
            screen::fill(m, x, y, 4, 4)?;
        }
    }
    let gold = m.r32(m.r32(travel::PLAYER).wrapping_add(0x85));
    itoa(m, gold, TEXT, 10);
    text_in(m, TEXT, 0x94, 0x61, 0x91, 0x9C)?;
    let fare = travel::journey_fare(m);
    crate::text::utoa(m, fare, TEXT);
    text_in(m, TEXT, 0x75, 0x6B, 0x92, 0x9C)?;
    let days = (m.r32(travel::JOURNEY) as i32 / 0x5A0).wrapping_add(1);
    itoa(m, days as u32, TEXT, 10);
    text_in(m, TEXT, 0x81, 0x75, 0x91, 0x9C)?;
    place_name(m, 0x29C)?;
    text_centred_in(m, TEXT, 0xA0, 2, 0x91, 0x9C)
}

/// 9C73D: the find prompt (with a button down and [196279] clear, on a
/// region's map): unzoomed, a sound, "Enter name of place" in the work
/// buffer at 55000 (its second 0 after it), the input field and the
/// message box; a leading "the " is cut from the name. Then a name is
/// typed ([190CE7]).
pub fn prompt(m: &mut Machine, h: &mut impl MapHooks) -> Option<()> {
    if m.r8(0x12_AC00) & 1 == 0 || m.r8(0x19_6279) & 1 != 0 || m.r8(REGION) == 0 {
        return Some(());
    }
    m.w8(ZOOMED, 0);
    let source = m.r32(0x19_5AA4);
    h.sound(m, 0xCB, source, 0x6E);
    m.w8(screen::COLOUR, 0x91);
    h.flush(m);
    let buf = m.r32(0x19_5C44).wrapping_add(55000);
    mc_site(m, TRAVEL_C, 0x327);
    let what = m.r32(0x18_46F4);
    sprintf_args(m, buf, 0x17_7460, &[what])?;
    let n = strlen(m, buf);
    m.w8(n.wrapping_add(buf).wrapping_add(1), 0);
    m.w8(NAME, 0);
    h.field(m, NAME, 0x20);
    h.message_box(m, buf, 2);
    if m.stopped() {
        return None;
    }
    if strnicmp(m, 0x17_748E, NAME, 4) == 0 {
        let n = strlen(m, NAME).wrapping_add(1);
        memcpy_at(m, NAME, NAME + 4, n, TRAVEL_C, 0x32C, 0x800);
    }
    m.w8(TYPED, 1);
    if m.stopped() { None } else { Some(()) }
}

/// The original spins at `at` on [142324] (the keyboard interrupt clears
/// it): let go by the hook, else stopped as a bound here.
fn key_wait(m: &mut Machine, h: &mut impl MapHooks, at: u32) -> Option<()> {
    if m.r8(KEY_WAIT) != 0 {
        h.release_key(m, at);
    }
    if m.r8(KEY_WAIT) != 0 {
        m.bound_stop();
        return None;
    }
    Some(())
}

/// The button table's entries the mouse is strictly inside, their
/// handlers run (the find button's 9C73D for real).
fn buttons(m: &mut Machine, h: &mut impl MapHooks, table: u32, n: u32) -> Option<()> {
    for i in 0..n {
        let b = table + i * 0xC;
        let (x, y) = (m.r16(0x12_AC04) as i16, m.r16(0x12_AC06) as i16);
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
            let handler = m.r32(b + 8);
            if handler == 0x9_C73D {
                prompt(m, h)?;
            } else {
                h.button(m, handler, i);
            }
            if m.stopped() {
                return None;
            }
        }
    }
    Some(())
}

/// 9AC43: the travel map's frame.
pub fn frame(m: &mut Machine, h: &mut impl MapHooks) -> Option<()> {
    if h.open(m, 0) == 0 {
        return Some(());
    }
    let (scr, back) = (m.r32(screen::SCREEN), m.r32(BACKGROUND));
    memcpy_at(m, scr, back, 0xFA00, TRAVEL_C, 0xC6, 4);
    if m.stopped() {
        return None;
    }
    labels(m)?;
    if m.r8(REGION) != 0 {
        let (scr, map) = (m.r32(screen::SCREEN).wrapping_add(0xF00), m.r32(MAP).wrapping_add(0xC));
        if m.r8(ZOOMED) != 0 {
            zoom(m, scr, map)?;
        } else {
            memcpy_at(m, scr, map, 0xC800, TRAVEL_C, 0xD0, 4);
            if m.stopped() {
                return None;
            }
            let rec = m.r32(BORDER);
            let w = |m: &Machine, i: u32| m.r16(rec.wrapping_add(2 * i)) as i32;
            screen::picture(m, w(m, 0), w(m, 1), w(m, 2), w(m, 3), rec.wrapping_add(0xC))?;
        }
        let n = m.r8(SUBMAPS);
        if n > 1 {
            let at = if m.r8(SUBMAP) & 1 == 0 { 0x1A_A654 } else { 0x1A_A658 };
            blit_record(m, m.r32(at))?;
            if n > 2 {
                let at = if m.r8(SUBMAP) & 2 == 0 { 0x1A_A64C } else { 0x1A_A650 };
                blit_record(m, m.r32(at))?;
            }
        }
    }
    if m.r8(DIALOG) != 0 {
        dialog(m)?;
        m.w32(BLINK_START, m.r32(TICKS));
    }
    if m.r8(DIALOG) == 0 {
        hover(m)?;
        if m.r32(MARK_X) != u32::MAX && m.r8(ZOOMED) == 0 {
            if m.r32(TICKS).wrapping_sub(m.r32(BLINK_START)) > 0x32 {
                m.w32(MARK_X, u32::MAX);
            } else if m.r8(TICKS) & 8 != 0 {
                if m.r8(REGION) != 0 {
                    m.w8(screen::COLOUR, 0xF4);
                    m.w16(xnline::PEN_X, m.r16(MARK_X));
                    m.w16(xnline::PEN_Y, 0xC);
                    line_to(m, sw(m, MARK_X), 0xAC)?;
                    m.w16(xnline::PEN_X, 0);
                    m.w16(xnline::PEN_Y, m.r16(MARK_Y));
                    line_to(m, 0x140, sw(m, MARK_Y))?;
                } else {
                    let c = m.r8(0x19_6268).wrapping_add(0x80);
                    let (map, scr) = (m.r32(WHOLE_MAP), m.r32(screen::SCREEN));
                    blink(m, map, scr, c, 0xFA00)?;
                }
            }
        }
    }
    if m.r8(0x19_6274) != 0x13 {
        return Some(());
    }
    if m.r8(TYPED) != 0 {
        key_wait(m, h, KEY_TYPED)?;
        key_pressed(m, 0x1C);
        m.w8(TYPED, 0);
        let i = travel::find_location(m, NAME);
        if i == u32::MAX {
            h.message(m, 0xD, 1);
        } else {
            let rec = m.r32(LOCATIONS).wrapping_add(i.wrapping_mul(0x11));
            let (mut x, mut z) = pixel(m, rec, origin(m));
            if small(m) {
                x = x.wrapping_shl(2).wrapping_sub(2);
                z = z.wrapping_shl(2).wrapping_sub(6);
            }
            m.w32(MARK_X, x);
            m.w32(MARK_Y, z.wrapping_add(0xD));
            m.w32(BLINK_START, m.r32(TICKS));
            m.w32(SELECTED, i);
            m.w32(0x19_5DB0, i.wrapping_shl(5).wrapping_add(m.r32(LOCATION_NAMES)).wrapping_add(4));
            m.w32(ASK_AT, m.r32(TICKS).wrapping_add(0x18));
            key_wait(m, h, KEY_FOUND)?;
            key_pressed(m, 0x1C);
        }
    }
    if m.r32(ASK_AT) != 0 && m.r32(TICKS) > m.r32(ASK_AT) {
        m.w32(ASK_AT, 0);
        h.question(m, 0x1F);
        if m.r8(0x19_6271) == 1 {
            h.plan(m);
        } else {
            m.w32(BLINK_START, m.r32(TICKS));
        }
    }
    if m.r8(DIALOG) != 0 {
        return buttons(m, h, DIALOG_BUTTONS, 10);
    }
    if key_pressed(m, 0x21) != 0 {
        m.w8(0x12_AC00, 1);
        m.w8(0x19_6279, 0);
        prompt(m, h)?;
        m.w8(0x12_AC00, 0);
        return Some(());
    }
    buttons(m, h, BUTTONS, 7)
}
