//! XnGine's VID player (C1500..C1E06) and intro.c's movie screens (3A325
//! the intro, 3AF3F the new game's three movies).
//!
//! A VID file (the CD's ARENA2\ANIM00nn.VID and DAG2.VID) is a 0Fh-byte
//! header - +4 a version (2 on: a byte after each delta frame), +5 the
//! frames, +7 width, +9 height, +0Bh a delay added to every frame's own,
//! +0Dh flags (1: the file left open at the end) - then chunks, each a
//! kind byte:
//!
//! - 0: a whole frame (its delay word, then width x height bytes);
//! - 1: a delta frame from the top: its delay, then packets (a byte: 0
//!   ends the frame; 80h | n skips n pixels; n copies n bytes), rows
//!   wrapping at the width;
//! - 4: as 1, but rows skipped first (its delay, then a row count);
//! - 3: run-length rows (its delay; 80h | n then a byte repeated n times;
//!   n then n bytes) until the height is drawn;
//! - 2: a palette (300h bytes) straight to the VGA's DAC;
//! - 7Ch: a digital sound header (a block count word, a rate byte, then a
//!   7Dh block); 7Dh: a sound block (its size word, then the bytes) into
//!   one of two 4000h buffers in turn, which SOS plays.
//!
//! The file streams through a FA00h-byte buffer ([147954]): when the
//! cursor passes 81h before its end the rest is moved to its start and
//! the buffer refilled (C1B43). A 60 Hz timer (C1CDC, by SOS's timer
//! service) counts each frame's delay down; a frame is decoded when it is
//! spent, or (with sound playing) when the block playing ends.
//!
//! The player's variables live in its own code segment (C1000..C14EF,
//! locked with its code): the header at C1000, SOS's sample structure
//! at C100F, the palette at C1125, the rest named below. It reads the
//! file with int 21h itself (`VidHooks::int`) and sends palettes with
//! `out` (`VidHooks::dac`); what it reaches by address goes through
//! `VidHooks::call`.

use crate::cstring::memset_at;
use crate::heap::{checked_free, checked_malloc};
use crate::machine::Machine;
use crate::xninit::Regs;

/// The header read from the file (0Fh bytes).
pub const HEADER: u32 = 0xC_1000;
const VERSION: u32 = 0xC_1004;
const FRAMES: u32 = 0xC_1005;
const WIDTH: u32 = 0xC_1007;
const HEIGHT: u32 = 0xC_1009;
const DELAY: u32 = 0xC_100B;
const FLAGS: u32 = 0xC_100D;
/// SOS's sample structure (F0h bytes, cleared by the open).
pub const SAMPLE: u32 = 0xC_100F;
/// The sound's state: 0 none, 1 a header read, 2 waiting for its blocks,
/// 3 playing.
pub const AUDIO: u32 = 0xC_10FF;
/// Which of the two buffers the next block goes to.
const TOGGLE: u32 = 0xC_1100;
const SAMPLE_HANDLE: u32 = 0xC_1101;
const RATE: u32 = 0xC_1105;
const BLOCKS: u32 = 0xC_1107;
const REMAINING: u32 = 0xC_1109;
const RATE_BYTE: u32 = 0xC_110D;
const BLOCK_SIZE: u32 = 0xC_110E;
/// The two sound buffers and the sizes of the blocks in them.
pub const BUF0: u32 = 0xC_1112;
const LEN0: u32 = 0xC_1116;
pub const BUF1: u32 = 0xC_111A;
const LEN1: u32 = 0xC_111E;
const BLOCK_DONE: u32 = 0xC_1122;
const WANT: u32 = 0xC_1123;
const RESTART: u32 = 0xC_1124;
/// The palette chunk's 300h bytes.
pub const PALETTE: u32 = 0xC_1125;
/// The frame's place on the screen (y's row offset + x).
const OFFSET: u32 = 0xC_1425;
const LEFT: u32 = 0xC_1429;
const HANDLE: u32 = 0xC_142B;
const CONSUMED: u32 = 0xC_142D;
/// The stream buffer: its start, cursor, end (start + FA00h) and the
/// refill mark (end - 81h).
const START: u32 = 0xC_1431;
const CURSOR: u32 = 0xC_1435;
const END: u32 = 0xC_1439;
const MARK: u32 = 0xC_143D;
const SHOWN: u32 = 0xC_1441;
const X: u32 = 0xC_1443;
const Y: u32 = 0xC_1447;
const NAME: u32 = 0xC_144B;
const WIDTH_W: u32 = 0xC_144F;
const HEIGHT_W: u32 = 0xC_1451;
/// Set when the movie has ended (closed).
pub const DONE: u32 = 0xC_1453;
/// The screen's pitch less the width.
const SKIP: u32 = 0xC_1454;
const WIDTH_D: u32 = 0xC_1458;
const ROWS: u32 = 0xC_145C;
const HEIGHT_ROWS: u32 = 0xC_145E;
const FLAGS_W: u32 = 0xC_1460;
const TIMER: u32 = 0xC_1462;
/// The ticks left before the next frame (signed word).
pub const WAIT: u32 = 0xC_1466;
const LEAD: u32 = 0xC_1468;
const LEADING: u32 = 0xC_146A;
/// The name copied here (C146C) and opened.
pub const PATH: u32 = 0xC_146C;
const SKIPPABLE: u32 = 0xC_14ED;

