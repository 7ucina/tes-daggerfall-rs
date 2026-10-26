//! icons.c's magic-item list: the screen the "use magic item" icon opens
//! (5D74A), its frame (5D876) and its closing (5D97C). The player's items
//! that can be used (5D5A5, visited by 8E3F7 over the player's tree) are
//! listed in the pick list 1A9AB8 by name (%it, or %po for a filled soul
//! gem) and noted at 190DE4; the frame puts back the screen saved when it
//! opened, draws MAIN02I0.IMG over it and runs the list, a choice closing
//! the screen and using the item (94FA8, a hook).
use crate::cstring;
use crate::heap;
use crate::input;
use crate::machine::Machine;
use crate::picklist::{self, PickHooks};
use crate::screen;
use crate::text::{self, TextHooks};

/// What the screen reaches by address: 6CB53 (a file loaded: its name and
/// 0; the block returned), 94FA8 (the chosen item used), 12B136 (the mouse
/// polled while a button is held), the spin at SPIN while escape is down
/// (each standing for the interrupt letting go: left held the original
/// waits for ever), and 144E84 (a drawn list's pictures; this list is
/// never drawn). The text expander's hooks for the items' names.
pub trait IconsHooks: TextHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The pick list and its geometry as 5D74A sets it up.
pub const LIST: u32 = 0x1A_9AB8;
/// The items listed (a word count, the objects' addresses).
pub const COUNT: u32 = 0x19_0D64;
pub const ITEMS: u32 = 0x19_0DE4;
/// The item chosen, for 94FA8.
pub const CHOSEN: u32 = 0x1A_A55C;
/// The picture (MAIN02I0.IMG: x, y, width, height words, the bytes from
/// +0Ch) and the screen saved under it.
pub const PICTURE: u32 = 0x19_5D64;
pub const SAVED: u32 = 0x19_9D68;
/// Bit 5: the screen is up.
pub const FLAGS: u32 = 0x19_40D4;
const FLAGS2: u32 = 0x19_40D8;
const SHOWN: u32 = 0x19_6272;
const PAUSED: u32 = 0x18_7CA8;
const ICONS_C: u32 = 0x17_5898;
const NAME: u32 = 0x17_58A8;
/// The item formats: "%po" (a soul gem's prisoner) and "%it".
const FORMAT_SOUL: u32 = 0x17_58A0;
const FORMAT_ITEM: u32 = 0x17_58A4;
/// The text the names are expanded into.
const LINE: u32 = 0x19_0B44;
/// The expander's item and soul.
const ITEM: u32 = 0x19_5A80;
const SOUL: u32 = 0x19_5ACC;
/// The player's object, its equipment slots (four looked at) and the
/// object items held in a container are not counted under.
const PLAYER: u32 = 0x19_5AA0;
const SLOTS: u32 = 0x19_59EC;
const NOT_UNDER: u32 = 0x19_59E8;
const MOUSE: u32 = 0x12_AC00;
const ESCAPE: u32 = input::KEYS + 1;
const FREED: u32 = 0x9797_9797;
/// The spin on escape still down (5D911).
pub const SPIN: u32 = 0x5_D911;
/// 12B136, the mouse polled until its buttons are let go.
pub const POLL: u32 = 0x12_B136;

struct Pick<'a, H>(&'a mut H);

impl<H: IconsHooks> PickHooks for Pick<'_, H> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        self.0.call(m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

/// How deep the item walk recurses before it counts as the original's
/// stack running out (object.rs's bound).
const WALK_DEPTH: u32 = crate::object::WALK_DEPTH;

/// 8E3F7 with 5D5A5: `p` and its siblings, each after its children.
fn walk(m: &mut Machine, h: &mut impl IconsHooks, p: u32, depth: u32) -> Option<()> {
    if depth > WALK_DEPTH {
        m.r8(crate::machine::MEM_TOP);
        return None;
    }
    let mut o = p;
    while o != 0 {
        let next = m.r32(o + 0x37);
        let child = m.r32(o + 0x3F);
        if m.faulted() {
            return None;
        }
        if child != 0 {
            walk(m, h, child, depth + 1)?;
        }
        visit(m, h, o)?;
        o = next;
    }
    Some(())
}

/// CE44C over the four slots: is `v` there?
fn in_slots(m: &Machine, v: u32) -> bool {
    (0..4).any(|k| m.r32(SLOTS + 4 * k) == v)
}

/// 5D5A5: an item (kind 2) not held under an equipped container, not in
/// [1959E8], that can be used - a filled soul gem (+67h, +69h both 1 and
/// its child's kind 1Fh) or one of its ten uses (words at +8Ah, 4 apart,
/// up to an FFFFh) at 0 - is named into the list and noted.
fn visit(m: &mut Machine, h: &mut impl IconsHooks, o: u32) -> Option<()> {
    if m.r8(o) != 2 {
        return Some(());
    }
    let mut up = m.r32(o + 0x43);
    while up != 0 && !in_slots(m, up) {
        up = m.r32(up + 0x43);
        if m.faulted() {
            return None;
        }
    }
    if up != 0 || m.r32(o + 0x43) == m.r32(NOT_UNDER) {
        return Some(());
    }
    let rec = o + 0x47;
    let child = m.r32(o + 0x3F);
    let mut kind = 0;
    if m.r16(rec + 0x20) == 1 && m.r16(rec + 0x22) == 1 && child != 0 && m.r8(child) == 0x1F {
        kind = 2;
    } else if m.r16(rec + 0x43) == 0xFFFF {
        return Some(());
    }
    if kind == 0 {
        for i in 0..10 {
            let w = m.r16(rec + 4 * i + 0x43);
            if w == 0xFFFF {
                break;
            }
            if w == 0 {
                kind = 1;
            }
        }
    }
    if m.faulted() {
        return None;
    }
    if kind == 0 {
        return Some(());
    }
    m.w32(ITEM, rec);
    if kind == 2 {
        m.w32(SOUL, m.r32(o + 0x3F).wrapping_add(0x47));
        text::expand(m, h, FORMAT_SOUL, LINE)?;
    } else {
        text::expand(m, h, FORMAT_ITEM, LINE)?;
    }
    picklist::add(m, LIST, LINE, 0);
    let n = m.r16(COUNT);
    m.w16(COUNT, n.wrapping_add(1));
    m.w32(ITEMS.wrapping_add((n as i16 as i32 as u32).wrapping_mul(4)), o);
    (!m.faulted()).then_some(())
}

