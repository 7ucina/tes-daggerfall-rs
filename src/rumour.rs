//! Rumours (faction.c 1CF3E..1DA9C): RUMOR.DAT under the hard-disk root,
//! written by the world's update and the quests, read back by
//! conversations.
//!
//! A rumour is a 22h-byte header and its text (NUL included):
//!   +00 word  faction a's id (0: none)   +02 word  faction b's id
//!   +04 dword the event (1CF3E's EBX; 100: news of no faction tie)
//!   +08 byte  the region it was told in (1CF3E's CL; 0: any)
//!   +09 byte  flags: 1 a region's news (1D1A1 lists those of the
//!             player's region), 2 about a person (1D46A), 4 tied to a
//!             running quest (dropped with it), 8 general news (1D2F0),
//!             20h marked for dropping (past 200 person rumours)
//!   +0A byte  the quest's number   +0B 9 bytes the quest's name
//!   +14 word  the quest message   +16 dword the person's id
//!   +1A dword the text's length    +1E dword the clock it expires at
//!
//! The headers are built on the writers' stacks; the port builds them at
//! HEADER, a stand-in no test compares.

use crate::archive::ArchiveHooks;
use crate::clib;
use crate::cstring::{memcpy_at, memset_at, stricmp, strcpy_at, strlen};
use crate::disk::{self, LOADED_LENGTH, sprintf_at};
use crate::faction;
use crate::machine::{MEM_TOP, Machine};
use crate::qcom::QcomHooks;
use crate::quests;
use crate::random::range;
use crate::text::{self, TextHooks};
use crate::world::player_ties;

pub trait RumourHooks: TextHooks {
    /// 4A748: quest `quest`'s message `msg` expanded into 190FE4 (left
    /// empty when it has none): by default the real routine
    /// (text::quest_message; 1D766 passes width 0). None where the
    /// original faults or the expansion ends the game.
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) -> Option<()>
    where
        Self: Sized,
    {
        text::quest_message(m, self, quest, msg, 0)
    }
    /// 3EC2A: the notice box with the text at `text` (`flag` as passed).
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
}

/// "rumor.dat".
const RUMOR_DAT: u32 = 0x17_04BB;
/// The format 1D1A1 heads the player's news with.
const FMT_NEWS: u32 = 0x17_04C5;
const FACTION_C: u32 = 0x17_0464;
/// RUMOR.DAT's handle while the world's update writes rumours, and how
/// many it wrote.
pub const HANDLE: u32 = 0x19_6704;
pub const WRITTEN: u32 = 0x19_6708;
/// The 90000-byte work buffer (pointer) and the directory buffer (pointer).
const WORK: u32 = 0x14_7954;
const DIRBUF: u32 = 0x19_5C44;
const CLOCK: u32 = 0x19_5BF4;
const PLAYER_NAME: u32 = 0x19_5BDC;
const TEXT: u32 = 0x19_0FE4;
const REGION: u32 = 0x19_6268;
const LAST_REGION: u32 = 0x19_6269;
/// 1962A5: rumours are being kept.
const KEEP: u32 = 0x19_62A5;
const QUIET: u32 = 0x19_6295;
/// The last rumour's event and region bytes.
const LAST_EVENT: u32 = 0x19_0D16;
const LAST_TOLD: u32 = 0x19_0D17;
/// The writers' stack header (the port's stand-in).
pub const HEADER: u32 = 0x3E_F800;
const HEAD: u32 = 0x22;
const LEN: u32 = 0x1A;
const FLAGS: u32 = 9;

/// The rumour routines' unported callees for callers whose hooks are
/// qcom's `call` (the quest code): each by its address.
pub struct ByCall<'a, H: QcomHooks>(pub &'a mut H);

