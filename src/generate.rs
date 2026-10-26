//! generate.c: character creation's last screens, once the class is chosen
//! (9063D): the name, the face, the attribute roll with its bonus points,
//! the skills' bonus points and the reflexes, then the summary; the
//! screens' shared frame (90C3A), their button loop (90FA1) and the name
//! entry (custom.c's 53A89).
//!
//! Drawing runs for real (the picture copies 144F68 / 144FB4, the text
//! 7CA1F / 7CA85, the font 12DB50); the rules of the roll and the bonus
//! points are custom.rs's. Input, the per-frame input 425F2, the text
//! field (8C566 / 8C5C9), messages, sound, the file loads and the flips to
//! the VGA page are hooks.
//!
//! State: [1AA41A] the screens shown (1 name, 2 face, 4 attributes, 8
//! skills, 10h reflexes; FFh the summary, every part at once); [195BE8]
//! the backdrop picture, [1AA410] the faces (CIF), [195B5C] the attribute
//! cursor, [195B60] the skill cursor, [1AA414] the reflexes' highlights;
//! the buttons' table at 18801C (x0, y0, x1, y1 words, a handler dword):
//! the clicks strictly inside a rectangle run its handler.

use crate::cstring::memcpy_at;
use crate::heap::release;
use crate::machine::Machine;
use crate::text::TextHooks;

pub const PLAYER: u32 = 0x19_5BE0;
pub const CLASS: u32 = 0x19_5BEC;
pub const MODE: u32 = 0x1A_A41A;
pub const BACK: u32 = 0x19_5BE8;
pub const FACES: u32 = 0x1A_A410;
pub const ATTR_CURSOR: u32 = 0x19_5B5C;
pub const SKILL_CURSOR: u32 = 0x19_5B60;
pub const REFLEXES: u32 = 0x1A_A414;
/// The buttons: 28h of (x0, y0, x1, y1 words, handler dword).
pub const BUTTONS: u32 = 0x18_801C;
/// The mouse buttons as the frame began (a click is fresh when 0).
pub const HELD: u32 = 0x19_6279;
pub const POINTS: u32 = 0x19_0D64;
/// The three skill groups' cursor rows (words), points left (190DEA..)
/// and selected slots (190DF0..).
pub const SKILL_ROWS: u32 = 0x19_0DE4;
pub const SKILL_POINTS: u32 = 0x19_0DEA;
pub const SKILL_SLOT: u32 = 0x19_0DF0;
/// The 12 class skills' values before the bonus points (the floor).
pub const SKILL_FLOOR: u32 = 0x19_0CEE;
pub const ATTR_ROW: u32 = 0x19_0D6A;
/// Set once the summary's roll (91A99 with [1AA41A] FFh) ends the loop.
pub const DONE: u32 = 0x19_0BE8;
pub const TICK: u32 = 0x19_0BE4;
pub const TICKS: u32 = 0x46C;
pub const MOUSE_BUTTONS: u32 = 0x12_AC00;
pub const MOUSE_X: u32 = 0x12_AC04;
pub const MOUSE_Y: u32 = 0x12_AC06;
pub const LINE_HEIGHT: u32 = 0x12_DA44;
pub const SCREEN: u32 = 0x14_3550;
pub const NAME_BUF: u32 = 0x19_03A4;
pub const TEXT_BUF: u32 = 0x19_0B44;
pub const SKILL_NAMES: u32 = 0x17_CC27;
pub const GENERATE_C: u32 = 0x17_6F41;
pub const CUSTOM_C: u32 = 0x17_5420;
const FREED: u32 = 0x9797_9797;

// the pictures' names
pub const TAMRIEL: u32 = 0x17_6F28;
pub const CHAR00: u32 = 0x17_6F34;
pub const FACES_FMT: u32 = 0x17_6F4C;
pub const CHAR01: u32 = 0x17_6F5B;
pub const CHAR02: u32 = 0x17_6F68;
pub const CUST09: u32 = 0x17_6F75;
pub const CHAR03: u32 = 0x17_6F82;
pub const CHAR03_1: u32 = 0x17_6F8F;
pub const CHAR05: u32 = 0x17_6F9C;
pub const CHAR05_1: u32 = 0x17_6FA9;
pub const CHAR04: u32 = 0x17_6FB6;