/// The working screen, its pitch and the row offsets.
const SCREEN: u32 = 0x14_3550;
const PITCH: u32 = 0x14_2930;
const ROW_TABLE: u32 = 0x14_2950;
/// The clipping rectangle 14395C shows (left, top, right, bottom).
const CLIP: [u32; 4] = [0x14_2940, 0x14_2944, 0x14_2948, 0x14_294C];
/// The stream buffer XnGine keeps.
const STREAM: u32 = 0x14_7954;
/// SOS's digital driver handle (-1: no sound).
const DIGI_DRIVER: u32 = 0x18_DD5C;
const DIGI: u32 = 0x18_DD60;
const MOUSE: u32 = 0x12_AC00;
/// The timer callback and the sound's end callback (their addresses, as
/// handed to SOS).
pub const TICK: u32 = 0xC_1CDC;
pub const BLOCK_END: u32 = 0xC_1D00;

/// What the player reaches outside itself.
pub trait VidHooks {
    /// int 21h (the file's open, read and close); harness/dos.py's model.
    fn int(&mut self, m: &mut Machine, r: &mut Regs) {
        crate::xninit::model_int(m, 0x21, r)
    }
    /// The palette at `pal` (256 entries) sent to the DAC through ports
    /// 3C8h/3C9h.
    fn dac(&mut self, m: &mut Machine, pal: u32);
    /// A routine by address (its register arguments): 994F0 / 9957D the
    /// DPMI lock and unlock, 69B0E the timer added (EAX the handle) and
    /// 69B53 removed, 14395C the screen shown, 12B136 the mouse read,
    /// 1427A8 the last key (AL), 12D851 the palette sent, A2504 / A2687
    /// SOS's sample started (EAX the handle) / stopped; the intro's 4FF2E,
    /// and A0040 when it clears the VGA's A0000h.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// Whether intro.c's movies call the player C1500 for real (false: a
    /// caller that stubs it, as gen_turns does, answering 0 at once).
    fn plays(&mut self) -> bool {
        true
    }
}

fn int21(h: &mut impl VidHooks, m: &mut Machine, eax: u32, ebx: u32, ecx: u32, edx: u32) -> Regs {
    let mut r = Regs { eax, ebx, ecx, edx, ..Regs::default() };
    h.int(m, &mut r);
    r
}

fn rep_movsb(m: &mut Machine, src: u32, dst: u32, n: u32) -> (u32, u32) {
    let (mut s, mut d) = (src, dst);
    for _ in 0..n {
        let v = m.r8(s);
        m.w8(d, v);
        if m.stopped() {
            return (s, d);
        }
        s = s.wrapping_add(1);
        d = d.wrapping_add(1);
    }
    (s, d)
}

/// rep movsd of n >> 2 dwords then rep movsb of n & 3 bytes.
fn movs(m: &mut Machine, src: u32, dst: u32, n: u32) -> (u32, u32) {
    let (mut s, mut d) = (src, dst);
    for _ in 0..n >> 2 {
        let v = m.r32(s);
        m.w32(d, v);
        if m.stopped() {
            return (s, d);
        }
        s = s.wrapping_add(4);
        d = d.wrapping_add(4);
    }
    rep_movsb(m, s, d, n & 3)
}

fn dec16(m: &mut Machine, a: u32) -> u16 {
    let v = m.r16(a).wrapping_sub(1);
    m.w16(a, v);
    v
}

