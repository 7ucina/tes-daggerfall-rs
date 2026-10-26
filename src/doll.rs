//! The paper doll (char.c 58E15): the character's figure drawn at (x, y)
//! on the screen and kept for the inventory window - the background
//! (SCBG%02dI0.IMG, or WOLF00I0 / BOAR00I0.IMG for a werebeast) copied to
//! the screen and to the background buffer [147954] (whose address goes to
//! [CB24E], where the item drawer CD291 takes its FFh pixels from), the
//! body (BODY%d%dI%c.IMG, VAMP00I0... per race and sex) drawn
//! transparently, the face (FACE%d%dI0.CIF record [player +80h]; a
//! vampire's VAMP00I0.CIF, a werebeast's WERE0%dI0.IMG) and the worn items:
//! slots 0Ch..1Ah of the player's equipment whose item is of kind 6, 0Ch,
//! 2 or 3 sorted by their draw order (+42h, 5978F) into the list at
//! [199B50] (slots at [199B4C]) and drawn back to front (59909 / 595DF:
//! CD291, or the sprite C0700 for kind 1Ah/6, then the slot's colour into
//! the click mask [195B74] by CD262). The first item that is a hood or a
//! cloak's back (kind 6 sub 0Dh/0Eh, kind 0Ch sub 9/0Ah) is drawn twice,
//! once more from a copy on the stack with its order 0 and its picture
//! stepped back to its first frame (5E7FC). Last the figure is read back
//! into [195B64] (125 x 197 at x + C0h, y + 1) and the player's derived
//! values refreshed (4D195). All only when [1940D8] bit 8 is set (it is
//! cleared).
//!
//! The file loads (6CB53) and frees (A0024), the texture cache (135D00 /
//! 135E39) and 4D195 go through `DollHooks::call`.
use crate::machine::Machine;

/// Where the paper doll's state lives.
pub const FLAGS: u32 = 0x19_40D8;
pub const PLAYER: u32 = 0x19_5BE0;
pub const NAME: u32 = 0x19_03A4;
pub const BACK: u32 = 0x14_7954;
pub const BACK_AT: u32 = 0xC_B24E;
pub const LIST: u32 = 0x19_9B50;
pub const SLOTS: u32 = 0x19_9B4C;
pub const COPIES: u32 = 0x19_9B54;
pub const MASK: u32 = 0x19_5B74;
pub const FACE: u32 = 0x19_5B78;
pub const DOLL: u32 = 0x19_5B64;
pub const SHADES: u32 = 0x1A_A600;
const CHAR_C: u32 = 0x17_573C;
const WOLF: u32 = 0x17_5743;
const BOAR: u32 = 0x17_5750;
const SCBG: u32 = 0x17_575D;
const BODY: u32 = 0x17_576C;
const WERE: u32 = 0x17_577C;
const VAMP: u32 = 0x17_578A;
const FACES: u32 = 0x17_5797;
const FREED: u32 = 0x9797_9797;

pub trait DollHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

fn race(m: &Machine) -> u32 {
    m.r8(m.r32(PLAYER).wrapping_add(0x43)) as u32
}

fn sex(m: &Machine) -> u32 {
    (m.r16(m.r32(PLAYER).wrapping_add(0x40)) & 1) as u32
}

/// A0ED9 then the sprintf A0F5C into the name buffer.
fn name(m: &mut Machine, line: u32, fmt: u32, args: &[u32]) -> Option<()> {
    crate::heap::mc_site(m, CHAR_C, line);
    crate::printf::sprintf_args(m, NAME, fmt, args)?;
    if m.faulted() { None } else { Some(()) }
}

fn copy_name(m: &mut Machine, src: u32, line: u32) -> Option<()> {
    crate::cstring::strcpy_at(m, NAME, src, 0xA0, CHAR_C, line);
    if m.faulted() { None } else { Some(()) }
}

/// The body's last letter: '1' with [195BF8] bit 4, else '0'.
fn body_letter(m: &Machine) -> u32 {
    if m.r16(m.r32(0x19_5BF8)) & 4 != 0 { 0x31 } else { 0x30 }
}

