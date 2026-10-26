//! objlib.c's sample cache: DAGGER.SND's sound effects (an id archive at
//! [1A9448]) kept in 256 slots of 10h at 1A842C: +0 when last loaded (the
//! game clock [1959AC]), +4 the sample id (-1 when evicted), +8 its size,
//! +0Ch the data (heap; 0 free). [1A9434] is the bytes held; the last
//! sample asked for is at [1A9440] and its size goes to [195CB4], which
//! sound.c's wrappers pass on with the data.
use crate::archive::{self, ArchiveHooks};
use crate::machine::Machine;

const SLOTS: u32 = 0x1A_842C;
const HELD: u32 = 0x1A_9434;
const ASKED: u32 = 0x1A_9440;
const ARCHIVE: u32 = 0x1A_9448;
/// The size of the sample last given.
pub const SIZE: u32 = 0x19_5CB4;
const CLOCK: u32 = 0x19_59AC;
/// "objlib.c" and 12FCE's name argument (unused for an id archive).
const OBJLIB_C: u32 = 0x17_6C20;
const NAME: u32 = 0x19_10AC;
const FREED: u32 = 0x9797_9797;

pub trait SampleHooks: ArchiveHooks {
    /// A00AF: the game's allocation.
    fn alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32;
    /// A0024: the game's free.
    fn free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32);
    /// 994F0 / 9957D: DPMI's lock and unlock (nothing kept).
    fn lock(&mut self, m: &mut Machine, unlock: bool, ptr: u32, size: u32);
}

fn slot(i: u32) -> u32 {
    SLOTS.wrapping_add(i.wrapping_mul(0x10))
}

/// 85A51: sample `id`'s data, from the cache or read into the first slot
/// with no data (the scan isn't bounded: past 256 slots it reads on into
/// what follows), stamped with the clock, locked, counted, the cache
/// trimmed (85BB2). Its size to [195CB4]. None: the archive's not-found
/// box ended the game.
pub fn sample(m: &mut Machine, h: &mut impl SampleHooks, id: u32) -> Option<u32> {
    let mut i = 0u32;
    loop {
        m.w32(ASKED, id);
        if i > 0xFF {
            let mut k = 0u32;
            while m.r32(slot(k) + 0xC) != 0 {
                k = k.wrapping_add(1);
            }
            let s = m.r32(ARCHIVE);
            let rec = archive::find(m, h, s, NAME, id)?;
            let size = archive::size(m, m.r32(ARCHIVE), rec);
            m.w32(slot(k), m.r32(CLOCK));
            m.w32(slot(k) + 4, id);
            m.w32(slot(k) + 8, size);
            let data = h.alloc(m, size, OBJLIB_C, 0x53A);
            m.w32(slot(k) + 0xC, data);
            h.lock(m, false, m.r32(slot(k) + 0xC), size.wrapping_add(0x1000));
            archive::load(m, m.r32(ARCHIVE), rec, m.r32(slot(k) + 0xC));
            m.w32(HELD, m.r32(HELD).wrapping_add(size));
            trim(m, h);
            let data = m.r32(slot(k) + 0xC);
            m.w32(SIZE, size);
            return Some(data);
        }
        if m.r32(slot(i) + 4) == id {
            m.w32(SIZE, m.r32(slot(i) + 8));
            return Some(m.r32(slot(i) + 0xC));
        }
        i += 1;
    }
}

/// 85BB2: past 5FFFFh held, the least recently loaded samples (stamped
/// before the clock) unlocked, freed and their slots emptied until no more
/// than 40000h is held, or none is left to go.
pub fn trim(m: &mut Machine, h: &mut impl SampleHooks) {
    if m.r32(HELD) as i32 <= 0x5_FFFF {
        return;
    }
    while m.r32(HELD) as i32 > 0x4_0000 {
        let mut oldest = 0xFFFF_FFFFu32;
        let mut when = m.r32(CLOCK) as i32;
        for i in 0..0x100 {
            if m.r32(slot(i) + 0xC) != 0 && (m.r32(slot(i)) as i32) < when {
                when = m.r32(slot(i)) as i32;
                oldest = i;
            }
        }
        if oldest == 0xFFFF_FFFF {
            break;
        }
        let s = slot(oldest);
        h.lock(m, true, m.r32(s + 0xC), m.r32(s + 8).wrapping_add(0x1000));
        let data = m.r32(s + 0xC);
        if data != 0 && data != FREED {
            h.free(m, data, OBJLIB_C, 0x55F);
            m.w32(s + 0xC, FREED);
        }
        m.w32(s + 0xC, 0);
        m.w32(s + 4, 0xFFFF_FFFF);
        m.w32(HELD, m.r32(HELD).wrapping_sub(m.r32(s + 8)));
    }
}