/// A movie is up (opened, not yet ended): for a front end choosing what
/// to show.
pub fn playing(m: &Machine) -> bool {
    m.r8(DONE) == 0 && m.r16(HANDLE) != 0
}

/// C1CDC: the timer's tick (60 Hz): a tick off the frame's wait, and off
/// the sound's lead-in while it counts.
pub fn tick(m: &mut Machine) {
    dec16(m, WAIT);
    if m.r16(LEADING) != 0 && dec16(m, LEAD) == 0 {
        m.w16(LEADING, 0);
    }
}

/// C1D00: SOS's call when a buffer has played (`s` its sample
/// structure): the other buffer handed over (its address at +0, its size
/// at +0Ch), unless one is already waiting - then a restart is noted.
pub fn block_end(m: &mut Machine, s: u32) {
    if m.r8(WANT) == 1 {
        m.w8(RESTART, 1);
        return;
    }
    let (b, n) = if m.r8(TOGGLE) == 0 { (m.r32(BUF1), m.r32(LEN1)) } else { (m.r32(BUF0), m.r32(LEN0)) };
    m.w32(s, b);
    m.w32(s.wrapping_add(0xC), n);
    m.w8(WANT, 1);
}

/// C1D4D: the sample stopped (A2687), if sound was started.
fn stop_sample(h: &mut impl VidHooks, m: &mut Machine) {
    if m.r8(AUDIO) != 0 {
        m.w8(AUDIO, 0);
        let (d, s) = (m.r32(DIGI), m.r32(SAMPLE_HANDLE));
        h.call(m, 0xA_2687, &[d, s]);
    }
}

/// C1D6E: the buffer not being filled started through SOS (A2504): 8
/// bits, one channel, the header's rate, full volume, C1D00 called at its
/// end.
fn start_sample(h: &mut impl VidHooks, m: &mut Machine) {
    let (b, n) = if m.r8(TOGGLE) == 0 { (m.r32(BUF1), m.r32(LEN1)) } else { (m.r32(BUF0), m.r32(LEN0)) };
    m.w32(SAMPLE, b);
    m.w32(SAMPLE + 0xC, n);
    m.w32(SAMPLE + 0x38, 8);
    m.w32(SAMPLE + 0x3C, 1);
    m.w32(SAMPLE + 0x40, 0x8000);
    m.w32(SAMPLE + 0x34, m.r16(RATE) as u32);
    m.w32(SAMPLE + 0x44, 0x8000);
    m.w32(SAMPLE + 0x2C, 0x7F00_7F00);
    m.w32(SAMPLE + 0x30, 0);
    m.w32(SAMPLE + 0x10, n);
    m.w32(SAMPLE + 0x5C, BLOCK_END);
    let d = m.r32(DIGI);
    let s = h.call(m, 0xA_2504, &[d, SAMPLE]);
    m.w32(SAMPLE_HANDLE, s);
}

/// C1B43: the stream buffer refilled when the cursor has moved: the bytes
/// left moved to its start, the rest read. The cursor (ESI) comes back
/// at the start.
fn refill(h: &mut impl VidHooks, m: &mut Machine, esi: u32) -> u32 {
    let start = m.r32(START);
    if esi == start {
        return esi;
    }
    let n = m.r32(END).wrapping_sub(esi);
    let c = m.r32(CONSUMED).wrapping_add(esi.wrapping_sub(start));
    m.w32(CONSUMED, c);
    let (_, d) = movs(m, esi, start, n);
    if m.stopped() {
        return esi;
    }
    let want = m.r32(END).wrapping_sub(d);
    let hd = m.r16(HANDLE) as u32;
    int21(h, m, 0x3F00, hd, want, d);
    m.r32(START)
}

/// C1BBE: a frame's delay (`ax`, plus the header's) added to the wait; a
/// sound header read moves on - to waiting out its lead-in, or (none)
/// to playing.
fn add_delay(h: &mut impl VidHooks, m: &mut Machine, ax: u16) {
    let ax = ax.wrapping_add(m.r16(DELAY));
    let w = m.r16(WAIT).wrapping_add(ax);
    m.w16(WAIT, w);
    if m.r8(AUDIO) == 1 {
        m.w8(AUDIO, 2);
        if m.r16(LEAD) != 0 {
            m.w16(LEADING, 1);
        } else {
            m.w8(AUDIO, 3);
            start_sample(h, m);
        }
    }
}

