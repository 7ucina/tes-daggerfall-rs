//! career.c's biography viewer: the screen 255B7 (BIO.DAT's lines over
//! lgbk00i0.img, 21 a page), its page down 254E2 and page up 25539 (the
//! buttons' table at 17A002 reaches them), the page drawn 2576B and the
//! lines counted 2581C; and 24BD9, a background answer picked at random.

use crate::cstring;
use crate::machine::Machine;

/// The calls by address of these routines.
pub trait BioHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, EBX,
    /// ECX, then the stack's); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const CAREER_C: u32 = 0x17_0738;
/// The top line's number.
pub const LINE: u32 = 0x19_6D68;
/// BIO.DAT's text, its end and its line count.
pub const TEXT: u32 = 0x19_6D6C;
pub const END: u32 = 0x19_6D70;
pub const LINES: u32 = 0x19_6D74;
/// The top line.
pub const TOP: u32 = 0x19_6D78;
const PICTURE: u32 = 0x19_5BE8;
const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HELD: u32 = 0x19_6279;
/// The questionnaire's answer count and the answer taken (words).
const ANSWERS: u32 = 0x19_0D64;
const ANSWER: u32 = 0x19_0D66;
/// The question's window, 0Ch an entry; the answers' boxes from the second.
const ANSWER_BOXES: u32 = 0x17_9F74;
/// The source the click sound is played from.
const CAMERA: u32 = 0x19_5AA4;
/// The buttons: x0, y0, x1, y1 (words) and the handler, 0Ch each.
const BUTTONS: u32 = 0x17_A002;
const PAGE: u32 = 0x15;

fn ok(m: &Machine) -> Option<()> {
    if m.stopped() { None } else { Some(()) }
}

/// 254E2: a page down: unless the page would pass the last line
/// ([196D68] + 15h not below [196D74], signed), 21 lines skipped.
pub fn page_down(m: &mut Machine) -> Option<()> {
    if m.r32(LINE).wrapping_add(PAGE) as i32 >= m.r32(LINES) as i32 {
        return Some(());
    }
    for _ in 0..PAGE {
        loop {
            let p = m.r32(TOP);
            m.w32(TOP, p.wrapping_add(1));
            let c = m.r8(p);
            ok(m)?;
            if c == 0 {
                break;
            }
        }
        m.w32(LINE, m.r32(LINE).wrapping_add(1));
    }
    Some(())
}

/// 25539: a page up: unless at the text's start, 21 times back two bytes
/// and on to the NUL before (the line count down one); past the start
/// (unsigned) the start and line 0.
pub fn page_up(m: &mut Machine) -> Option<()> {
    if m.r32(TOP) == m.r32(TEXT) {
        return Some(());
    }
    for _ in 0..PAGE {
        m.w32(TOP, m.r32(TOP).wrapping_sub(2));
        loop {
            let c = m.r8(m.r32(TOP));
            ok(m)?;
            if c == 0 {
                break;
            }
            m.w32(TOP, m.r32(TOP).wrapping_sub(1));
        }
        m.w32(LINE, m.r32(LINE).wrapping_sub(1));
    }
    if m.r32(TOP) < m.r32(TEXT) {
        m.w32(TOP, m.r32(TEXT));
        m.w32(LINE, 0);
    }
    Some(())
}

/// 2581C: the lines from [196D6C] to [196D70] (each through its NUL).
pub fn count_lines(m: &mut Machine) -> Option<u32> {
    let mut p = m.r32(TEXT);
    let mut n = 0u32;
    while p < m.r32(END) {
        n = n.wrapping_add(1);
        let k = cstring::strlen(m, p);
        ok(m)?;
        p = p.wrapping_add(k).wrapping_add(1);
    }
    Some(n)
}

/// 2576B: a page drawn: the picture onto the screen (checked memcpy of
/// FA00h, career.c 203h), up to 21 lines from the top one (7CA1F at x 0Ah,
/// y 19h + 7·i, 91h, 9Ch) before the text's end, the screen shown
/// (8059B), the button state kept as held ([196279]), the mouse read
/// (12B136) and CDD81(1).
pub fn draw(m: &mut Machine, h: &mut impl BioHooks) -> Option<()> {
    let mut p = m.r32(TOP);
    let screen = m.r32(0x14_3550);
    let pic = m.r32(PICTURE);
    cstring::memcpy_at(m, screen, pic, 0xFA00, CAREER_C, 0x203, 4);
    ok(m)?;
    let mut i = 0u32;
    while p < m.r32(END) && (i as i32) < PAGE as i32 {
        let y = (i.wrapping_mul(7).wrapping_add(0x19) as u16) as i16 as i32 as u32;
        h.call(m, 0x7_CA1F, &[p, 0xA, y, 0x91, 0x9C]);
        ok(m)?;
        let k = cstring::strlen(m, p);
        ok(m)?;
        p = p.wrapping_add(k).wrapping_add(1);
        i += 1;
    }
    h.call(m, 0x8_059B, &[]);
    ok(m)?;
    m.w8(HELD, m.r8(MOUSE));
    h.call(m, 0x12_B136, &[]);
    ok(m)?;
    h.call(m, 0xCD_D81, &[1]);
    ok(m)
}