/// A free of a picture that isn't 0 or already freed (the variable is then
/// set to the freed mark).
fn free(m: &mut Machine, h: &mut impl DollHooks, p: &mut u32, line: u32) -> Option<()> {
    if *p != 0 && *p != FREED {
        h.call(m, 0xA_0024, &[*p, CHAR_C, line]);
        *p = FREED;
    }
    if m.faulted() { None } else { Some(()) }
}

/// A picture's (x + dx, y + dy, w, h, pixels) as 144F68 / 144FB4 take them.
fn at(m: &Machine, p: u32, x: u32, y: u32) -> (i32, i32, i32, i32, u32) {
    (
        (m.r16(p) as u32).wrapping_add(x) as i32,
        (m.r16(p.wrapping_add(2)) as u32).wrapping_add(y) as i32,
        m.r16(p.wrapping_add(4)) as i32,
        m.r16(p.wrapping_add(6)) as i32,
        p.wrapping_add(0xC),
    )
}

/// 58E15: the paper doll at (x, y). `ebp` is the routine's frame (its
/// stack copy of an item lives at ebp - A8h).
pub fn paper_doll(m: &mut Machine, h: &mut impl DollHooks, x: u32, y: u32, ebp: u32) -> Option<()> {
    if m.r8(FLAGS) & 8 == 0 {
        return Some(());
    }
    let f = m.r8(FLAGS) & 0xF7;
    m.w8(FLAGS, f);
    let r = race(m);
    if r == 9 {
        copy_name(m, WOLF, 0x28)?;
    } else if r == 10 {
        copy_name(m, BOAR, 0x2A)?;
    } else {
        name(m, 0x2C, SCBG, &[r])?;
    }
    let mut p = h.call(m, 0x6_CB53, &[NAME, 0]);
    let (px, py, pw, ph, src) = at(m, p, x, y);
    crate::screen::blit(m, px, py, pw, ph, src)?;
    let back = m.r32(BACK);
    crate::cstring::memset_at(m, back, 0, 64000, CHAR_C, 0x30, 4);
    if m.faulted() {
        return None;
    }
    let screen = m.r32(crate::screen::SCREEN);
    m.w32(crate::screen::SCREEN, back);
    let (px, py, pw, ph, src) = at(m, p, x, y);
    crate::screen::blit(m, px, py, pw, ph, src)?;
    let back = m.r32(BACK);
    m.w32(BACK_AT, back);
    m.w32(crate::screen::SCREEN, screen);
    free(m, h, &mut p, 0x36)?;
    let work = m.r32(crate::image::WORK);
    m.w32(LIST, work.wrapping_add(64000));
    m.w32(SLOTS, work.wrapping_add(0xFBF4));
    let list = m.r32(LIST);
    crate::cstring::memset_at(m, list, 0, 0x70, CHAR_C, 0x3A, 4);
    let mask = m.r32(MASK);
    crate::cstring::memset_at(m, mask, 0, 0x6031, CHAR_C, 0x3B, 4);
    if m.faulted() {
        return None;
    }
    let r = race(m);
    if r == 10 {
        copy_name(m, BOAR, 0x3E)?;
    } else if r == 9 {
        copy_name(m, WOLF, 0x40)?;
    } else if r == 8 {
        let c = body_letter(m);
        let v = m.r8(m.r32(PLAYER).wrapping_add(0x1F2)) as u32;
        let s = sex(m);
        name(m, 0x42, BODY, &[s, v, c])?;
    } else {
        let c = body_letter(m);
        let s = sex(m);
        name(m, 0x44, BODY, &[s, r, c])?;
    }
    let mut p = h.call(m, 0x6_CB53, &[NAME, 0]);
    let (px, py, pw, ph, src) = at(m, p, x, y);
    crate::screen::picture(m, px, py, pw, ph, src)?;
    free(m, h, &mut p, 0x47)?;
    let mut count = m.r8(m.r32(PLAYER).wrapping_add(0x80)) as u32;
    let r = race(m);
    if r == 9 || r == 10 {
        count = 0;
        name(m, 0x4E, WERE, &[1u32.wrapping_sub(r.wrapping_sub(9))])?;
    } else if r == 8 {
        copy_name(m, VAMP, 0x52)?;
        count = if sex(m) != 0 { 0 } else { 8 };
        count = count.wrapping_add(m.r8(m.r32(PLAYER).wrapping_add(0x1F2)) as u32);
    } else {
        let s = sex(m);
        name(m, 0x57, FACES, &[s, r])?;
    }
    let mut faces = h.call(m, 0x6_CB53, &[NAME, 0]);
    let mut rec = faces;
    let mut k = 0i32;
    while k < count as i32 {
        let size = m.r16(rec.wrapping_add(0xA)) as u32;
        rec = rec.wrapping_add(size).wrapping_add(0xC);
        k += 1;
        if m.faulted() {
            return None;
        }
    }
    if race(m) < 9 {
        let (px, py, pw, ph, src) = at(m, rec, x, y);
        crate::screen::picture(m, px, py, pw, ph, src)?;
    }
    let size = (m.r16(rec.wrapping_add(0xA)) as u32).wrapping_add(0xC);
    let face = m.r32(FACE);
    crate::cstring::memcpy_at(m, face, rec, size, CHAR_C, 0x63, 4);
    if m.faulted() {
        return None;
    }
    if race(m) <= 8 {
        let local = ebp.wrapping_sub(0xA8);
        let mut copies = 0u32;
        let mut doubled = false;
        for slot in 0xCu32..=0x1A {
            let entry = m.r32(PLAYER);
            let item = m.r32(entry.wrapping_add(slot * 4).wrapping_add(0x16F));
            if m.faulted() {
                return None;
            }
            if item == 0 {
                continue;
            }
            let b = item.wrapping_add(0x47);
            let kind = m.r16(b.wrapping_add(0x20)) as u32;
            let sub = m.r16(b.wrapping_add(0x22)) as u32;
            if m.faulted() {
                return None;
            }
            if !(kind == 6 || kind == 0xC || kind == 2 || kind == 3) {
                continue;
            }
            if kind == 3 {
                let c = COPIES.wrapping_add(copies.wrapping_mul(0x6B));
                crate::cstring::memcpy_at(m, c, b, 0x6B, CHAR_C, 0x79, 4);
                if m.faulted() {
                    return None;
                }
                copies = copies.wrapping_add(1);
                insert(m, c, slot)?;
            } else {
                insert(m, b, slot)?;
            }
            if !doubled {
                crate::cstring::memcpy_at(m, local, b, 0x6B, CHAR_C, 0x80, 4);
                if m.faulted() {
                    return None;
                }
                if (kind == 6 && (sub == 0xD || sub == 0xE)) || (kind == 0xC && (sub == 9 || sub == 0xA)) {
                    doubled = true;
                    m.w8(local.wrapping_add(0x42), 0);
                    step_back(m, local);
                    if m.faulted() {
                        return None;
                    }
                    insert(m, local, slot)?;
                }
            }
        }
        draw_items(m, h, x, y)?;
    }
    free(m, h, &mut faces, 0x8F)?;
    let doll = m.r32(DOLL);
    crate::screen::read_back(m, x.wrapping_add(0xC0) as i32, y.wrapping_add(1) as i32, 0x7D, 0xC5, doll, 0)?;
    let s = m.r32(SHADES);
    m.w32(crate::image::SHADE, s);
    let a = m.r32(0x19_5AA0);
    h.call(m, 0x4_D195, &[a]);
    if m.faulted() { None } else { Some(()) }
}