impl<H: QcomHooks> TextHooks for ByCall<'_, H> {
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        Some(self.0.call(m, 0x1_664A, &[alt]))
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(self.0.call(m, 0x3_7856, &[]))
    }
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.0.call(m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: QcomHooks> RumourHooks for ByCall<'_, H> {
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) -> Option<()> {
        self.0.call(m, 0x4_A748, &[quest, msg]);
        Some(())
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.0.call(m, 0x3_EC2A, &[text, flag]);
    }
}

/// The disk loader's fatal box through the text hooks.
struct Errors<'a, H>(&'a mut H);

impl<H: TextHooks> ArchiveHooks for Errors<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

/// The next rumour after `r`.
fn next(m: &Machine, r: u32) -> u32 {
    r.wrapping_add(m.r32(r.wrapping_add(LEN))).wrapping_add(HEAD)
}

/// RUMOR.DAT read whole into `dest` (6CE7E, 6CB53): its end, or 0 when
/// there is no file or it is empty.
fn load(m: &mut Machine, h: &mut impl TextHooks, dest: u32) -> Option<u32> {
    if disk::exists_hd(m, RUMOR_DAT)? == 0 {
        return Some(0);
    }
    disk::load_file(m, &mut Errors(h), RUMOR_DAT, dest)?;
    let n = m.r32(LOADED_LENGTH);
    Some(if n == 0 { 0 } else { dest.wrapping_add(n) })
}

/// `n` bytes at `a` lie in the address space and nothing has faulted yet:
/// the walks run under a guard, and a rumour's length can run them (or a
/// copy) off the address space, where the original faults.
fn fits(m: &Machine, a: u32, n: u32) -> Option<()> {
    if !m.faulted() && a as u64 + n as u64 > MEM_TOP as u64 {
        // the original's access there faults: latched (the memory left is
        // the original's at its fault)
        m.r8(MEM_TOP);
    }
    (!m.faulted()).then_some(())
}

/// A copy of rumour text: past the address space it copies up to its
/// fault there, as the original's rep movsd (cstring::memcpy).
fn copy(m: &mut Machine, to: u32, from: u32, n: u32, line: u32) -> Option<()> {
    fits(m, 0, 0)?;
    memcpy_at(m, to, from, n, FACTION_C, line, 4);
    fits(m, 0, 0)?;
    Some(())
}

/// 1D66C: the flags of a rumour of `event`: 1 for the events of regions
/// (4, 7, 0Ah, 12h, 1Ah..1Ch), else 8.
pub fn flags_for(event: u32) -> u32 {
    if matches!(event, 0xA | 0x12 | 7 | 4 | 0x1C | 0x1B | 0x1A) { 1 } else { 8 }
}