/// The derived figures' text codes (%dam %enc %spt %mad %thd %hea) and
/// where the attribute screen draws them; the last is drawn twice.
const FIGURES: [(u32, i32, i32); 6] = [
    (0x17_6FC3, 0x53, 0x16),
    (0x17_6FC8, 0x67, 0x20),
    (0x17_6FCD, 0x70, 0x31),
    (0x17_6FD2, 0x79, 0x47),
    (0x17_6FD7, 0x61, 0x5D),
    (0x17_6FDC, 0x65, 0x6E),
];

pub trait GenerateHooks: TextHooks {
    /// 6CB53: load the data file named at `name` into `dest` (0: a new
    /// block); the block. None where the original stops.
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32>;
    /// The checked memcpy (A1023) of the screen to the VGA page A0000h at
    /// line `line` of `file` (generate.c, custom.c): a flip.
    fn flip(&mut self, m: &mut Machine, file: u32, line: u32);
    /// 12B136: read the mouse (12AC00..). False when no more input comes
    /// (the screens wait for ever: the port stops there).
    fn mouse(&mut self, m: &mut Machine) -> bool;
    /// 12B2D3: draw the mouse cursor at (x, y).
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32);
    /// 12B2EB / 12B3ED: hide / show the mouse.
    fn hide_mouse(&mut self, m: &mut Machine);
    fn show_mouse(&mut self, m: &mut Machine);
    /// 425F2: the per-frame input. None where it stops.
    fn frame(&mut self, m: &mut Machine) -> Option<()>;
    /// 3F358: present the frame.
    fn present(&mut self, m: &mut Machine);
    /// 3F09F: message box `id` of `kind`.
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32);
    /// 3F181: notice `id` of `kind`.
    fn notice(&mut self, m: &mut Machine, id: u32, kind: u32);
    /// 8C566: open the text field on `buf`, at most `n` characters.
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32);
    /// 8C5C9: a frame of the text field: nonzero once Enter ends it. None
    /// where it stops.
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32>;
    /// 6998C: play sound `n`.
    fn sound(&mut self, m: &mut Machine, n: u32);
}

fn sx16(v: u16) -> i32 {
    v as i16 as i32
}

fn player(m: &Machine) -> u32 {
    m.r32(PLAYER)
}

fn class(m: &Machine) -> u32 {
    m.r32(CLASS)
}

fn ok(m: &Machine) -> Option<()> {
    if m.faulted() {
        None
    } else {
        Some(())
    }
}

/// Free the block a pointer holds (A0024 at generate.c's `line`) unless 0
/// or already freed, and mark it freed.
fn free_at(m: &mut Machine, ptr: u32, line: u32) -> Option<()> {
    let p = m.r32(ptr);
    if p != 0 && p != FREED {
        release(m, p, GENERATE_C, line);
        ok(m)?;
        m.w32(ptr, FREED);
    }
    Some(())
}

/// 9117A: the face chosen ([player+80h]) from the faces' records (each
/// +0Ah bytes past its 0Ch header), drawn keyed at its own place, lifted
/// to keep its bottom above row 3Fh.
pub fn face(m: &mut Machine) -> Option<()> {
    let mut rec = m.r32(FACES);
    let n = m.r8(player(m) + 0x80) as i32;
    for _ in 0..n {
        rec = rec.wrapping_add(m.r16(rec.wrapping_add(0xA)) as u32).wrapping_add(0xC);
        ok(m)?;
    }
    let y = m.r16(rec.wrapping_add(2)) as u32;
    let h = m.r16(rec.wrapping_add(6)) as u32;
    let t = y.wrapping_add(0x10).wrapping_add(h);
    let off = if (t as i32) < 0x3F { 0x10 } else { 0x10u32.wrapping_sub(t.wrapping_sub(0x3F)) };
    let x = m.r16(rec) as u32;
    let w = m.r16(rec.wrapping_add(4)) as u32;
    ok(m)?;
    crate::screen::picture(m, x.wrapping_add(0x18) as i32, y.wrapping_add(off) as i32, w as i32, h as i32, rec.wrapping_add(0xC))
}