/// C1C4A: a sound block (its size word at `esi`) copied into the buffer
/// whose turn it is, refilling the stream as it runs out; the turn passes.
/// The cursor after it.
fn block(h: &mut impl VidHooks, m: &mut Machine, mut esi: u32) -> u32 {
    let size = m.r16(esi) as u32;
    esi = esi.wrapping_add(2);
    m.w32(BLOCK_SIZE, size);
    m.w32(REMAINING, size);
    loop {
        let mut ecx = m.r32(END).wrapping_sub(esi);
        if ecx <= m.r32(BLOCK_SIZE) {
            esi = refill(h, m, esi);
            if m.stopped() {
                return esi;
            }
            ecx = 0x4000;
        }
        let rem = m.r32(REMAINING);
        if ecx > rem {
            ecx = rem;
        }
        m.w32(REMAINING, rem.wrapping_sub(ecx));
        let size = m.r32(BLOCK_SIZE);
        let dst = if m.r8(TOGGLE) == 0 {
            m.w32(LEN0, size);
            m.r32(BUF0)
        } else {
            m.w32(LEN1, size);
            m.r32(BUF1)
        };
        let (s, _) = movs(m, esi, dst, ecx);
        esi = s;
        if m.stopped() {
            return esi;
        }
        if m.r32(REMAINING) == 0 {
            break;
        }
    }
    m.w8(TOGGLE, m.r8(TOGGLE).wrapping_add(1) & 1);
    m.w32(CURSOR, esi);
    esi
}

/// C1BFD: a sound header (7Ch): the block count, the rate (1000000 /
/// (100h - its byte)), its first block; the sound to start once the next
/// frame's delay is added (C1BBE).
fn sound_header(h: &mut impl VidHooks, m: &mut Machine, mut esi: u32) {
    let n = m.r16(esi);
    m.w16(BLOCKS, n);
    let b = m.r8(esi.wrapping_add(2)) as u32;
    esi = esi.wrapping_add(3);
    m.w8(RATE_BYTE, b as u8);
    let rate = 1_000_000 / (0x100 - b);
    m.w16(RATE, rate as u16);
    block(h, m, esi);
    if m.stopped() {
        return;
    }
    m.w8(AUDIO, 1);
    let n = m.r16(BLOCKS);
    m.w16(LEAD, n);
    if n != 0 {
        m.w16(LEADING, 0);
    }
}

/// C1B1A: the file closed (and the sound's state cleared).
fn close_file(h: &mut impl VidHooks, m: &mut Machine) {
    m.w8(AUDIO, 0);
    let hd = m.r16(HANDLE);
    if hd != 0 {
        int21(h, m, 0x3E00, hd as u32, 0, 0);
        m.w16(HANDLE, 0);
    }
}

/// C1844: the movie ended: the sound stopped, the buffers unlocked and
/// freed, the file closed (unless the header's flag 1 keeps it), done
/// set, the timer removed.
pub fn close(m: &mut Machine, h: &mut impl VidHooks) -> Option<()> {
    m.guard(|m| close_in(h, m))
}

fn close_in(h: &mut impl VidHooks, m: &mut Machine) {
    stop_sample(h, m);
    for b in [BUF0, BUF1] {
        let p = m.r32(b);
        h.call(m, 0x9_957D, &[p]);
    }
    for b in [BUF0, BUF1] {
        let p = m.r32(b);
        m.w32(b, 0);
        if p != 0 {
            checked_free(m, p);
        }
    }
    if m.r16(FLAGS_W) & 1 == 0 {
        close_file(h, m);
    }
    m.w8(DONE, 1);
    let t = m.r32(TIMER);
    h.call(m, 0x6_9B53, &[t]);
}

/// C18A3: the chunks at the cursor decoded up to a frame drawn (or a
/// palette or sound chunk); past the last frame, or at an unknown chunk,
/// the movie closes (C1844).
pub fn decode(m: &mut Machine, h: &mut impl VidHooks) -> Option<()> {
    m.guard(|m| decode_in(h, m))
}

enum Next {
    Again,
    Return,
    Close,
}

fn decode_in(h: &mut impl VidHooks, m: &mut Machine) {
    loop {
        let next = frame(h, m);
        if m.stopped() {
            return;
        }
        match next {
            Next::Again => continue,
            Next::Return => return,
            Next::Close => return close_in(h, m),
        }
    }
}