/// 5D74A: the list set up (at 64h, 9Fh, A6h x 22h; arrows at 58h, 9Fh and
/// 58h, B3h; no bar), the player's usable items listed; none: the list
/// freed. Otherwise the game paused ([187CA8] 0), bit 0 of [1940D8]
/// cleared, the screen up, the picture loaded, shown 1 and the screen
/// saved into a new block.
pub fn open(m: &mut Machine, h: &mut impl IconsHooks) -> Option<()> {
    m.guard(|m| open_body(m, h)).flatten()
}

fn open_body(m: &mut Machine, h: &mut impl IconsHooks) -> Option<()> {
    m.w16(COUNT, 0);
    let words = [0x22, 0x58, 0x9F, 8, 0xF, 0x58, 0xB3, 8, 0x3B, 0, 0, 1, 1];
    picklist::setup(m, &mut Pick(h), LIST, [0x64, 0x9F, 0xA6], words, [0x92, 0x92, 0xF4, 0x72], 0);
    if m.faulted() {
        return None;
    }
    let first = m.r32(m.r32(PLAYER).wrapping_add(0x3F));
    if m.faulted() {
        return None;
    }
    walk(m, h, first, 0)?;
    if m.r16(COUNT) == 0 {
        picklist::free(m, LIST);
    } else {
        m.w8(PAUSED, 0);
        m.w8(FLAGS2, m.r8(FLAGS2) & 0xFE);
        m.w8(FLAGS, m.r8(FLAGS) | 0x20);
        let p = h.call(m, 0x6_CB53, &[NAME, 0]);
        m.w32(PICTURE, p);
        m.w8(SHOWN, 1);
        let s = heap::alloc(m, 64000, ICONS_C, 0x166);
        m.w32(SAVED, s);
        cstring::memcpy_at(m, s, m.r32(screen::SCREEN), 64000, ICONS_C, 0x167, 4);
    }
    (!m.faulted()).then_some(())
}

/// 5D97C: the screen down, the picture freed, the list freed, shown 0, the
/// game unpaused and the saved screen freed.
pub fn close(m: &mut Machine) {
    m.w8(FLAGS, m.r8(FLAGS) & 0xDF);
    let p = m.r32(PICTURE);
    if p != 0 && p != FREED {
        heap::release(m, p, ICONS_C, 0x18C);
        m.w32(PICTURE, FREED);
    }
    picklist::free(m, LIST);
    m.w8(SHOWN, 0);
    m.w8(PAUSED, 1);
    let s = m.r32(SAVED);
    if s != 0 && s != FREED {
        heap::release(m, s, ICONS_C, 0x190);
        m.w32(SAVED, FREED);
    }
}

/// 5D876: with the screen up, the saved screen put back and the picture
/// drawn at its own x and y; escape or the right button: once both are
/// let go, closed; otherwise the list's input (8CFE6): a choice closes the
/// screen and uses its item (94FA8), anything else draws the list (8D497).
pub fn frame(m: &mut Machine, h: &mut impl IconsHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl IconsHooks) -> Option<()> {
    if m.r8(FLAGS) & 0x20 == 0 {
        return Some(());
    }
    cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SAVED), 64000, ICONS_C, 0x170, 4);
    if m.faulted() {
        return None;
    }
    let p = m.r32(PICTURE);
    let w = |m: &Machine, at: u32| m.r16(p.wrapping_add(at)) as i32;
    let (x, y, pw, ph) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
    screen::blit(m, x, y, pw, ph, p.wrapping_add(0xC))?;
    if m.faulted() {
        return None;
    }
    if m.r8(ESCAPE) != 0 || m.r8(MOUSE) & 2 != 0 {
        if m.r8(ESCAPE) != 0 {
            h.call(m, SPIN, &[]);
            if m.r8(ESCAPE) != 0 {
                m.bound_stop();
                return None;
            }
        }
        if m.r8(MOUSE) != 0 {
            h.call(m, POLL, &[]);
            if m.r8(MOUSE) != 0 {
                m.bound_stop();
                return None;
            }
        }
        close(m);
        return (!m.faulted()).then_some(());
    }
    let k = picklist::input(m, LIST)?.wrapping_sub(1);
    if (k as i16) > -1 {
        close(m);
        let at = ITEMS.wrapping_add((k as i16 as i32 as u32).wrapping_mul(4));
        m.w32(CHOSEN, m.r32(at));
        if m.faulted() {
            return None;
        }
        h.call(m, 0x9_4FA8, &[]);
    } else {
        picklist::draw_list(m, LIST)?;
    }
    (!m.faulted()).then_some(())
}