/// A0DD9 then 7CA85: the signed number `v` centred on x with a shadow.
fn number(m: &mut Machine, v: i32, x: i32, y: i32) -> Option<()> {
    crate::printf::itoa(m, v as u32, NAME_BUF, 10);
    crate::screen::text_centred_in(m, NAME_BUF, x, y, 0x91, 0x8D)
}

/// 91247: the attribute screen: the cursor at the selected row, the eight
/// attributes and the bonus points left, the carry weight (50344) and -
/// but on the summary - the derived figures.
pub fn attributes(m: &mut Machine, h: &mut impl GenerateHooks) -> Option<()> {
    let cur = m.r32(ATTR_CURSOR);
    let w = m.r16(cur.wrapping_add(4)) as i32;
    let ht = m.r16(cur.wrapping_add(6)) as i32;
    ok(m)?;
    crate::screen::picture(m, 0x2C, sx16(m.r16(ATTR_ROW)), w, ht, cur.wrapping_add(0xC))?;
    m.w8(0x12_B508, 0x92);
    let mid = (sx16(m.r16(0x18_8110)) + sx16(m.r16(0x18_810C))) >> 1;
    let mid = sx16(mid as u16);
    crate::screen::font_select(m, 4);
    for i in 0..8u32 {
        let lh = m.r16(LINE_HEIGHT);
        let y = sx16(m.r16(BUTTONS + 6 + (i + 0x14) * 0xC).wrapping_sub(lh).wrapping_add(1));
        let v = sx16(m.r16(player(m).wrapping_add(i * 2) + 0x20));
        ok(m)?;
        number(m, v, mid, y)?;
    }
    let lh = m.r16(LINE_HEIGHT);
    let y = sx16(m.r16(ATTR_ROW).wrapping_add(0xD).wrapping_sub(lh).wrapping_add(1));
    number(m, sx16(m.r16(POINTS)), 0x33, y)?;
    crate::newgame::carry_weight(m, player(m), class(m));
    ok(m)?;
    if m.r8(MODE) != 0xFF {
        for (i, &(code, x, y)) in FIGURES.iter().enumerate() {
            crate::text::expand(m, h, code, TEXT_BUF)?;
            crate::screen::text_in(m, TEXT_BUF, x, y, 0x91, 0x8D)?;
            if i == FIGURES.len() - 1 {
                crate::screen::text_in(m, TEXT_BUF, 0x7A, 0x78, 0x91, 0x8D)?;
            }
        }
    }
    Some(())
}

/// 914C8: the skill screen: the three groups' cursors with their points
/// left, the class's 12 skills' names and values.
pub fn skills(m: &mut Machine) -> Option<()> {
    for i in 0..3u32 {
        let pic = m.r32(SKILL_CURSOR);
        let w = m.r16(pic.wrapping_add(4)) as i32;
        let ht = m.r16(pic.wrapping_add(6)) as i32;
        let row = m.r16(SKILL_ROWS + i * 2);
        ok(m)?;
        crate::screen::blit(m, 0xCB, sx16(row), w, ht, pic.wrapping_add(0xC))?;
        let y = sx16(row.wrapping_sub(m.r16(LINE_HEIGHT)).wrapping_add(9));
        number(m, sx16(m.r16(SKILL_POINTS + i * 2)), 0xDD, y)?;
    }
    for i in 0..12u32 {
        let skill = m.r8(class(m).wrapping_add(i + 0x10)) as u32;
        let b = BUTTONS + (i + 2) * 0xC;
        let name = m.r32(SKILL_NAMES.wrapping_add(skill * 4));
        let x = sx16(m.r16(b).wrapping_add(2));
        let y = sx16(m.r16(b + 2).wrapping_add(1));
        ok(m)?;
        crate::screen::text_in(m, name, x, y, 0x91, 0x8D)?;
        let v = sx16(m.r16(player(m).wrapping_add(skill * 6) + 0x9D));
        ok(m)?;
        number(m, v, 0xC0, y)?;
    }
    Some(())
}

