//! The Mages Guild's spell shop (guilds.c 6F59F, its opening 6F73A, the
//! frame 6F7B5, closing 6F92F, the browsed spell's page 6FAD4 and the
//! three effects' help buttons 6FD03 / 6FD5B / 6FD7A / 6FD9C): SPBK01I0
//! .IMG behind the pick list of spells for sale (6FDBE, guildsvc.rs) in
//! font 4; the browsed spell's school and target icons, its name, its
//! effects' names, and its price (four times its cost, halved on holiday
//! 2Bh). A spell picked is bought (6F9EF, trade.rs) once the shop is
//! closed; escape closes it; a press on one of the five buttons runs its
//! handler.
//!
//! State:
//!   [196274]   mode 5 while the shop is up
//!   [195BE8]   the background (SPBK01I0.IMG); [195B58] the icons
//!              (MASK04I0.IMG, 280h bytes a row of icons)
//!   [1A4A18]   the random seed's next value kept while the shop is up
//!   [178A0A]   the browsed spell (spell.rs's COST_RECORD)
//!   1A9AB8     the pick list
use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::{heap, picklist, random};

/// What the shop reaches by address: 6CB53 (a file loaded: name, 0),
/// 6FDBE (the spells listed: nonzero when some are), 144F68 (a picture:
/// x, y, w, h, its pixels), 12DB50 (the font), 7D53F (the pick list
/// run: a row picked, or a negative), 6F9EF (the spell bought), 425F2,
/// 81425, CDD81 (a frame shown: 1), CD20E (an icon: x, y, its number),
/// CE31C (a copy: from, to, w, h, 28h), 7CA1F (text: text, x, y, 91h,
/// colour), 7CA85 (centred text: text, x, y, 91h, 8Dh), 3F09F (a message:
/// the record, 1) and a button's handler (called with nothing).
pub trait ShopHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const COPY: u32 = 0x1A_4A10;
const SEED_KEPT: u32 = 0x1A_4A18;
pub const BACKGROUND: u32 = 0x19_5BE8;
pub const ICONS: u32 = 0x19_5B58;
pub const LIST: u32 = 0x1A_9AB8;
const BROWSED: u32 = crate::spell::COST_RECORD;
const SCREEN: u32 = 0x14_3550;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const ESCAPE: u32 = 0x14_2309;
const FLAGS_D4: u32 = 0x19_40D4;
const FLAGS_D8: u32 = 0x19_40D8;
const CLOCK: u32 = 0x19_5BF4;
const REGION: u32 = 0x19_6268;
const GUILDS_C: u32 = 0x17_5EAA;
const FREED: u32 = 0x9797_9797;
/// The five buttons: x0, y0, x1, y1 (signed words, exclusive) and a
/// handler, 0Ch bytes each.
pub const BUTTONS: u32 = 0x18_74CD;

fn s16(v: u16) -> i32 {
    v as i16 as i32
}

