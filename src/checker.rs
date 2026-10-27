//! The game's debug checker 6A319 (dagutil.c), run while the debug switch
//! [187CAD] is set: the mark noted ([18DBFC]); the heap checked (A29BA on
//! the screen buffer); the world's objects checked for a quest object whose
//! partner (+33h) is gone and for ids used twice (6A1FD), the quest maps'
//! kind-0Eh objects for records whose objects' maps (+26h) differ (6A28A);
//! and the memory blocks' list [195E1C] walked, each block's signature,
//! links, size and bounds checked. A check that fails is the fatal box
//! (50069), after a printf of the block's tag.
//!
//! What it reaches by address goes to [`CheckHooks::call`]: A29BA (the
//! heap check: a pointer; nonzero bad), CE8D5 (XnGine's own check, with
//! [18DC24] set), A148C (printf: format, tag) and 50069 (the fatal box).
use crate::heap;
use crate::machine::Machine;

pub trait CheckHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MARK: u32 = 0x18_DBFC;
/// The debug switch.
pub const SWITCH: u32 = 0x18_7CAD;
const DAGUTIL_C: u32 = 0x17_5AD4;
const SCREEN: u32 = 0x14_3550;
const XN_CHECK: u32 = 0x18_DC24;
const WORLD: u32 = 0x19_59A8;
const QUEST_MAPS: u32 = 0x19_5A00;
/// The tree a partner is looked for in.
const PARTNERS: u32 = 0x19_5AC4;
const BLOCKS: u32 = 0x19_5E1C;
const BLOCKS_SIZE: u32 = 0x1A_9B34;
const SIGNATURE: u32 = 0x6969_6969;
const TAG_FORMAT: u32 = 0x17_5B79;

/// Stopped, or the game ended (the fatal box).
fn ended(m: &Machine) -> bool {
    m.stopped() || m.exit_code.is_some()
}

/// The fatal box with `text` (50069); false when it ends the game.
fn fatal(m: &mut Machine, h: &mut impl CheckHooks, text: u32) -> bool {
    h.call(m, 0x5_0069, &[text]);
    !ended(m)
}

/// 6A319(mark): see the module.
pub fn check(m: &mut Machine, h: &mut impl CheckHooks, mark: u32) -> Option<()> {
    m.w32(MARK, mark);
    if m.r32(SWITCH) == 0 {
        return Some(());
    }
    heap::mc_site(m, DAGUTIL_C, 0x118);
    if h.call(m, 0xA_29BA, &[m.r32(SCREEN)]) != 0 && !fatal(m, h, 0x17_5B63) {
        return None;
    }
    // 10AF6(mark) does nothing
    if m.r32(XN_CHECK) != 0 {
        h.call(m, 0xC_E8D5, &[mark]);
        if ended(m) {
            return None;
        }
    }
    let world = m.r32(WORLD);
    crate::objwalk::walk(m, world, &mut |m, o| ids_unique(m, h, o))?;
    let maps = m.r32(m.r32(QUEST_MAPS).wrapping_add(0x3F));
    crate::objwalk::walk(m, maps, &mut |m, o| same_maps(m, h, o))?;
    blocks(m, h)
}

/// 6A1FD(o): an object with a partner (+33h, not kind 2) whose partner's
/// id (+1Fh) isn't found under [195AC4] is fatal (175B1Ah); and with its
/// own id (+1Fh) put aside (0) for the search, an id found again in the
/// world is fatal (175B39h); the id put back.
fn ids_unique(m: &mut Machine, h: &mut impl CheckHooks, o: u32) -> Option<()> {
    let partner = m.r32(o.wrapping_add(0x33));
    if partner != 0 && m.r8(o) != 2 {
        let id = m.r32(partner.wrapping_add(0x1F));
        let maps = m.r32(PARTNERS);
        if crate::object::find_by_id(m, maps, id) == 0 && !fatal(m, h, 0x17_5B1A) {
            return None;
        }
    }
    let id = m.r32(o.wrapping_add(0x1F));
    m.w32(o.wrapping_add(0x1F), 0);
    let world = m.r32(WORLD);
    if crate::object::find_by_id(m, world, id) != 0 && !fatal(m, h, 0x17_5B39) {
        return None;
    }
    m.w32(o.wrapping_add(0x1F), id);
    (!ended(m)).then_some(())
}