/// 90C3A: one frame of the screens: the backdrop, the parts [1AA41A]
/// shows, the reflexes' highlight (and once their notice 133h), the name
/// on the summary, the per-frame input (not on the name screen), the
/// cursor. Nonzero when a click lands strictly inside (107h..12Dh,
/// ACh..C1h): the name screen's "done" corner.
pub fn frame(m: &mut Machine, h: &mut impl GenerateHooks) -> Option<u32> {
    m.w8(HELD, m.r8(MOUSE_BUTTONS));
    if !h.mouse(m) {
        return None;
    }
    let (scr, back) = (m.r32(SCREEN), m.r32(BACK));
    memcpy_at(m, scr, back, 64000, GENERATE_C, 0xB5, 4);
    ok(m)?;
    if m.r8(MODE) & 2 != 0 {
        face(m)?;
    }
    if m.r8(MODE) & 4 != 0 {
        attributes(m, h)?;
    }
    if m.r8(MODE) & 8 != 0 {
        skills(m)?;
    }
    if m.r8(MODE) & 0x10 != 0 {
        let (dx, dy) = if m.r8(MODE) == 0xFF { (0x77u32, 0xFFFF_FFCBu32) } else { (0, 0) };
        let r = m.r8(player(m) + 0x82) as u32;
        let src = m.r32(REFLEXES).wrapping_add(0xC).wrapping_add(r * 0x252);
        let y = dy.wrapping_add(r * 9 + 0x94);
        ok(m)?;
        crate::screen::blit(m, dx.wrapping_add(0x7F) as i32, y as i32, 0x42, 9, src)?;
    }
    if m.r8(MODE) & 0x10 != 0 && m.r8(MODE) != 0xFF && m.r8(0x19_6270) != 4 {
        h.notice(m, 0x133, 4);
        m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x40);
        m.w16(0x19_5F34, 0x7D);
    }
    if m.r8(MODE) == 0xFF && m.r8(0x19_6274) != 8 {
        crate::screen::text_in(m, player(m), 0x50, 5, 0x91, 0x8D)?;
    }
    if m.r8(MODE) & 1 == 0 {
        h.frame(m)?;
    }
    h.present(m);
    m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
    h.cursor(m, sx16(m.r16(MOUSE_X)), sx16(m.r16(MOUSE_Y)));
    let x = sx16(m.r16(MOUSE_X));
    let y = sx16(m.r16(MOUSE_Y));
    let hit = m.r8(MODE) != 0 && m.r8(MOUSE_BUTTONS) != 0 && x > 0x107 && x < 0x12D && y > 0xAC && y < 0xC1;
    Some(hit as u32)
}

/// 9169B: select skill slot `i` (2..0Dh) in its group of three: the
/// group's cursor row, its raise/lower buttons' rows, the slot.
pub fn select_skill(m: &mut Machine, i: u32) {
    let row = m.r16(BUTTONS + 2 + i.wrapping_mul(0xC));
    let (cur, up, down, n) = match i.wrapping_sub(2) {
        0..=2 => (0, 0x18_80C6, 0x18_80D2, 0),
        3..=5 => (2, 0x18_80DE, 0x18_80EA, 1),
        _ => (4, 0x18_80F6, 0x18_8102, 2),
    };
    m.w16(SKILL_ROWS + cur, row);
    m.w16(up, row);
    m.w16(down, row);
    m.w16(up + 4, row.wrapping_add(8));
    m.w16(down + 4, row.wrapping_add(8));
    m.w16(SKILL_SLOT + n * 2, i.wrapping_sub(2) as u16);
}