/// One pass of C18A3 from its top.
fn frame(h: &mut impl VidHooks, m: &mut Machine) -> Next {
    let mut esi = m.r32(CURSOR);
    let mut edi = m.r32(OFFSET).wrapping_add(m.r32(SCREEN));
    m.w16(ROWS, m.r16(HEIGHT_ROWS));
    let mut ecx = m.r32(WIDTH_D);
    let kind = m.r8(esi);
    esi = esi.wrapping_add(1);
    macro_rules! chk {
        () => {
            if m.stopped() {
                return Next::Return;
            }
        };
    }
    macro_rules! word {
        () => {{
            let v = m.r16(esi);
            esi = esi.wrapping_add(2);
            v
        }};
    }
    macro_rules! byte {
        () => {{
            let v = m.r8(esi);
            esi = esi.wrapping_add(1);
            v
        }};
    }
    // a row's end: the rows left counted down; at 0 the frame ends (C1004
    // 2 on: a byte after it); else the next row's start
    macro_rules! row_end {
        ($skip_end:expr) => {{
            let r = dec16(m, ROWS);
            if r == 0 {
                if $skip_end && m.r8(VERSION) >= 2 {
                    let _ = m.r8(esi);
                    esi = esi.wrapping_add(1);
                }
                true
            } else {
                edi = edi.wrapping_add(m.r32(SKIP));
                ecx = m.r32(WIDTH_D);
                false
            }
        }};
    }
    match kind {
        4 | 1 => {
            let d = word!();
            chk!();
            add_delay(h, m, d);
            chk!();
            let mut check = true;
            if kind == 4 {
                let rows = word!();
                chk!();
                let r = m.r16(ROWS).wrapping_sub(rows);
                m.w16(ROWS, r);
                if r == 0 {
                    return end_frame(h, m, esi);
                }
                let off = m.r32(ROW_TABLE.wrapping_add((rows as u32).wrapping_mul(4)));
                chk!();
                edi = edi.wrapping_add(off);
            } else {
                check = false;
            }
            loop {
                if check && esi > m.r32(MARK) {
                    esi = refill(h, m, esi);
                    chk!();
                }
                check = true;
                let al = byte!();
                chk!();
                if al == 0 {
                    return end_frame(h, m, esi);
                }
                let mut ebx = (al & 0x7F) as u32;
                if al & 0x80 != 0 {
                    if ebx == 0 {
                        continue;
                    }
                    loop {
                        if ebx < ecx {
                            edi = edi.wrapping_add(ebx);
                            ecx -= ebx;
                            break;
                        }
                        edi = edi.wrapping_add(ecx);
                        ebx -= ecx;
                        if row_end!(true) {
                            return end_frame(h, m, esi);
                        }
                    }
                } else {
                    ebx = al as u32;
                    loop {
                        if ebx < ecx {
                            let (s, d) = rep_movsb(m, esi, edi, ebx);
                            esi = s;
                            edi = d;
                            chk!();
                            ecx -= ebx;
                            break;
                        }
                        let ebp = ecx;
                        let (s, d) = rep_movsb(m, esi, edi, ecx);
                        esi = s;
                        edi = d;
                        chk!();
                        if row_end!(true) {
                            return end_frame(h, m, esi);
                        }
                        ebx = ebx.wrapping_sub(ebp);
                        if ebx == 0 {
                            break;
                        }
                    }
                }
            }
        }
        0 => {
            let d = word!();
            chk!();
            add_delay(h, m, d);
            chk!();
            // EBX the width; a refill leaves BX the file's handle (C1B43
            // loads it there), so the rows after one copy that many bytes
            let mut ebx = m.r32(WIDTH_D);
            let ebp = m.r32(END).wrapping_sub(ebx);
            loop {
                let ecx = ebx;
                if ebp < esi {
                    let start = m.r32(START);
                    if esi != start {
                        ebx = (ebx & 0xFFFF_0000) | m.r16(HANDLE) as u32;
                    }
                    esi = refill(h, m, esi);
                    chk!();
                }
                let (s, d) = rep_movsb(m, esi, edi, ecx);
                esi = s;
                edi = d.wrapping_add(m.r32(SKIP));
                chk!();
                if dec16(m, ROWS) == 0 {
                    break;
                }
            }
            end_frame(h, m, esi)
        }
        3 => {
            let d = word!();
            chk!();
            add_delay(h, m, d);
            chk!();
            loop {
                if esi > m.r32(MARK) {
                    esi = refill(h, m, esi);
                    chk!();
                }
                let al = byte!();
                chk!();
                let bl = al & 0x7F;
                if al & 0x80 != 0 {
                    if bl == 0 {
                        continue;
                    }
                    let v = byte!();
                    chk!();
                    let mut ebx = bl as u32;
                    loop {
                        if ebx < ecx {
                            for _ in 0..ebx {
                                m.w8(edi, v);
                                chk!();
                                edi = edi.wrapping_add(1);
                            }
                            ecx -= ebx;
                            break;
                        }
                        let ebp = ecx;
                        for _ in 0..ecx {
                            m.w8(edi, v);
                            chk!();
                            edi = edi.wrapping_add(1);
                        }
                        if row_end!(false) {
                            return end_frame(h, m, esi);
                        }
                        ebx = ebx.wrapping_sub(ebp);
                        if ebx == 0 {
                            break;
                        }
                    }
                } else {
                    if al == 0 {
                        continue;
                    }
                    let mut ebx = al as u32;
                    loop {
                        if ebx < ecx {
                            let (s, d) = rep_movsb(m, esi, edi, ebx);
                            esi = s;
                            edi = d;
                            chk!();
                            ecx -= ebx;
                            break;
                        }
                        let ebp = ecx;
                        let (s, d) = rep_movsb(m, esi, edi, ecx);
                        esi = s;
                        edi = d;
                        chk!();
                        if row_end!(false) {
                            return end_frame(h, m, esi);
                        }
                        ebx = ebx.wrapping_sub(ebp);
                        if ebx == 0 {
                            break;
                        }
                    }
                }
            }
        }
        2 => {
            if esi > m.r32(END).wrapping_sub(0x300) {
                esi = refill(h, m, esi);
                chk!();
            }
            let (s, _) = movs(m, esi, PALETTE, 0x300);
            chk!();
            m.w32(CURSOR, s);
            h.dac(m, PALETTE);
            Next::Return
        }
        0x7C => {
            sound_header(h, m, esi);
            Next::Return
        }
        0x7D => {
            block(h, m, esi);
            Next::Return
        }
        _ => Next::Close,
    }
}