/// 5978F: the item block `b` (worn in `slot`) into the draw list, before
/// the first entry whose order (+42h) isn't below its own. A kind-3 item
/// (a copy) first takes its picture one archive back when the player's
/// sex bit is set (unless the archive is 1B0h or 1B1h), and in slot 13h
/// one frame on with +2Ah bit 4, in slot 15h five places later in the
/// order.
fn insert(m: &mut Machine, b: u32, slot: u32) -> Option<()> {
    if m.r16(b.wrapping_add(0x20)) == 3 {
        let arch = m.r16(b.wrapping_add(0x32)) as u32 >> 7;
        if arch != 0x1B0 && arch != 0x1B1 && m.r16(m.r32(PLAYER).wrapping_add(0x40)) & 1 != 0 {
            let v = m.r16(b.wrapping_add(0x32)).wrapping_sub(0x80);
            m.w16(b.wrapping_add(0x32), v);
        }
        if slot == 0x13 {
            if m.r16(b.wrapping_add(0x2A)) & 4 != 0 {
                let v = m.r16(b.wrapping_add(0x32)).wrapping_add(1);
                m.w16(b.wrapping_add(0x32), v);
            }
        } else if slot == 0x15 && m.r16(b.wrapping_add(0x2A)) & 4 != 0 {
            let v = m.r8(b.wrapping_add(0x42)).wrapping_add(5);
            m.w8(b.wrapping_add(0x42), v);
        }
    }
    let mut k = 0u32;
    loop {
        let e = m.r32(m.r32(LIST).wrapping_add(k * 4));
        if m.faulted() {
            return None;
        }
        if e == 0 || m.r8(e.wrapping_add(0x42)) >= m.r8(b.wrapping_add(0x42)) {
            break;
        }
        k = k.wrapping_add(1);
    }
    let slots = m.r32(SLOTS);
    crate::cstring::memmove_at(m, slots.wrapping_add(k).wrapping_add(1), slots.wrapping_add(k), 0x1B, CHAR_C, 0xC9, 4);
    let list = m.r32(LIST);
    crate::cstring::memmove_at(
        m,
        list.wrapping_add(k * 4).wrapping_add(4),
        list.wrapping_add(k * 4),
        0x6C,
        CHAR_C,
        0xCA,
        4,
    );
    let list = m.r32(LIST);
    m.w32(list.wrapping_add(k * 4), b);
    let slots = m.r32(SLOTS);
    m.w8(slots.wrapping_add(k), slot as u8);
    if m.faulted() { None } else { Some(()) }
}