/// 255B7: the biography: lgbk00i0.img and BIO.DAT loaded (6CB53), the
/// page's sound (69938(EDh, [195AA4], 64h)), the text's end (its start +
/// the read length [C0BA8]) and its lines; then pages drawn until a fresh
/// left click ([12AC00] bit 1 down, [196279]'s not) lands strictly inside
/// the third button (the first two run their handlers, 25539 and 254E2,
/// by the table's address); both freed after (A0024, career.c 1FAh / 1FBh,
/// unless 0 or 97979797h) and marked.
pub fn show(m: &mut Machine, h: &mut impl BioHooks) -> Option<()> {
    let pic = h.call(m, 0x6_CB53, &[0x17_077B, 0]);
    ok(m)?;
    m.w32(PICTURE, pic);
    let text = h.call(m, 0x6_CB53, &[0x17_075D, 0]);
    ok(m)?;
    m.w32(TEXT, text);
    m.w32(TOP, text);
    let at = m.r32(0x19_5AA4);
    h.call(m, 0x6_9938, &[0xED, at, 0x64]);
    ok(m)?;
    m.w32(END, m.r32(TEXT).wrapping_add(m.r32(0xC_0BA8)));
    let n = count_lines(m)?;
    m.w32(LINES, n);
    m.w32(LINE, 0);
    let mut done = false;
    while !done {
        draw(m, h)?;
        if m.r8(MOUSE) & 1 == 0 || m.r8(HELD) & 1 != 0 {
            continue;
        }
        for i in 0..3u32 {
            let b = BUTTONS + i * 0xC;
            let x = m.r16(0x12_AC04) as i16;
            let y = m.r16(0x12_AC06) as i16;
            let inside = x > m.r16(b) as i16
                && x < m.r16(b + 4) as i16
                && y > m.r16(b + 2) as i16
                && y < m.r16(b + 6) as i16;
            if !inside {
                continue;
            }
            if i == 2 {
                done = true;
            } else {
                match m.r32(b + 8) {
                    0x2_5539 => page_up(m)?,
                    0x2_54E2 => page_down(m)?,
                    t => {
                        h.call(m, t, &[]);
                        ok(m)?;
                    }
                }
            }
        }
    }
    for (a, line) in [(TEXT, 0x1FA), (PICTURE, 0x1FB)] {
        let p = m.r32(a);
        if p != 0 && p != 0x9797_9797 {
            h.call(m, 0xA_0024, &[p, CAREER_C, line]);
            ok(m)?;
            m.w32(a, 0x9797_9797);
        }
    }
    Some(())
}

/// 24AB1: the player's click on an answer. [190D66] -1; the mouse read
/// (12B136) until its button is up; then until an answer is taken: read
/// with the cursor moved to the mouse (12B2D3(x, y)) and a frame shown
/// (CDD81(1)) until a button is down, read until it is let go, and each
/// of the [190D64] answers (sign-extended; the window entry +1 at
/// 179F74, 0Ch each: x0, y0, x1, y1) strictly holding the mouse takes
/// it, its click sound (69938(CBh, [195AA4], 64h)) played; the last such
/// answer is kept.
pub fn click_answer(m: &mut Machine, h: &mut impl BioHooks) -> Option<()> {
    m.w16(ANSWER, 0xFFFF);
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
        ok(m)?;
    }
    while m.r16(ANSWER) as i16 == -1 {
        while m.r8(MOUSE) == 0 {
            h.call(m, 0x12_B136, &[]);
            let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
            h.call(m, 0x12_B2D3, &[x as u32, y as u32]);
            h.call(m, 0xC_DD81, &[1]);
            ok(m)?;
        }
        while m.r8(MOUSE) != 0 {
            h.call(m, 0x12_B136, &[]);
            ok(m)?;
        }
        let mut i = 0i32;
        while (m.r16(ANSWERS) as i16 as i32) > i {
            let e = ANSWER_BOXES + (i as u32).wrapping_add(1).wrapping_mul(0xC);
            let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
            let w = |m: &Machine, k: u32| m.r16(e.wrapping_add(k)) as i16;
            if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
                h.call(m, 0x6_9938, &[0xCB, m.r32(CAMERA), 0x64]);
                m.w16(ANSWER, i as u16);
            }
            ok(m)?;
            i += 1;
        }
    }
    Some(())
}

/// 24BD9: [190D66] a pick of 0..[190D64]-1 (7D6AE, the count
/// sign-extended).
pub fn pick_answer(m: &mut Machine) {
    let n = m.r16(0x19_0D64) as i16 as i32;
    let v = crate::random::range(m, 0, n.wrapping_sub(1)).unwrap_or(0);
    m.w16(0x19_0D66, v as u16);
}