/// 1CF3E: the world's rumour of event `event` between factions `a` and
/// `b`, told in region `told` (0: a's region, else b's, else 0..3Dh at
/// random), text record `text` expanded into 190FE4 and appended to the
/// open RUMOR.DAT. Only while rumours are kept, and news of event 100
/// (text 1C7h/1C8h aside) only when the player is tied to a or b; the
/// walk counter [195B84] is put back. None where the text's expansion
/// gives None.
pub fn write(
    m: &mut Machine,
    h: &mut impl TextHooks,
    a: u32,
    b: u32,
    event: u32,
    told: u32,
    text_id: u32,
) -> Option<()> {
    let walk = m.r32(faction::WALK);
    if m.r8(KEEP) == 0 {
        return Some(());
    }
    if text_id != 0x1C7 && text_id != 0x1C8 && event == 100 {
        // the walks of the player's objects fault where the original stops
        let tied = player_ties(m, a) != 0;
        fits(m, 0, 0)?;
        if !tied && player_ties(m, b) == 0 {
            fits(m, 0, 0)?;
            m.w32(faction::WALK, walk);
            return Some(());
        }
        fits(m, 0, 0)?;
    }
    let told = told as u8;
    m.w32(faction::SEEK_B, a);
    m.w32(faction::SEEK_A, b);
    m.w8(LAST_EVENT, event as u8);
    m.w8(LAST_TOLD, told);
    m.w32(WRITTEN, m.r32(WRITTEN).wrapping_add(1));
    let region = if told != 0 {
        told
    } else if a != 0 && m.r8(a.wrapping_add(1)) != 0xFF {
        m.r8(a.wrapping_add(1))
    } else if b != 0 && m.r8(b.wrapping_add(1)) != 0xFF {
        m.r8(b.wrapping_add(1))
    } else {
        range(m, 0, 0x3D)? as u8
    };
    m.w8(LAST_REGION, region);
    text::text_record(m, h, text_id, 0, 0)?;
    let id = |m: &Machine, f: u32| if f == 0 { 0 } else { m.r16(f.wrapping_add(0x21)) };
    m.w16(HEADER, id(m, a));
    m.w16(HEADER + 2, id(m, b));
    m.w32(HEADER + 4, event);
    m.w8(HEADER + 8, told);
    m.w8(HEADER + FLAGS, flags_for(event) as u8);
    m.w8(HEADER + 0xA, 0);
    memset_at(m, HEADER + 0xB, 0, 9, FACTION_C, 0x646, 9);
    m.w16(HEADER + 0x14, 0);
    m.w32(HEADER + 0x16, 0);
    let n = strlen(m, TEXT) + 1;
    m.w32(HEADER + LEN, n);
    m.w32(HEADER + 0x1E, m.r32(CLOCK).wrapping_add(0xA884));
    let fd = m.r32(HANDLE);
    clib::write(m, fd, HEADER, HEAD);
    clib::write(m, fd, TEXT, n);
    m.w32(faction::WALK, walk);
    Some(())
}

/// 6CE0D: create (truncate) a file `name` under the hard-disk root for
/// reading and writing; the handle.
pub(crate) fn create_hd(m: &mut Machine, name: u32) -> Option<u32> {
    sprintf_at(m, disk::DISK_C, 0x95, disk::PATH, disk::FMT_2S, &[disk::HD_PATH, name])?;
    clib::remove(m, disk::PATH);
    Some(clib::open(m, disk::PATH, 0x222, 0x180))
}

/// 1D113: RUMOR.DAT opened (created if it won't open) and wound to its end
/// for the world's update to append to; none written yet.
pub fn open(m: &mut Machine) -> Option<()> {
    m.w32(WRITTEN, 0);
    let mut fd = disk::open_hd(m, RUMOR_DAT)?;
    m.w32(HANDLE, fd);
    if (fd as i32) < 0 {
        fd = create_hd(m, RUMOR_DAT)?;
        m.w32(HANDLE, fd);
    }
    if (fd as i32) >= 0 {
        clib::lseek(m, fd, 0, 2);
    }
    Some(())
}

/// 1D176: RUMOR.DAT closed (when it opened).
pub fn close(m: &mut Machine) {
    let fd = m.r32(HANDLE);
    if (fd as i32) > -1 {
        clib::close(m, fd);
    }
}

/// 1D54B: may rumour `r` be told? For the region's news (`region` set):
/// told in the player's region [196268] and flagged 1. Otherwise only
/// general or quest news (flags 4 or 8): news of no faction (event 100)
/// always; news touching a secret faction (flag 1 at +25h) only on a
/// `roll` above 75. The fix RegionalNews tells a region's war or crime wave
/// in that region alone.
pub fn tellable(m: &Machine, r: u32, region: bool, roll: i32) -> bool {
    if region {
        return m.r8(REGION) == m.r8(r.wrapping_add(8)) && m.r8(r.wrapping_add(FLAGS)) & 1 != 0;
    }
    if m.r8(r.wrapping_add(FLAGS)) & 0xC == 0 {
        return false;
    }
    // the world's news (of no quest, +0Bh) of a region's war or crime wave
    // keeps its region, which the original never looks at here
    if m.fix(&crate::fixes::REGIONAL_NEWS)
        && m.r8(r.wrapping_add(0xB)) == 0
        && matches!(m.r32(r.wrapping_add(4)), 0 | 0xB)
        && m.r8(REGION) != m.r8(r.wrapping_add(8))
    {
        return false;
    }
    let side = |m: &Machine, at: u32| {
        let id = m.r16(r.wrapping_add(at));
        if id == 0 { 0 } else { faction::find(m, id as i16 as i32 as u32) }
    };
    let (fa, fb) = (side(m, 0), side(m, 2));
    if fa == 0 && fb == 0 && m.r32(r.wrapping_add(4)) == 100 {
        return true;
    }
    let secret = |m: &Machine, f: u32| f != 0 && m.r16(f.wrapping_add(0x25)) & 1 != 0;
    if secret(m, fa) || secret(m, fb) {
        return roll > 0x4B;
    }
    true
}

