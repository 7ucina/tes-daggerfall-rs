//! moninit.c's reload of the creatures' pictures after a load: 78C79
//! frees the 80h pictures at 190704 and walks the world's and the
//! dungeon's objects with 78B8A, which loads each creature's ASCRnnnn.ANC
//! from the archive [195AC8] again.
use crate::machine::Machine;

/// The creatures' pictures, a dword each by +4Bh of the creature's block;
/// 97979797h once freed.
pub const PICTURES: u32 = 0x19_0704;
const FILE: u32 = 0x17_6844;
const BUF: u32 = 0x19_03A4;

/// What the reload reaches by address: A0024 (free: the block, the file,
/// the line), 8E3F7 (the routine on every object of a tree), 12FCE (a
/// record by name: the archive, the name, its length) and 13260 (a record
/// read: the archive, the index, 0 - onto the heap).
pub trait PicturesHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 78C79: each picture freed (moninit.c line D3h) unless 0 or already
/// 97979797h, and marked so; then 78B8A on the world's objects [195AC4]
/// and the dungeon's [1959A8] (8E3F7).
pub fn reload(m: &mut Machine, h: &mut impl PicturesHooks) {
    for i in 0..0x80u32 {
        let p = m.r32(PICTURES + 4 * i);
        if p != 0 && p != 0x9797_9797 {
            h.call(m, 0xA_0024, &[p, FILE, 0xD3]);
            m.w32(PICTURES + 4 * i, 0x9797_9797);
        }
    }
    h.call(m, 0x8_E3F7, &[m.r32(0x19_5AC4), 0x7_8B8A]);
    h.call(m, 0x8_E3F7, &[m.r32(0x19_59A8), 0x7_8B8A]);
}

/// 78B8A: a creature (kind 12h) gets its picture again: "ascr%04d.anc" of
/// its block's +1F7h byte (moninit.c line C4h) found (12FCE, 8 characters)
/// and read onto the heap (13260); the animation's pointer pair at block
/// +27Ah +4 / +8 moves to it (+8 kept 0 when 0) and the picture goes in
/// 190704 by the block's +4Bh byte.
pub fn reload_one(m: &mut Machine, h: &mut impl PicturesHooks, obj: u32) -> Option<()> {
    if m.r8(obj) != 0x12 {
        return Some(());
    }
    let block = obj.wrapping_add(0x47);
    let anim = block.wrapping_add(0x27A);
    let along = m.r32(anim.wrapping_add(8)).wrapping_sub(m.r32(anim.wrapping_add(4)));
    crate::heap::mc_site(m, FILE, 0xC4);
    let n = m.r8(block.wrapping_add(0x1F7)) as u32;
    crate::printf::sprintf_args(m, BUF, 0x17_685B, &[n])?;
    let archive = m.r32(0x19_5AC8);
    let i = h.call(m, 0x1_2FCE, &[archive, BUF, 8]);
    let p = h.call(m, 0x1_3260, &[m.r32(0x19_5AC8), i, 0]);
    m.w32(anim.wrapping_add(4), p);
    let p = m.r32(anim.wrapping_add(4));
    let slot = m.r8(block.wrapping_add(0x4B)) as u32;
    m.w32(PICTURES + 4 * slot, p);
    if m.r32(anim.wrapping_add(8)) != 0 {
        let p = m.r32(anim.wrapping_add(4));
        m.w32(anim.wrapping_add(8), along.wrapping_add(p));
    }
    Some(())
}