/// 91817: buttons 0Eh..13h: an even one takes a point back from its
/// group's selected skill (down to its value before the points), an odd
/// one spends one on it - no more often than every six ticks.
pub fn step_skill(m: &mut Machine, button: u32) {
    let now = m.r32(TICKS);
    if now.wrapping_sub(m.r32(TICK)) < 6 {
        return;
    }
    m.w32(TICK, m.r32(TICKS));
    let u = button.wrapping_sub(0xE);
    let g = ((u as i32) >> 1) as u32;
    let points = SKILL_POINTS.wrapping_add(g.wrapping_mul(2));
    let odd = u & 1 != 0;
    if m.r16(points) == 0 && odd {
        return;
    }
    let slot = sx16(m.r16(SKILL_SLOT.wrapping_add(g.wrapping_mul(2)))) as u32;
    let skill = m.r8(class(m).wrapping_add(slot) + 0x10) as u32;
    let a = player(m) + 0x9D + skill * 6;
    let floor = m.r8(SKILL_FLOOR.wrapping_add(slot)) as i8 as i32;
    if m.r8(a) as i32 == floor && !odd {
        return;
    }
    if odd {
        m.w8(a, m.r8(a).wrapping_add(1));
        m.w16(points, m.r16(points).wrapping_sub(1));
    } else {
        m.w8(a, m.r8(a).wrapping_sub(1));
        m.w16(points, m.r16(points).wrapping_add(1));
    }
}

/// The custom.rs rules a button runs through these hooks (sound only).
struct Rules<'a, H: GenerateHooks>(&'a mut H);

impl<H: GenerateHooks> Rules<'_, H> {
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.0.sound(m, n);
    }
}

/// Button `i`'s handler (the table's dword), as 90FA1 calls it with EAX =
/// i. None where it stops.
pub fn button(m: &mut Machine, h: &mut impl GenerateHooks, i: u32) -> Option<()> {
    let handler = m.r32(BUTTONS + 8 + i * 0xC);
    match handler {
        0x9_1657 => {}
        0x9_166F => {
            let p = player(m);
            name_entry(m, h, p, 0x1F)?;
        }
        0x9_169B => select_skill(m, i),
        0x9_1817 => step_skill(m, i),
        0x9_17F0 => crate::custom::select_rolled_attribute(m, sx16(i.wrapping_sub(0x14) as u16)),
        0x9_1C91 => crate::custom::save_roll(m),
        0x9_1BFB => crate::custom::restore_roll(m),
        0x9_190C => crate::custom::step_attribute(m, i as i32),
        0x9_1A99 => {
            let mut r = Rules(h);
            crate::custom::roll_attributes_with(m, &mut |m, n| r.sound(m, n));
        }
        0x9_19FE => {
            if m.r8(HELD) == 0 {
                let a = player(m) + 0x80;
                m.w8(a, m.r8(a).wrapping_sub(1));
                if m.r8(a) > 10 {
                    m.w8(a, 9);
                }
            }
        }
        0x9_1A4B => {
            if m.r8(HELD) == 0 {
                let a = player(m) + 0x80;
                m.w8(a, ((m.r8(a) as u32 + 1) % 10) as u8);
            }
        }
        0x9_114E => m.w8(player(m) + 0x82, (i as u8).wrapping_sub(0x23)),
        _ => return None,
    }
    ok(m)
}

/// 90FA1: the buttons `first`..=`last` run each frame until the summary's
/// roll ends the loop (1), or - with no points left anywhere - a fresh
/// click on button 0 (0); a click there with points left: message 0Eh.
pub fn buttons(m: &mut Machine, h: &mut impl GenerateHooks, first: i32, last: i32) -> Option<u32> {
    loop {
        frame(m, h)?;
        h.flip(m, GENERATE_C, 0xEE);
        let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
        if m.r8(MOUSE_BUTTONS) != 0
            && m.r8(HELD) == 0
            && x > m.r16(BUTTONS) as i16
            && x < m.r16(BUTTONS + 4) as i16
            && y > m.r16(BUTTONS + 2) as i16
            && y < m.r16(BUTTONS + 6) as i16
        {
            if m.r16(POINTS) == 0 && (0..3).all(|g| m.r16(SKILL_POINTS + g * 2) == 0) {
                return Some(0);
            }
            h.message(m, 0xE, 1);
        }
        let mut x = sx16(m.r16(MOUSE_X));
        let mut y = sx16(m.r16(MOUSE_Y));
        let mut i = first;
        while i <= last {
            if m.r8(MODE) == 0xFF && i == 0x23 {
                x = x.wrapping_sub(0x77);
                y = y.wrapping_add(0x35);
            }
            let b = BUTTONS.wrapping_add((i as u32).wrapping_mul(0xC));
            if m.r8(MOUSE_BUTTONS) != 0
                && sx16(m.r16(b)) < x
                && sx16(m.r16(b + 4)) > x
                && sx16(m.r16(b + 2)) < y
                && sx16(m.r16(b + 6)) > y
            {
                button(m, h, i as u32)?;
            }
            i += 1;
        }
        if m.r32(DONE) != 0 {
            return Some(1);
        }
    }
}