/// 1D1A1: the player's region's news: a heading (1704C5 with the player's
/// name) at [147954] + 60000, then each tellable rumour's text, its NUL
/// turned into a line break (FCh FCh), ending with two NULs; the buffer.
/// RUMOR.DAT is read into [147954] itself. 0 when the file is there but
/// empty.
fn region_news_in(m: &mut Machine, h: &mut impl TextHooks) -> Option<u32> {
    let out = m.r32(WORK).wrapping_add(60000);
    sprintf_at(m, FACTION_C, 0x66A, out, FMT_NEWS, &[m.r32(PLAYER_NAME)])?;
    let mut p = out.wrapping_add(strlen(m, out));
    m.w8(p, 0);
    m.w8(p.wrapping_add(1), 0);
    if disk::exists_hd(m, RUMOR_DAT)? == 0 {
        return Some(out);
    }
    let base = m.r32(WORK);
    let end = load(m, h, base)?;
    if end == 0 {
        return Some(0);
    }
    let mut r = base;
    while r < end {
        fits(m, 0, 0)?; // (its header reads latch where the original's fault)
        if tellable(m, r, true, 0) {
            let n = m.r32(r + LEN);
            copy(m, p, r + HEAD, n, 0x67A)?;
            p = p.wrapping_add(n).wrapping_sub(1);
            m.w8(p.wrapping_add(1), 0xFC);
            m.w8(p, 0xFC);
            p = p.wrapping_add(2);
        }
        r = next(m, r);
    }
    m.w8(p, 0);
    m.w8(p.wrapping_add(1), 0);
    Some(out)
}

/// 1D739: the region's news shown in a notice box.
pub fn show_news(m: &mut Machine, h: &mut impl RumourHooks) -> Option<()> {
    let t = region_news(m, h)?;
    h.notice(m, t, 1);
    Some(())
}

/// 1D2F0: a tellable general rumour picked at random, its text copied to
/// the start of [195C44] (where RUMOR.DAT was read), or 0. Four rolls of
/// 1..100 serve the rumours in turn; the picks are listed at [195C44] +
/// 40000. `who` is passed on but not looked at.
fn random_rumour_in(m: &mut Machine, h: &mut impl TextHooks) -> Option<u32> {
    let base = m.r32(DIRBUF);
    let end = load(m, h, base)?;
    if end == 0 {
        return Some(0);
    }
    let mut rolls = [0i32; 4];
    for x in rolls.iter_mut() {
        *x = range(m, 1, 100)?;
    }
    let list = base.wrapping_add(40000);
    let mut found = 0u32;
    let mut k = 0u32;
    let mut r = base;
    while r < end {
        fits(m, 0, 0)?; // (its header reads latch where the original's fault)
        if tellable(m, r, false, rolls[(k & 3) as usize]) {
            m.w32(list.wrapping_add(found.wrapping_mul(4)), r);
            found = found.wrapping_add(1);
        }
        r = next(m, r);
        k = k.wrapping_add(1);
    }
    if found == 0 {
        return Some(0);
    }
    let i = range(m, 0, found as i32 - 1)? as u32;
    let r = m.r32(list.wrapping_add(i.wrapping_mul(4)));
    let dest = m.r32(DIRBUF);
    let n = m.r32(r.wrapping_add(LEN));
    copy(m, dest, r.wrapping_add(HEAD), n, 0x6A5)?;
    Some(m.r32(DIRBUF))
}