/// 6F59F: the shop run: the screen kept (FA00h, guilds.c 367h / 369h),
/// opened (6F73A), then while mode 5 the screen put back (36Fh), 425F2,
/// the frame (6F7B5), 81425 and a frame shown; the copy freed (376h).
/// None where the run stops.
pub fn run(m: &mut Machine, h: &mut impl ShopHooks) -> Option<()> {
    let copy = heap::alloc(m, 0xFA00, GUILDS_C, 0x367);
    m.w32(COPY, copy);
    let screen = m.r32(SCREEN);
    memcpy_at(m, m.r32(COPY), screen, 0xFA00, GUILDS_C, 0x369, 4);
    open(m, h)?;
    while m.r8(MODE) == 5 {
        let (dst, src) = (m.r32(SCREEN), m.r32(COPY));
        memcpy_at(m, dst, src, 0xFA00, GUILDS_C, 0x36F, 4);
        if m.faulted() {
            return None;
        }
        h.call(m, 0x4_25F2, &[]);
        frame(m, h)?;
        h.call(m, 0x8_1425, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
    }
    let p = m.r32(COPY);
    if p != 0 && p != FREED {
        heap::release(m, p, GUILDS_C, 0x376);
        m.w32(COPY, FREED);
    }
    if m.stopped() { None } else { Some(()) }
}

/// 6F73A: open: the random's next value kept ([1A4A18], a word) and the
/// seed set to the word above it ([1A4A1A], sign-extended); mode 5, the
/// flags [1940D8] bit 0 off, bit 1 on; SPBK01I0.IMG and MASK04I0.IMG
/// loaded, shown 1; with nothing for sale (6FDBE 0) closed again.
pub fn open(m: &mut Machine, h: &mut impl ShopHooks) -> Option<()> {
    let v = random::rand(m);
    m.w16(SEED_KEPT, v as u16);
    let s = m.r16(SEED_KEPT + 2) as i16 as i32 as u32;
    random::srand(m, s);
    m.w8(MODE, 5);
    m.w8(FLAGS_D8, m.r8(FLAGS_D8) & 0xFE);
    m.w8(FLAGS_D8, m.r8(FLAGS_D8) | 2);
    let p = h.call(m, 0x6_CB53, &[0x17_606F, 0]);
    m.w32(BACKGROUND, p);
    let p = h.call(m, 0x6_CB53, &[0x17_607C, 0]);
    m.w32(ICONS, p);
    m.w8(SHOWN, 1);
    if m.stopped() {
        return None;
    }
    if h.call(m, 0x6_FDBE, &[]) == 0 {
        close(m);
    }
    if m.stopped() { None } else { Some(()) }
}

/// 6F7B5: the frame: the background (144F68), font 4, the pick list run
/// (7D53F); a row picked (not negative as a word) closes the shop and
/// buys the spell (6F9EF). Otherwise the browsed spell is the spells'
/// ([195B04], 59h bytes each) entry noted for the list's row ([195C44] +
/// 4E20h + [1A9AE1]) and its page drawn (6FAD4); escape closes; a press
/// not held inside one of the five buttons runs its handler.
pub fn frame(m: &mut Machine, h: &mut impl ShopHooks) -> Option<()> {
    let bg = m.r32(BACKGROUND);
    let args = [
        m.r16(bg) as u32,
        m.r16(bg.wrapping_add(2)) as u32,
        m.r16(bg.wrapping_add(4)) as u32,
        m.r16(bg.wrapping_add(6)) as u32,
        bg.wrapping_add(0xC),
    ];
    if m.faulted() {
        return None;
    }
    h.call(m, 0x14_4F68, &args);
    h.call(m, 0x12_DB50, &[4]);
    let picked = h.call(m, 0x7_D53F, &[LIST]);
    if m.stopped() {
        return None;
    }
    if s16(picked as u16) > -1 {
        close(m);
        h.call(m, 0x6_F9EF, &[]);
        return if m.stopped() { None } else { Some(()) };
    }
    let row = m.r16(0x1A_9AE1) as u32;
    let i = m.r8(m.r32(0x19_5C44).wrapping_add(row).wrapping_add(0x4E20)) as u32;
    let spell = m.r32(0x19_5B04).wrapping_add(i * 0x59);
    m.w32(BROWSED, spell);
    page(m, h, m.r32(BROWSED))?;
    if m.r8(ESCAPE) != 0 {
        close(m);
        return if m.stopped() { None } else { Some(()) };
    }
    if m.r8(MOUSE) != 0 && (m.r8(MOUSE) == 0 || m.r8(HELD) == 0) {
        for i in 0..5u32 {
            let b = BUTTONS + i * 0xC;
            let (mx, my) = (s16(m.r16(0x12_AC04)), s16(m.r16(0x12_AC06)));
            if mx > s16(m.r16(b))
                && mx < s16(m.r16(b + 4))
                && my > s16(m.r16(b + 2))
                && my < s16(m.r16(b + 6))
            {
                let handler = m.r32(b + 8);
                if !help_button(m, h, handler) {
                    h.call(m, handler, &[]);
                }
                if m.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}

/// 6F92F: close: a drawn list ([1940D4] bit 2) freed (8CF0E), the seed
/// put back from the kept word (sign-extended), [1940D8] bit 1 off, mode
/// 0, the background (3C3h) and the icons (3C4h) freed, shown 0. 1.
pub fn close(m: &mut Machine) -> u32 {
    if m.r8(FLAGS_D4) & 4 != 0 {
        picklist::free(m, LIST);
    }
    let s = m.r16(SEED_KEPT) as i16 as i32 as u32;
    random::srand(m, s);
    m.w8(FLAGS_D8, m.r8(FLAGS_D8) & 0xFD);
    m.w8(MODE, 0);
    for (a, line) in [(BACKGROUND, 0x3C3), (ICONS, 0x3C4)] {
        let p = m.r32(a);
        if p != 0 && p != FREED {
            heap::release(m, p, GUILDS_C, line);
            m.w32(a, FREED);
        }
    }
    m.w8(SHOWN, 0);
    1
}

/// 6FAD4(spell): the browsed spell's page: [12B508] 91h; its school's
/// icon (CD20E at ACh, 20h, the record's +48h), its target's and its
/// element's from the icons (CE31C, 10h wide, rows +6 and +7) at 28F6h /
/// 28CDh on the screen; its name (+2Fh) at 94h, 14h; each of its three
/// effects (type FFh none) named (182686.., centred at DBh, 3Fh + 26h a
/// slot) with its sub-type's name under it (182752.., 30h a type) where
/// it has one; its price (3A0C0 for the player, times 4, halved on
/// holiday 2Bh) written at 1903A4 and drawn at 61h, ACh.
pub fn page(m: &mut Machine, h: &mut impl ShopHooks, spell: u32) -> Option<()> {
    m.w8(0x12_B508, 0x91);
    let school = m.r8(spell.wrapping_add(0x48)) as u32;
    if m.faulted() {
        return None;
    }
    h.call(m, 0xC_D20E, &[0xAC, 0x20, school]);
    let icons = m.r32(ICONS);
    let target = m.r8(spell.wrapping_add(6)) as u32;
    let from = icons.wrapping_add(target * 0x280).wrapping_add(0x18);
    let to = m.r32(SCREEN).wrapping_add(0x28F6);
    h.call(m, 0xC_E31C, &[from, to, 0x10, 0x10, 0x28]);
    let element = m.r8(spell.wrapping_add(7)) as u32;
    let to = m.r32(SCREEN).wrapping_add(0x28CD);
    let from = (element * 0x280).wrapping_add(m.r32(ICONS));
    h.call(m, 0xC_E31C, &[from, to, 0x18, 0x10, 0x28]);
    h.call(m, 0x7_CA1F, &[spell.wrapping_add(0x2F), 0x94, 0x14, 0x91, 0x8D]);
    if m.stopped() {
        return None;
    }
    for i in 0..3u32 {
        let ty = m.r8(spell.wrapping_add(2 * i)) as u32;
        if ty == 0xFF {
            continue;
        }
        let name = m.r32(0x18_2686 + ty * 4);
        h.call(m, 0x7_CA85, &[name, 0xDB, (i * 0x26 + 0x3F) as u16 as i16 as i32 as u32, 0x91, 0x8D]);
        let sub = m.r8(spell.wrapping_add(2 * i + 1)) as u32;
        if sub != 0xFF {
            let ty = m.r8(spell.wrapping_add(2 * i)) as u32;
            let sub = m.r8(spell.wrapping_add(2 * i + 1)) as u32;
            let at = (sub * 4).wrapping_add(ty * 0x30).wrapping_add(0x18_2752);
            if m.r32(at) != 0 {
                let ty = m.r8(spell.wrapping_add(2 * i)) as u32;
                let sub = m.r8(spell.wrapping_add(2 * i + 1)) as u32;
                let name = m.r32((sub * 4).wrapping_add(ty * 0x30).wrapping_add(0x18_2752));
                h.call(m, 0x7_CA85, &[name, 0xDB, (i * 0x26 + 0x4B) as u16 as i16 as i32 as u32, 0x91, 0x8D]);
            }
        }
        if m.stopped() {
            return None;
        }
    }
    let player = m.r32(0x19_5BE0);
    let cost = crate::spell::spell_cost(m, spell, player)?;
    let mut price = cost.wrapping_shl(2);
    if crate::calendar::holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32) == 0x2B {
        price >>= 1;
    }
    let s = crate::printf::itoa(m, price as u32, 0x19_03A4, 10);
    if m.faulted() {
        return None;
    }
    h.call(m, 0x7_CA1F, &[s, 0x61, 0xAC, 0x91, 0x9C]);
    if m.stopped() { None } else { Some(()) }
}

/// 6FD5B / 6FD7A / 6FD9C: the help buttons of effects 0 / 1 / 2 (6FD03);
/// false for any other handler.
pub fn help_button(m: &mut Machine, h: &mut impl ShopHooks, handler: u32) -> bool {
    let slot = match handler {
        0x6_FD5B => 0,
        0x6_FD7A => 1,
        0x6_FD9C => 2,
        _ => return false,
    };
    effect_help(m, h, slot);
    true
}

/// 6FD03(slot): the help on the browsed spell's effect in `slot`
/// (spellmaker's 39224 + 4B0h, a word sign-extended, as message 1),
/// [1940D5] bit 0 set; nothing for an empty slot (type FFh).
pub fn effect_help(m: &mut Machine, h: &mut impl ShopHooks, slot: u32) {
    let rec = m.r32(BROWSED);
    if m.r8(rec.wrapping_add((slot as i16 as i32 as u32).wrapping_mul(2))) == 0xFF {
        return;
    }
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 1);
    let id = crate::spellmaker::effect_text(m, slot).wrapping_add(0x4B0) as u16 as i16 as i32 as u32;
    if m.faulted() {
        return;
    }
    h.call(m, 0x3_F09F, &[id, 1]);
}