/// 53A89 (custom.c): the name typed into `buf` (at most `n`): the text
/// field at (100, 5) run each frame after the screen's frame 90C3A (whose
/// "done" click ends it at once - the mouse left hidden) until Enter.
pub fn name_entry(m: &mut Machine, h: &mut impl GenerateHooks, buf: u32, n: u32) -> Option<()> {
    h.hide_mouse(m);
    m.w16(0x19_5F36, 100);
    m.w16(0x19_5F38, 5);
    h.field_open(m, buf, sx16(n as u16) as u32);
    loop {
        if frame(m, h)? != 0 {
            return Some(());
        }
        let done = h.field_frame(m)? != 0;
        h.flip(m, CUSTOM_C, 0x16C);
        if done {
            h.show_mouse(m);
            return Some(());
        }
    }
}

/// 90E79: the screens' pictures freed, [1AA41A] cleared.
pub fn close(m: &mut Machine) -> Option<()> {
    m.w8(MODE, 0);
    free_at(m, FACES, 0xE0)?;
    free_at(m, SKILL_CURSOR, 0xE1)?;
    free_at(m, ATTR_CURSOR, 0xE2)?;
    free_at(m, REFLEXES, 0xE3)?;
    free_at(m, BACK, 0xE4)
}

fn load(m: &mut Machine, h: &mut impl GenerateHooks, name: u32, dest: u32) -> Option<u32> {
    let v = h.load_file(m, name, dest)?;
    ok(m)?;
    Some(v)
}

/// The faces' file name (A0ED9 at generate.c 75h / 9Bh, then the sprintf
/// A0F5C of 176F4Ch with the sex and the race) into 1903A4, loaded.
fn load_faces(m: &mut Machine, h: &mut impl GenerateHooks, line: u32) -> Option<()> {
    crate::heap::mc_site(m, GENERATE_C, line);
    let p = player(m);
    let race = m.r8(p + 0x43) as u32;
    let sex = (m.r16(p + 0x40) & 1) as u32;
    crate::printf::sprintf_args(m, NAME_BUF, FACES_FMT, &[sex, race])?;
    ok(m)?;
    let f = load(m, h, NAME_BUF, 0)?;
    m.w32(FACES, f);
    Some(())
}