/// 1D46A: the first rumour about the person of id `id` (flag 2), its text
/// copied to the start of [195C44]; 0 when none.
fn about_person_in(m: &mut Machine, h: &mut impl TextHooks, id: u32) -> Option<u32> {
    let base = m.r32(DIRBUF);
    let end = load(m, h, base)?;
    if end == 0 {
        return Some(0);
    }
    let mut r = base;
    while r < end {
        fits(m, 0, 0)?; // (its header reads latch where the original's fault)
        if m.r8(r + FLAGS) & 2 != 0 && m.r32(r + 0x16) == id {
            let dest = m.r32(DIRBUF);
            let n = m.r32(r + LEN);
            copy(m, dest, r + HEAD, n, 0x6B8)?;
            return Some(m.r32(DIRBUF));
        }
        r = next(m, r);
    }
    Some(0)
}

/// 1D766: quest `quest`'s message `msg` (4A748, quietly) told as a rumour
/// (flags `flags`; with 2 about the person `person`, kept 180 days, else
/// 30), appended to RUMOR.DAT - only when the file is there and the
/// message has text. A quest name past the header's 9 bytes runs on over
/// the writer's frame, and the arguments it reads back afterwards are the
/// name's bytes (kept); past the saved registers it is None (the return
/// goes astray), as is a quest pointer so made that points off memory.
pub fn quest_rumour(m: &mut Machine, h: &mut impl RumourHooks, quest: u32, msg: u32, person: u32, flags: u32) -> Option<()> {
    if disk::exists_hd(m, RUMOR_DAT)? == 0 {
        return Some(());
    }
    m.w8(QUIET, 1);
    m.w8(TEXT, 0);
    h.quest_message(m, quest, msg)?;
    if m.r8(TEXT) == 0 {
        return Some(());
    }
    let fd = disk::open_hd(m, RUMOR_DAT)?;
    m.w32(HANDLE, fd);
    if (fd as i32) < 0 {
        return Some(());
    }
    clib::lseek(m, fd, 0, 2);
    // the frame: the header at ebp-44h, then the arguments and the days
    // the name's unbounded copy can run over before they are read back
    let ebp = HEADER + 0x44;
    m.w32(ebp - 0x18, quest);
    m.w32(ebp - 0x20, msg);
    m.w32(ebp - 0x1C, person);
    m.w32(ebp - 0xC, flags);
    m.w32(ebp - 0x10, if flags & 2 == 0 { 0x1E } else { 0xB4 });
    memset_at(m, HEADER, 0, HEAD, FACTION_C, 0x710, 4);
    if strlen(m, quest.wrapping_add(6)) + 1 > 0x39 - 8 {
        return None; // over the saved registers and the return address
    }
    strcpy_at(m, HEADER + 0xB, quest.wrapping_add(6), 9, FACTION_C, 0x711);
    let quest = m.r32(ebp - 0x18);
    if quest >= MEM_TOP {
        return None;
    }
    m.w8(HEADER + 0xA, m.r8(quest));
    m.w16(HEADER + 0x14, m.r16(ebp - 0x20));
    m.w32(HEADER + 0x16, m.r32(ebp - 0x1C));
    m.w8(HEADER + FLAGS, m.r8(ebp - 0xC));
    let days = m.r32(ebp - 0x10);
    m.w32(HEADER + 0x1E, m.r32(CLOCK).wrapping_add(days.wrapping_mul(0x5A0)));
    let n = strlen(m, TEXT) + 1;
    m.w32(HEADER + LEN, n);
    clib::write(m, fd, HEADER, HEAD);
    clib::write(m, fd, TEXT, n);
    clib::close(m, fd);
    Some(())
}