/// 5E7FC: the picture's record stepped back while the frame table
/// (185FFCh for kind 0Ch, else 18606Bh) has the same byte one before.
fn step_back(m: &mut Machine, b: u32) {
    let table: u32 = if m.r16(b.wrapping_add(0x20)) == 0xC { 0x18_5FFC } else { 0x18_606B };
    let mut u = (m.r16(b.wrapping_add(0x32)) & 0x7F) as u32;
    loop {
        let prev = u.wrapping_sub(1);
        if m.r8(table.wrapping_add(u)) != m.r8(table.wrapping_add(prev)) || m.faulted() {
            return;
        }
        let v = m.r16(b.wrapping_add(0x32)).wrapping_sub(1);
        m.w16(b.wrapping_add(0x32), v);
        u = prev;
    }
}

/// 59909: the draw list's items, each with its slot's colour + 40h.
fn draw_items(m: &mut Machine, h: &mut impl DollHooks, x: u32, y: u32) -> Option<()> {
    let mut k = 0u32;
    loop {
        let b = m.r32(m.r32(LIST).wrapping_add(k * 4));
        if m.faulted() {
            return None;
        }
        if b == 0 {
            return Some(());
        }
        let colour = (m.r8(m.r32(SLOTS).wrapping_add(k)) as u32).wrapping_add(0x40);
        draw_item(m, h, b, x, y, colour)?;
        k = k.wrapping_add(1);
    }
}