/// 9063D: the screens after the class is chosen. The skills untrained get
/// 3..6 and the class's 12 a bonus by slot (their values kept at 190CEE),
/// level 1, the map loaded, the points cleared, the name blanked, every
/// attribute (base and current) 5 down; then the name (until one is
/// given), the face, the roll, the skills' points, the reflexes; the
/// summary (the attributes' current values copied from the base, the
/// level sum 3D113 at +58h). Its loop's result: 1 when the summary's roll
/// ends it, 0 when the player is done with it.
pub fn generate(m: &mut Machine, h: &mut impl GenerateHooks) -> Option<u32> {
    m.w8(0x1A_A418, 0);
    for i in 0..0x23u32 {
        let a = player(m).wrapping_add(i * 6) + 0x9D;
        if m.r16(a) == 0 {
            let v = crate::random::range(m, 3, 6).unwrap_or(3);
            m.w16(player(m).wrapping_add(i * 6) + 0x9D, v as u16);
        }
        ok(m)?;
    }
    for i in 0..0xCu32 {
        let skill = m.r8(class(m) + i + 0x10) as u32;
        let a = player(m).wrapping_add(skill * 6) + 0x9D;
        m.w16(a, m.r16(a).wrapping_add(m.r8(0x18_81FC + i) as u16));
        m.w8(SKILL_FLOOR + i, m.r16(a) as u8);
        ok(m)?;
    }
    m.w8(player(m) + 0x81, 1);
    let work = m.r32(0x19_5C44);
    load(m, h, TAMRIEL, work)?;
    for a in [0x19_0D70, POINTS, 0x19_0DEE, 0x19_0DEC, 0x19_0DEA] {
        m.w16(a, 0);
    }
    m.w32(DONE, 0);
    m.w8(player(m), 0);
    m.w8(0x12_B508, 0x92);
    for i in 0..8u32 {
        for base in [0x20, 0x30] {
            let a = player(m).wrapping_add(i * 2) + base;
            m.w16(a, m.r16(a).wrapping_sub(5));
        }
    }
    ok(m)?;
    while m.r8(player(m)) == 0 {
        m.w8(MODE, 1);
        let b = load(m, h, CHAR00, 0)?;
        m.w32(BACK, b);
        let p = player(m);
        name_entry(m, h, p, 0x1F)?;
        free_at(m, BACK, 0x72)?;
    }
    load_faces(m, h, 0x75)?;
    m.w8(MODE, 2);
    let b = load(m, h, CHAR01, 0)?;
    m.w32(BACK, b);
    buttons(m, h, 0x21, 0x22)?;
    free_at(m, BACK, 0x7A)?;
    free_at(m, FACES, 0x7B)?;
    let mut r = Rules(h);
    crate::custom::roll_attributes_with(m, &mut |m, n| r.sound(m, n));
    ok(m)?;
    m.w8(MODE, 4);
    let b = load(m, h, CHAR02, 0)?;
    m.w32(BACK, b);
    let c = load(m, h, CUST09, 0)?;
    m.w32(ATTR_CURSOR, c);
    crate::custom::select_rolled_attribute(m, 0);
    buttons(m, h, 0x14, 0x20)?;
    free_at(m, BACK, 0x83)?;
    m.w8(MODE, 8);
    let b = load(m, h, CHAR03, 0)?;
    m.w32(BACK, b);
    let c = load(m, h, CHAR03_1, 0)?;
    m.w32(SKILL_CURSOR, c);
    for g in 0..3 {
        m.w16(SKILL_POINTS + g * 2, 6);
    }
    for i in 0..0xCu32 {
        let skill = m.r8(class(m) + i + 0x10) as u32;
        let v = m.r8(player(m).wrapping_add(skill * 6) + 0x9D);
        m.w8(SKILL_FLOOR + i, v);
        ok(m)?;
    }
    for i in [2, 5, 8] {
        select_skill(m, i);
    }
    buttons(m, h, 2, 0x13)?;
    free_at(m, BACK, 0x8E)?;
    free_at(m, SKILL_CURSOR, 0x8F)?;
    m.w8(MODE, 0x10);
    let b = load(m, h, CHAR05, 0)?;
    m.w32(BACK, b);
    let c = load(m, h, CHAR05_1, 0)?;
    m.w32(REFLEXES, c);
    buttons(m, h, 0x23, 0x27)?;
    free_at(m, BACK, 0x95)?;
    free_at(m, REFLEXES, 0x96)?;
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x20);
    h.present(m);
    m.w8(MODE, 0xFF);
    load_faces(m, h, 0x9B)?;
    let c = load(m, h, CHAR03_1, 0)?;
    m.w32(SKILL_CURSOR, c);
    let b = load(m, h, CHAR04, 0)?;
    m.w32(BACK, b);
    let c = load(m, h, CHAR05_1, 0)?;
    m.w32(REFLEXES, c);
    let p = player(m);
    memcpy_at(m, p + 0x30, p + 0x20, 0x10, GENERATE_C, 0xA1, 0x10);
    ok(m)?;
    let sum = crate::character::level_skill_sum(m);
    m.w32(player(m) + 0x58, sum as u32);
    let v = buttons(m, h, 0, 0x27)?;
    close(m)?;
    Some((v != 0) as u32)
}