/// 1DA2D: rumour `r` copied to `to`; where the next one goes.
fn keep(m: &mut Machine, to: u32, r: u32) -> Option<u32> {
    copy(m, to, r, HEAD, 0x751)?;
    let n = m.r32(r.wrapping_add(LEN));
    copy(m, to.wrapping_add(HEAD), r.wrapping_add(HEAD), n, 0x752)?;
    Some(m.r32(r.wrapping_add(LEN)).wrapping_add(to).wrapping_add(HEAD))
}

/// 1DA9C: the first person rumour in `from..to` marked 20h (dropped at
/// the next compaction).
fn mark_oldest(m: &mut Machine, from: u32, to: u32) -> Option<()> {
    let mut r = from;
    while r < to {
        fits(m, 0, 0)?; // (its header reads latch where the original's fault)
        if m.r8(r + FLAGS) & 2 != 0 {
            m.w8(r + FLAGS, m.r8(r + FLAGS) | 0x20);
            return Some(());
        }
        r = next(m, r);
    }
    Some(())
}

/// 1D8AD: RUMOR.DAT compacted: read into [147954] and rewritten from
/// [195C44] with the quest rumours of quests still running (number and
/// name), the unexpired general news, and the unexpired, unmarked person
/// rumours - past 200 of those, the oldest kept one is marked each time.
/// Unexpired region news is dropped.
fn compact_in(m: &mut Machine, h: &mut impl TextHooks) -> Option<()> {
    let mut kept = 0i32;
    let base = m.r32(WORK);
    let end = load(m, h, base)?;
    if end == 0 {
        return Some(());
    }
    let mut to = m.r32(DIRBUF);
    let mut r = base;
    while r < end {
        fits(m, 0, 0)?; // (its header reads latch where the original's fault)
        let f = m.r8(r + FLAGS);
        if f & 4 != 0 {
            let q = quests::find(m, m.r8(r + 0xA) as u32);
            if q != 0 && stricmp(m, q.wrapping_add(6), r + 0xB) == 0 {
                to = keep(m, to, r)?;
            }
        } else if m.r32(CLOCK) <= m.r32(r + 0x1E) {
            if f & 8 != 0 {
                to = keep(m, to, r)?;
            } else if f & 2 != 0 && f & 0x20 == 0 {
                kept += 1;
                to = keep(m, to, r)?;
                if kept > 200 {
                    mark_oldest(m, m.r32(DIRBUF), to)?;
                }
            }
        }
        r = next(m, r);
    }
    let start = m.r32(DIRBUF);
    disk::write_hd(m, RUMOR_DAT, start, to.wrapping_sub(start))?;
    Some(())
}

// The walks run under a guard: a rumour's length can send them, or their
// copies, off the address space, where the original faults (None).

/// The region's news (region_news_in), guarded.
pub fn region_news(m: &mut Machine, h: &mut impl TextHooks) -> Option<u32> {
    m.guard(|m| region_news_in(m, h)).flatten()
}

/// A random rumour (random_rumour_in), guarded. `who` (EDX, a
/// sign-extended word) goes on to 1D54B, which never looks at it.
pub fn random_rumour(m: &mut Machine, h: &mut impl TextHooks, _who: u32) -> Option<u32> {
    m.guard(|m| random_rumour_in(m, h)).flatten()
}

/// A rumour about a person (about_person_in), guarded.
pub fn about_person(m: &mut Machine, h: &mut impl TextHooks, id: u32) -> Option<u32> {
    m.guard(|m| about_person_in(m, h, id)).flatten()
}

/// RUMOR.DAT compacted (compact_in), guarded.
pub fn compact(m: &mut Machine, h: &mut impl TextHooks) -> Option<()> {
    m.guard(|m| compact_in(m, h)).flatten()
}