/// 595DF: one item's picture (archive +32h >> 7, record +32h & 7Fh,
/// through 135D00) at its own place offset by (x, y), shaded by table
/// [1AA600] + +38h x 100h - with the sprite C0700 (flags | 8000h) for kind
/// 1Ah sub 6, else CD291 - then its pixels into the click mask at its
/// place less (C0h, 1) in `colour`.
fn draw_item(m: &mut Machine, h: &mut impl DollHooks, b: u32, x: u32, y: u32, colour: u32) -> Option<()> {
    let shade = m.r32(SHADES).wrapping_add((m.r8(b.wrapping_add(0x38)) as u32) << 8);
    m.w32(crate::image::SHADE, shade);
    let id = m.r16(b.wrapping_add(0x32)) as u32;
    let mut rec = h.call(m, 0x13_5D00, &[id >> 7, id & 0x7F, 0xFFFF_FFFF]);
    if rec == 0 {
        h.call(m, 0x13_5E39, &[]);
        let id = m.r16(b.wrapping_add(0x32)) as u32;
        rec = h.call(m, 0x13_5D00, &[id >> 7, id & 0x7F, 0xFFFF_FFFF]);
    }
    let p = m.r32(rec.wrapping_add(0xC));
    if m.faulted() {
        return None;
    }
    let px = (m.r16(p) as i16 as i32 as u32).wrapping_add(x);
    let py = (m.r16(p.wrapping_add(2)) as i16 as i32 as u32).wrapping_add(y);
    let w = m.r16(p.wrapping_add(4)) as u32;
    let ht = m.r16(p.wrapping_add(6)) as u32;
    let data = p.wrapping_add(m.r32(p.wrapping_add(0xE)));
    if m.r16(b.wrapping_add(0x43)) as i16 == 0x1A && m.r16(b.wrapping_add(0x45)) as i16 == 6 {
        let flags = (m.r16(p.wrapping_add(8)) | 0x8000) as u32;
        match crate::image::sprite(m, px, py, w, ht, w, ht, flags, data)? {
            crate::image::Sprite::Done => {}
            crate::image::Sprite::Garbage => return None,
        }
    } else {
        item_draw(m, px, py, w, ht, data)?;
    }
    let dx = m.r16(p).wrapping_sub(0xC0) as i16 as i32;
    let dy = m.r16(p.wrapping_add(2)).wrapping_sub(1) as i16 as i32;
    let dst = m.r32(MASK).wrapping_add(dx.wrapping_add(dy.wrapping_mul(0x7D)) as u32);
    let work = m.r32(crate::image::WORK);
    if m.faulted() {
        return None;
    }
    mask(m, dst, w, ht, work, colour)
}

/// CD291: a picture (its rows unpacked by C0A36 into the work buffer, 100h
/// apart) onto the screen at (x, y), unclipped, 140h a row: 0 is clear,
/// FFh takes the background buffer's pixel ([CB24E] at the same offset),
/// any other the shade table's ([195B80] with its low byte the pixel). A
/// width or height of 0 counts 2^32.
pub fn item_draw(m: &mut Machine, x: u32, y: u32, w: u32, ht: u32, pic: u32) -> Option<()> {
    m.w16(0xC_0606, w as u16);
    m.w16(0xC_0608, ht as u16);
    let row0 = m.r32(y.wrapping_mul(4).wrapping_add(crate::screen::ROWS));
    let mut edi = row0.wrapping_add(x).wrapping_add(m.r32(crate::screen::SCREEN));
    m.w32(0xC_060E, pic);
    if m.faulted() {
        return None;
    }
    crate::image::unpack_rows(m)?;
    let mut esi = m.r32(crate::image::WORK);
    let table = m.r32(crate::image::SHADE) & 0xFFFF_FF00;
    let mut rows = ht;
    loop {
        let (mut d, mut s) = (edi, esi);
        let mut n = w;
        loop {
            let al = m.r8(s);
            s = s.wrapping_add(1);
            if al != 0 {
                let v = if al == 0xFF {
                    let off = d.wrapping_sub(m.r32(crate::screen::SCREEN));
                    m.r8(off.wrapping_add(m.r32(BACK_AT)))
                } else {
                    m.r8(table | al as u32)
                };
                m.w8(d, v);
            }
            d = d.wrapping_add(1);
            if m.faulted() {
                return None;
            }
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        edi = edi.wrapping_add(0x140);
        esi = esi.wrapping_add(0x100);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(());
        }
    }
}

/// CD262: `colour` wherever the work rows (`src`, 100h apart) are non-zero,
/// into `dst` (7Dh a row), `w` x `ht` (0 counts 2^32).
pub fn mask(m: &mut Machine, dst: u32, w: u32, ht: u32, src: u32, colour: u32) -> Option<()> {
    let (mut d, mut s) = (dst, src);
    let mut rows = ht;
    loop {
        let (mut dd, mut ss) = (d, s);
        let mut n = w;
        loop {
            if m.r8(ss) != 0 {
                m.w8(dd, colour as u8);
            }
            ss = ss.wrapping_add(1);
            dd = dd.wrapping_add(1);
            if m.faulted() {
                return None;
            }
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        s = s.wrapping_add(0x100);
        d = d.wrapping_add(0x7D);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(());
        }
    }
}