/// 6A28A(o): a kind-0Eh object's records (word +47h+18h of them, 18h
/// bytes apart from 309E8(+47h, 4)) whose object (+10h) is on another map
/// (+26h) than this one are fatal (175B51h).
fn same_maps(m: &mut Machine, h: &mut impl CheckHooks, o: u32) -> Option<()> {
    if m.r8(o) != 0xE {
        return Some(());
    }
    let b = o.wrapping_add(0x47);
    let mut r = section(m, b, 4);
    let mut i = 0i32;
    while (m.r16(b.wrapping_add(0x18)) as i16 as i32) > i {
        let other = m.r32(r.wrapping_add(0x10));
        if other != 0 && m.r8(o.wrapping_add(0x26)) != m.r8(other.wrapping_add(0x26)) && !fatal(m, h, 0x17_5B51) {
            return None;
        }
        i += 1;
        r = r.wrapping_add(0x18);
    }
    (!ended(m)).then_some(())
}

/// 309E8(p, i): the section `i` of the record at `p`: `p` plus its
/// signed word at +24h + 2i.
pub fn section(m: &Machine, p: u32, i: u32) -> u32 {
    let at = (i as u16 as i16 as i32 as u32).wrapping_mul(2).wrapping_add(p);
    p.wrapping_add(m.r16(at.wrapping_add(0x24)) as i16 as i32 as u32)
}

/// The block's tag printed (A148C "...%d", its byte +12h) and the fatal
/// box: false when it ends the game.
fn bad_block(m: &mut Machine, h: &mut impl CheckHooks, line: u32, tag_of: u32, text: u32) -> bool {
    heap::mc_site(m, DAGUTIL_C, line);
    let tag = m.r8(tag_of.wrapping_add(0x12)) as u32;
    h.call(m, 0xA_148C, &[TAG_FORMAT, tag]);
    fatal(m, h, text)
}

/// The memory blocks' list from [195E1C]: each block's signature
/// 69696969h; its next (+4) 0 or just past its data (+12h + its size
/// +0Ch); its size nonzero and at most [1A9B34]; the block inside the
/// region [195E1C]..+[1A9B34]; and the next's back link (+8) this one.
/// The tag printed is the previous block's, but for the link's check
/// (this one's).
fn blocks(m: &mut Machine, h: &mut impl CheckHooks) -> Option<()> {
    let mut b = m.r32(BLOCKS);
    let mut prev = b;
    while b != 0 {
        if m.r32(b) != SIGNATURE && !bad_block(m, h, 0x12C, prev, 0x17_5B91) {
            return None;
        }
        let next = m.r32(b.wrapping_add(4));
        let end = b.wrapping_add(0x12).wrapping_add(m.r32(b.wrapping_add(0xC)));
        if next != 0 && end != next && !bad_block(m, h, 0x132, b, 0x17_5BA8) {
            return None;
        }
        let size = m.r32(b.wrapping_add(0xC));
        if (size == 0 || size as i32 > m.r32(BLOCKS_SIZE) as i32) && !bad_block(m, h, 0x138, prev, 0x17_5BC1) {
            return None;
        }
        let lo = m.r32(BLOCKS);
        let hi = lo.wrapping_add(m.r32(BLOCKS_SIZE));
        if (b < lo || (hi as i32) < b as i32) && !bad_block(m, h, 0x13E, prev, 0x17_5BDC) {
            return None;
        }
        prev = b;
        b = m.r32(b.wrapping_add(4));
        if b != 0 && m.r32(b.wrapping_add(8)) != prev && !bad_block(m, h, 0x147, prev, 0x17_5BFA) {
            return None;
        }
        if ended(m) {
            return None;
        }
    }
    Some(())
}