/// C19C9: a frame drawn: the stream refilled, the frame counted; the
/// last one closes the movie; a sound chunk next is decoded at once;
/// with sound playing, the block's end is noted.
fn end_frame(h: &mut impl VidHooks, m: &mut Machine, esi: u32) -> Next {
    let esi = refill(h, m, esi);
    if m.stopped() {
        return Next::Return;
    }
    let al = m.r8(esi) as i8;
    m.w32(CURSOR, esi);
    m.w16(SHOWN, m.r16(SHOWN).wrapping_add(1));
    if dec16(m, LEFT) == 0 {
        return Next::Close;
    }
    if al >= 0x7C {
        return Next::Again;
    }
    if m.r8(AUDIO) == 3 {
        m.w8(BLOCK_DONE, 1);
    }
    Next::Return
}

/// C17D6: the player's step: a frame decoded when its wait is spent (no
/// sound) or when the sound asks for the next block.
pub fn step(m: &mut Machine, h: &mut impl VidHooks) -> Option<()> {
    m.guard(|m| step_in(h, m))
}

fn step_in(h: &mut impl VidHooks, m: &mut Machine) {
    if m.r32(DIGI_DRIVER) != 0xFFFF_FFFF && m.r8(AUDIO) == 3 {
        if m.r8(WANT) != 1 {
            return;
        }
        m.w8(WANT, 0);
        if m.r8(RESTART) == 1 {
            start_sample(h, m);
            m.w8(RESTART, 0);
        }
    } else if m.r16(WAIT) as i16 > 0 {
        return;
    }
    if m.r8(BLOCK_DONE) != 0 {
        m.w8(BLOCK_DONE, 0);
        m.w8(WANT, 0);
        m.w8(TOGGLE, 0);
        stop_sample(h, m);
        if m.stopped() {
            return;
        }
    }
    decode_in(h, m)
}

/// C1654: the movie at `name` opened at `x`, `y`: the stream buffer
/// placed ([147954]), the two sound buffers allocated and locked, the
/// sample structure cleared, the timer added (C1CDC at 60 Hz), the file
/// opened and its header read, the frame's place and the stream's first
/// FA00h bytes read, the first frame decoded.
pub fn open(m: &mut Machine, h: &mut impl VidHooks, x: u32, y: u32, name: u32) -> Option<()> {
    m.guard(|m| open_in(h, m, x, y, name))
}

fn open_in(h: &mut impl VidHooks, m: &mut Machine, x: u32, y: u32, name: u32) {
    m.w32(CONSUMED, 0);
    m.w32(X, x);
    m.w32(Y, y);
    m.w32(NAME, name);
    m.w8(AUDIO, 0);
    let s = m.r32(STREAM);
    m.w32(START, s);
    m.w32(END, s.wrapping_add(0xFA00));
    m.w32(MARK, s.wrapping_add(0xFA00 - 0x81));
    for b in [BUF0, BUF1] {
        let p = checked_malloc(m, 0x4000);
        m.w32(b, p);
        h.call(m, 0x9_94F0, &[p, 0x4000]);
        if m.stopped() {
            return;
        }
    }
    m.w8(TOGGLE, 0);
    m.w8(WANT, 0);
    m.w8(RESTART, 0);
    for i in 0..0xF0 {
        m.w8(SAMPLE + i, 0);
    }
    m.w16(LEAD, 0);
    m.w16(WAIT, 0);
    let t = h.call(m, 0x6_9B0E, &[TICK, 0x3C]);
    m.w32(TIMER, t);
    m.w16(HANDLE, 0);
    let r = int21(h, m, 0x3D00, 0, 0, m.r32(NAME));
    m.w16(HANDLE, r.eax as u16);
    let hd = m.r16(HANDLE) as u32;
    int21(h, m, 0x3F00, hd, 0xF, HEADER);
    if m.stopped() {
        return;
    }
    let row = m.r32(ROW_TABLE.wrapping_add(m.r32(Y).wrapping_mul(4)));
    m.w32(OFFSET, row.wrapping_add(m.r32(X)));
    let p = m.r32(PITCH);
    m.w32(SKIP, (p & 0xFFFF_0000) | (p as u16).wrapping_sub(m.r16(WIDTH)) as u32);
    m.w16(FLAGS_W, m.r16(FLAGS));
    m.w16(LEFT, m.r16(FRAMES));
    let w = m.r16(WIDTH);
    m.w32(WIDTH_D, w as u32);
    m.w16(WIDTH_W, w);
    let ht = m.r16(HEIGHT);
    m.w16(HEIGHT_ROWS, ht);
    m.w16(HEIGHT_W, ht);
    m.w16(SHOWN, 0);
    m.w8(BLOCK_DONE, 0);
    // C1B9A: the stream's first FA00h bytes
    let s = m.r32(START);
    m.w32(CURSOR, s);
    let hd = m.r16(HANDLE) as u32;
    int21(h, m, 0x3F00, hd, 0xFA00, s);
    if m.stopped() {
        return;
    }
    m.w8(DONE, 0);
    m.w16(WAIT, 0);
    decode_in(h, m)
}

/// C1500: play the movie `name` at `x`, `y` (`skippable`: a click or a
/// key ends it), the screen shown after each step; at its end the
/// palette it last sent (C1125) set again (12D851). 1, or 0 when the
/// file isn't there or no timer could be had (the sound buffers of an
/// earlier movie freed then). The clipping rectangle is kept.
pub fn play(m: &mut Machine, h: &mut impl VidHooks, name: u32, x: u32, y: u32, skippable: u32) -> Option<u32> {
    m.guard(|m| play_in(h, m, name, x, y, skippable))?
}

fn play_in(h: &mut impl VidHooks, m: &mut Machine, name: u32, x: u32, y: u32, skippable: u32) -> Option<u32> {
    let kept = CLIP.map(|a| m.r32(a));
    h.call(m, 0x9_94F0, &[0xC_1000, 0x4F1]);
    h.call(m, 0x9_94F0, &[0xC_1500, 0x907]);
    m.w32(SKIPPABLE, skippable);
    // 153718: the name copied
    let mut i = 0u32;
    loop {
        let c = m.r8(name.wrapping_add(i));
        m.w8(PATH.wrapping_add(i), c);
        if m.stopped() {
            return None;
        }
        if c == 0 {
            break;
        }
        i = i.wrapping_add(1);
    }
    // C0D28: there?
    let r = int21(h, m, 0x3D00, 0, 0, PATH);
    let there = !r.cf;
    if there {
        int21(h, m, 0x3E00, r.eax, 0, 0);
    }
    let mut result = 0;
    let opened = there && {
        open_in(h, m, x, y, PATH);
        if m.stopped() {
            return None;
        }
        m.r32(TIMER) != 0xFFFF_FFFF
    };
    if !opened {
        for b in [BUF0, BUF1] {
            let p = m.r32(b);
            checked_free(m, p);
            if m.stopped() {
                return None;
            }
        }
    } else {
        let (x, y) = (m.r32(X), m.r32(Y));
        let (w, ht) = (m.r16(WIDTH) as u32, m.r16(HEIGHT) as u32);
        m.w32(CLIP[0], x);
        m.w32(CLIP[2], w.wrapping_add(x));
        m.w32(CLIP[1], y);
        m.w32(CLIP[3], ht.wrapping_add(y));
        h.call(m, 0x14_395C, &[1]);
        loop {
            if m.r32(SKIPPABLE) != 0 {
                h.call(m, 0x12_B136, &[]);
                if m.r8(MOUSE) & 3 != 0 {
                    break;
                }
                if h.call(m, 0x14_27A8, &[]) as u8 != 0 {
                    break;
                }
            }
            step_in(h, m);
            if m.stopped() {
                return None;
            }
            h.call(m, 0x14_395C, &[1]);
            if m.r8(DONE) == 1 {
                break;
            }
        }
        close_in(h, m);
        h.call(m, 0x12_D851, &[PALETTE]);
        result = 1;
    }
    if m.stopped() {
        return None;
    }
    h.call(m, 0x9_957D, &[0xC_1000]);
    h.call(m, 0x9_957D, &[0xC_1500]);
    for (a, v) in CLIP.iter().zip(kept) {
        m.w32(*a, v);
    }
    Some(result)
}

/// intro.c's file name, for the checked clears.
const INTRO_C: u32 = 0x17_0B88;
const VGA: u32 = 0xA_0000;

/// A0040 of FA00h zeroes at `dst` (intro.c's `line`): the VGA's page goes
/// to the hooks (in this flat memory it is the game's code).
fn clear(h: &mut impl VidHooks, m: &mut Machine, dst: u32, line: u32) {
    if dst == VGA {
        h.call(m, 0xA_0040, &[dst, 0, 0xFA00, INTRO_C, line, 4]);
    } else {
        memset_at(m, dst, 0, 0xFA00, INTRO_C, line, 4);
    }
}

/// The mouse read until no button is down.
fn wait_release(h: &mut impl VidHooks, m: &mut Machine) {
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return;
        }
    }
}

fn movie(h: &mut impl VidHooks, m: &mut Machine, file: u32, x: u32) -> Option<()> {
    wait_release(h, m);
    let p = crate::disk::path(m, file)?;
    if h.plays() {
        play_in(h, m, p, x, 0, 1)?;
    }
    Some(())
}

/// 3A325: the intro: ANIM0001.VID played (skippable), the VGA and the
/// screen cleared, the mouse let go, the VGA cleared again, the game's
/// palette back (4FF2E).
pub fn intro(m: &mut Machine, h: &mut impl VidHooks) -> Option<()> {
    m.guard(|m| intro_in(h, m))?
}

fn intro_in(h: &mut impl VidHooks, m: &mut Machine) -> Option<()> {
    movie(h, m, 0x17_0B7B, 0)?;
    clear(h, m, VGA, 0x22);
    clear(h, m, m.r32(SCREEN), 0x23);
    wait_release(h, m);
    clear(h, m, VGA, 0x27);
    h.call(m, 0x4_FF2E, &[]);
    (!m.stopped()).then_some(())
}

/// 3AF3F: the new game's movies: ANIM0000.VID, ANIM0011.VID and DAG2.VID
/// (at x 20h), each skippable, the VGA and the screen cleared after each.
pub fn new_game(m: &mut Machine, h: &mut impl VidHooks) -> Option<()> {
    m.guard(|m| new_game_in(h, m))?
}

fn new_game_in(h: &mut impl VidHooks, m: &mut Machine) -> Option<()> {
    clear(h, m, VGA, 0x166);
    for (file, x, line) in [(0x17_0C1B, 0, 0x16B), (0x17_0C28, 0, 0x171), (0x17_0C35, 0x20, 0x177)] {
        movie(h, m, file, x)?;
        clear(h, m, VGA, line);
        clear(h, m, m.r32(SCREEN), line + 1);
    }
    h.call(m, 0x4_FF2E, &[]);
    (!m.stopped()).then_some(())
}
