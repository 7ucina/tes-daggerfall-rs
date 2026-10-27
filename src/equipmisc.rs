//! What equip.c and inven.c had left: the guild shops' and recharge
//! windows' stock (5F1BD, 5F401, 61326), a container's random item
//! (60100), the map shop's stock (61398), the paintings (5F50B, 5F5E7,
//! 5F6E9), the inventory's pictures (92349, 92476), the transport menu
//! (98651, 98941, 98A15, 98B20); and 77960's third placer 777B8 with its
//! helpers 77639, 773BE / 77340 and 76F3D.
//!
//! The file loads (6CB53), frees (A0024), file reads, picture copies,
//! boxes and the frame's present go out by address through `call`.

use crate::cstring::memcpy_at;
use crate::itemgen::{item_of_kind, random_item, ItemHooks};
use crate::machine::Machine;
use crate::object::{create_child, new_id};
use crate::random::{rand, range, srand};
use crate::uisupport::SupportHooks;

const DUNGEON: u32 = 0x19_5A9C;
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const PLAYER: u32 = 0x19_5BE0;
const WORK: u32 = 0x19_5C44;
const LOCATION: u32 = 0x17_89FA;
/// Ingredient values by kind (dword per kind, 0 for none).
const INGREDIENT_VALUES: u32 = 0x18_7966;
/// The map records 614A9 picks from (6Dh bytes each).
const MAPS: u32 = 0x18_0B3A;
const EQUIP_C: u32 = 0x17_58B8;
const INVEN_C: u32 = 0x17_704C;
const FREED: u32 = 0x9797_9797;
/// The name buffer the paintings' file name is printed into.
const NAME: u32 = 0x19_03A4;
/// The painting record's number, its four picked words and the shown flag.
const PAINTING: u32 = 0x19_5DC4;
/// The transport menu's two pictures.
const MENU: u32 = 0x19_5B5C;
const MENU_ICONS: u32 = 0x19_5B60;
/// Its buttons: 12 bytes each (x0, y0, x1, y1 words, a routine).
const BUTTONS: u32 = 0x18_8641;
/// The transports found (9D39E): bit 0 a horse, bit 1 a cart.
const TRANSPORT: u32 = 0x19_0D16;
/// The mouse: buttons, x, y; the previous buttons.
const MOUSE: u32 = 0x12_AC00;
const MOUSE_WAS: u32 = 0x19_6279;
/// 777B8's ring of points (12 bytes each) and their count.
const RING: u32 = 0x1A_4CA0;
const RING_N: u32 = 0x1A_4FB8;
/// 773BE's object (cleared when something is near it).
const NEAR: u32 = 0x19_5B50;

/// What these routines call out to.
pub trait EquipHooks: ItemHooks + SupportHooks {
    /// The buffer 77639 builds its stand-in object in (its stack frame's
    /// ebp-80h), as the next 76E98 will see it: its +3 word is whatever
    /// the stack held there.
    fn fake_object(&mut self, m: &mut Machine) -> u32;
    /// The buffer 76F3D builds its move in (ebp-44h; its +1Ch dword is
    /// left as the stack held it).
    fn move_buffer(&mut self, m: &mut Machine) -> u32;
}

fn r8(m: &Machine, a: u32) -> u32 {
    m.r8(a) as u32
}

/// An item object as the shops make them: a new 6Bh-byte child of
/// `parent`, kind 2, with the world's kind's next id (8EB88) and the
/// camera's place.
fn new_item(m: &mut Machine, parent: u32, id_first: bool) -> Option<u32> {
    let o = create_child(m, parent, 0, 0x6B)?;
    m.w8(o, 2);
    let at_camera = |m: &mut Machine| {
        for k in [7, 0xB, 0xF] {
            let v = m.r32(m.r32(CAMERA).wrapping_add(k));
            m.w32(o + k, v);
        }
    };
    if !id_first {
        at_camera(m);
    }
    let id = new_id(m, m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16);
    m.w32(o + 0x1F, id);
    if id_first {
        at_camera(m);
    }
    Some(o)
}

/// The dungeon's level byte, halved (5F1BD's and 5F401's counts).
fn half_level(m: &Machine) -> i32 {
    (r8(m, m.r32(DUNGEON).wrapping_add(0x19)) as i32 >> 1) + 1
}

/// 61326(o): a random ingredient (7D6AE 0..2Ah until its value at 187966
/// isn't 0; no bound) as a new 0-byte child: kind 14h, +15h word 3, +1Bh
/// the ingredient.
pub fn ingredient(m: &mut Machine, o: u32) -> Option<()> {
    let mut k = range(m, 0, 0x2A)? as u32;
    let mut tries = 0u32;
    while m.r32(INGREDIENT_VALUES.wrapping_add(k.wrapping_mul(4))) == 0 {
        if m.faulted() {
            return None;
        }
        tries += 1;
        if tries > 0x1000 {
            // (the original spins for good on a table of zeros)
            m.bound_stop();
            return None;
        }
        k = range(m, 0, 0x2A)? as u32;
    }
    let c = create_child(m, o, 0, 0)?;
    m.w16(c + 0x15, 3);
    m.w8(c, 0x14);
    m.w16(c + 0x1B, k as u16);
    Some(())
}

/// One of 5F1BD's / 5F401's soul-gem-like letters: 5E540 group 1Bh kind
/// 1, then with a d100 below 25 a random ingredient (61326) and +6Bh its
/// value + 5000, else +6Bh 5000.
fn recharge_item(m: &mut Machine, h: &mut impl EquipHooks, parent: u32) -> Option<()> {
    let o = new_item(m, parent, true)?;
    m.w8(o + 0x15, m.r8(o + 0x15) | 0x20);
    item_of_kind(m, h, 0x1B, 1, o + 0x47)?;
    if range(m, 1, 100)? < 0x19 {
        ingredient(m, o)?;
        let first = m.r32(o + 0x3F);
        let k = m.r16(first.wrapping_add(0x1B)) as u32;
        let v = m.r32(INGREDIENT_VALUES.wrapping_add(k * 4));
        m.w32(o + 0x6B, v.wrapping_add(5000));
    } else {
        m.w32(o + 0x6B, 5000);
    }
    Some(())
}

/// 5F1BD(shelf, _, marked, letters): a guild shop's stock: (level / 2 +
/// 1) magic items (60430 random), each +15h word or'ed with 20h and its
/// item's flags bit 5 when `marked`; one 5E540 1Bh/0 item (+15h bit 5);
/// with `letters` (level / 2 + 1) of 5F401's. The level is re-read each
/// time round.
pub fn guild_stock(m: &mut Machine, h: &mut impl EquipHooks, shelf: u32, marked: u32, letters: u32) -> Option<()> {
    let mark: u16 = if marked != 0 { 0x20 } else { 0 };
    let mut i = 0i32;
    while i < half_level(m) {
        if m.faulted() {
            return None;
        }
        let o = create_child(m, shelf, 0, 0x6B)?;
        m.w8(o, 2);
        let id = new_id(m, m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16);
        m.w32(o + 0x1F, id);
        h.magic_item(m, o + 0x47, 0xFFFF_FFFF);
        for k in [7, 0xB, 0xF] {
            let v = m.r32(m.r32(CAMERA).wrapping_add(k));
            m.w32(o + k, v);
        }
        m.w16(o + 0x15, m.r16(o + 0x15) | mark);
        if mark != 0 {
            m.w8(o + 0x71, m.r8(o + 0x71) | 0x20);
        }
        i += 1;
    }
    if m.faulted() {
        return None;
    }
    let o = new_item(m, shelf, true)?;
    m.w8(o + 0x15, m.r8(o + 0x15) | 0x20);
    item_of_kind(m, h, 0x1B, 0, o + 0x47)?;
    if letters != 0 {
        recharges(m, h, shelf)?;
    }
    Some(())
}

/// 5F401(shelf): (level / 2 + 1) recharge items (see `recharge_item`).
pub fn recharges(m: &mut Machine, h: &mut impl EquipHooks, shelf: u32) -> Option<()> {
    let mut i = 0i32;
    while i < half_level(m) {
        if m.faulted() {
            return None;
        }
        recharge_item(m, h, shelf)?;
        i += 1;
    }
    if m.faulted() { None } else { Some(()) }
}

/// 60100(o): a random item in `o` (a new kind-2 child at `o`'s place):
/// 5E450 of the group at 186626 + rand % 4.
pub fn random_content(m: &mut Machine, h: &mut impl EquipHooks, o: u32) -> Option<()> {
    let c = create_child(m, o, 0, 0x6B)?;
    m.w8(c, 2);
    for k in [7, 0xB, 0xF] {
        let v = m.r32(o.wrapping_add(k));
        m.w32(c + k, v);
    }
    let r = rand(m);
    let g = r8(m, 0x18_6626 + r % 4);
    random_item(m, h, g, c + 0x47)
}

/// 61398(shelf): the map shop's stock: (level + 1) maps, each a picked
/// record (614A9) as 5E540 1/1 (+15h | 21h, at the camera) with +24h the
/// record's word +8 and +31h its number, holding a 6Dh-byte kind-1Fh child
/// with the record (equip.c's checked memcpy, line 532h; its value word
/// the stack's, here the shelf).
pub fn map_stock(m: &mut Machine, h: &mut impl EquipHooks, shelf: u32) -> Option<()> {
    let mut i = 0i32;
    loop {
        let n = r8(m, m.r32(DUNGEON).wrapping_add(0x19)) as i32 + 1;
        if m.faulted() {
            return None;
        }
        if i >= n {
            break;
        }
        let k = crate::creature::pick_map(m)?;
        let o = create_child(m, shelf, 0, 0x6B)?;
        let b = o + 0x47;
        m.w8(o, 2);
        m.w8(o + 0x15, m.r8(o + 0x15) | 0x21);
        for off in [7, 0xB, 0xF] {
            let v = m.r32(m.r32(CAMERA).wrapping_add(off));
            m.w32(o + off, v);
        }
        item_of_kind(m, h, 1, 1, b)?;
        let rec = MAPS.wrapping_add(k.wrapping_mul(0x6D));
        m.w32(b + 0x24, m.r16(rec + 8) as u32);
        m.w8(b + 0x31, k as u8);
        let o2 = create_child(m, o, 0, 0x6D)?;
        m.w8(o2, 0x1F);
        memcpy_at(m, o2 + 0x47, rec, 0x6D, EQUIP_C, 0x532, shelf);
        if m.faulted() {
            return None;
        }
        i += 1;
    }
    Some(())
}

/// 5F6E9(list): one of up to ten bytes ended by FFh: the first when there
/// is one, else a random one of all but the last counted (7D6AE).
pub fn pick_byte(m: &mut Machine, list: u32) -> Option<u32> {
    let mut n = 0i32;
    while n < 10 && m.r8(list.wrapping_add(n as u32)) != 0xFF {
        n += 1;
    }
    if m.faulted() {
        return None;
    }
    if n == 1 {
        return Some(r8(m, list));
    }
    let k = range(m, 0, n - 1)? as u32;
    Some(r8(m, list.wrapping_add(k)))
}

/// 5F5E7(item): a painting described: the seed set aside, srand(+3Fh
/// word), [195DC4] rand % B4h; paint.dat's record of 28h bytes there read
/// into [195C44] (6CD6E, A006E, A00CB, 9DEA7); four words picked from its
/// tens (5F6E9) + 17D4h, 1838h, 189Ch and (high byte + 19h) the last;
/// [1940D6] bit 5; TEXT.RSC's FAh in the box (3F09F); the seed back.
pub fn describe_painting(m: &mut Machine, h: &mut impl EquipHooks, item: u32) -> Option<()> {
    let seed = rand(m);
    srand(m, m.r16(item.wrapping_add(0x3F)) as u32);
    let r = rand(m) as i32;
    m.w16(PAINTING, (r % 0xB4) as u16);
    if m.faulted() {
        return None;
    }
    let f = h.call(m, 0x6_CD6E, &[0x17_58EE]);
    h.call(m, 0xA_006E, &[f, m.r16(PAINTING) as u32 * 0x28, 0]);
    h.call(m, 0xA_00CB, &[f, m.r32(WORK), 0x28]);
    h.call(m, 0x9_DEA7, &[f]);
    let w = m.r32(WORK);
    let a = pick_byte(m, w)?;
    m.w16(PAINTING + 2, a.wrapping_add(0x17D4) as u16);
    let w = m.r32(WORK);
    let b = pick_byte(m, w.wrapping_add(0xA))?;
    m.w16(PAINTING + 4, b.wrapping_add(0x1838) as u16);
    let w = m.r32(WORK);
    let c = pick_byte(m, w.wrapping_add(0x14))?;
    m.w16(PAINTING + 6, c.wrapping_add(0x189C) as u16);
    let w = m.r32(WORK);
    let d = pick_byte(m, w.wrapping_add(0x1E))?;
    m.w16(PAINTING + 8, d.wrapping_add(0x1900) as u16);
    m.w8(0x19_40D6, m.r8(0x19_40D6) | 0x20);
    h.call(m, 0x3_F09F, &[0xFA, 1]);
    srand(m, seed);
    Some(())
}

/// 5F50B: the painting shown: its file name printed (equip.c line 271h,
/// "...%c" with [195DC4] / 8 + 'a') and loaded into [195C44] (6CB53);
/// past [195DC4] & 7 pictures (each +0Ah word + 0Ch bytes) the picture
/// copied centred at y 32h (144F68).
pub fn show_painting(m: &mut Machine, h: &mut impl EquipHooks) -> Option<()> {
    crate::heap::mc_site(m, EQUIP_C, 0x271);
    let letter = (m.r16(PAINTING) as u32 >> 3).wrapping_add(0x61);
    crate::printf::sprintf_args(m, NAME, 0x17_58E2, &[letter])?;
    if m.faulted() {
        return None;
    }
    h.call(m, 0x6_CB53, &[NAME, m.r32(WORK)]);
    let mut p = m.r32(WORK);
    let n = (m.r16(PAINTING) & 7) as i32;
    let mut i = 0;
    while i < n {
        p = (m.r16(p.wrapping_add(0xA)) as u32).wrapping_add(p).wrapping_add(0xC);
        i += 1;
    }
    let w = m.r16(p.wrapping_add(4)) as u32;
    let x = 0xA0u32.wrapping_sub(w >> 1);
    let ht = m.r16(p.wrapping_add(6)) as u32;
    if m.faulted() {
        return None;
    }
    h.call(m, 0x14_4F68, &[x, 0x32, w, ht, p.wrapping_add(0xC)]);
    Some(())
}

/// The inventory's pictures: the variables at 1AA41C.. and their files.
const INVENTORY_PICTURES: [(u32, u32); 8] = [
    (0x1A_A41C, 0x17_6FE4),
    (0x1A_A420, 0x17_6FF1),
    (0x1A_A424, 0x17_6FFE),
    (0x1A_A428, 0x17_700B),
    (0x1A_A42C, 0x17_7018),
    (0x1A_A430, 0x17_7025),
    (0x1A_A43C, 0x17_7032),
    (0x1A_A440, 0x17_703F),
];

/// 92349: the inventory's pictures loaded (6CB53); in a shop ([195D38])
/// two more, their names printed (inven.c lines 139h and 13Bh) from the
/// shop's number: [195D38] * 2 + 6 and + 7.
pub fn load_inventory(m: &mut Machine, h: &mut impl EquipHooks) -> Option<()> {
    for (var, name) in INVENTORY_PICTURES {
        let p = h.call(m, 0x6_CB53, &[name, 0]);
        m.w32(var, p);
    }
    if m.r32(0x19_5D38) != 0 {
        for (line, k, var) in [(0x139, 6, 0x1A_A434), (0x13B, 7, 0x1A_A438)] {
            crate::heap::mc_site(m, INVEN_C, line);
            let n = m.r32(0x19_5D38).wrapping_mul(2).wrapping_add(k);
            crate::printf::sprintf_args(m, NAME, 0x17_7054, &[n])?;
            if m.faulted() {
                return None;
            }
            let p = h.call(m, 0x6_CB53, &[NAME, 0]);
            m.w32(var, p);
        }
    }
    Some(())
}

fn free(m: &mut Machine, h: &mut impl EquipHooks, var: u32, line: u32) {
    let p = m.r32(var);
    if p != 0 && p != FREED {
        h.call(m, 0xA_0024, &[p, INVEN_C, line]);
        m.w32(var, FREED);
    }
}

/// 92476: the inventory's pictures freed (A0024, inven.c 142h.., the shop's
/// at 14Dh and 14Eh), each then the freed mark.
pub fn free_inventory(m: &mut Machine, h: &mut impl EquipHooks) {
    for (i, (var, _)) in INVENTORY_PICTURES.iter().enumerate() {
        free(m, h, *var, 0x142 + i as u32);
    }
    if m.r32(0x19_5D38) != 0 {
        free(m, h, 0x1A_A434, 0x14D);
        free(m, h, 0x1A_A438, 0x14E);
    }
}

/// 98B20: 1 in a ship's world (kind 3E0h or 3E1h), else 0.
pub fn on_ship(m: &Machine) -> u32 {
    let k = m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16;
    (k == 0x3E0) as u32 + (k == 0x3E1) as u32
}

/// 98A15: off or on the ship: in a world below kind 3E8h the place kept
/// at 1AA540.. re-entered (876AD) and the camera saved at 195FB1 (37h
/// bytes, inven.c B65h) with the player object's heading set from it;
/// else the camera saved there (B6Ah), the region, location kind and the
/// world's +1Bh kept, and the ship (1Fh) entered as 1 (a player's ship,
/// +78h's high word 3E0h) or 2, the player placed at its marker 8.
pub fn ship(m: &mut Machine, h: &mut impl EquipHooks) {
    let k = m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16;
    if k < 0x3E8 {
        h.call(m, 0x8_76AD, &[m.r32(0x1A_A540), m.r32(0x1A_A544), m.r32(0x1A_A580), 0]);
        memcpy_at(m, m.r32(CAMERA), 0x19_5FB1, 0x37, INVEN_C, 0xB65, 4);
        let hd = m.r16(m.r32(CAMERA).wrapping_add(3));
        m.w16(m.r32(0x19_5A98).wrapping_add(3), hd);
    } else {
        memcpy_at(m, 0x19_5FB1, m.r32(CAMERA), 0x37, INVEN_C, 0xB6A, 4);
        m.w32(0x1A_A540, r8(m, 0x19_6268));
        m.w32(0x1A_A544, r8(m, LOCATION));
        m.w32(0x1A_A580, m.r16(m.r32(WORLD).wrapping_add(0x1B)) as u32);
        let kind = if m.r32(m.r32(PLAYER).wrapping_add(0x78)) >> 16 == 0x3E0 { 1 } else { 2 };
        h.call(m, 0x8_76AD, &[0x1F, 1, kind, 0]);
        h.call(m, 0x9_A6D0, &[m.r32(WORLD), 8]);
    }
}

/// 98941(choice): the transport menu's buttons: 0 on foot (player +41h
/// bits 1, 2 cleared, the channel let go 82487); 1 the horse and 2 the
/// cart (9D39E: when found, +41h bit 1 or 2 set, the other cleared and
/// [1940DB] bit 2 cleared); 3 the ship (bits cleared, 98A15, 82487).
pub fn choose_transport(m: &mut Machine, h: &mut impl EquipHooks, choice: u32) {
    let p = m.r32(PLAYER);
    match choice {
        0 => {
            m.w8(p + 0x41, m.r8(p + 0x41) & 0xF9);
            h.call(m, 0x8_2487, &[]);
        }
        1 | 2 => {
            m.w8(TRANSPORT, 0);
            crate::travel::find_transport(m);
            let (have, set, clear) = if choice == 1 { (2, 2, 0xFB) } else { (1, 4, 0xFD) };
            if m.r8(TRANSPORT) & have != 0 {
                let p = m.r32(PLAYER);
                m.w8(p + 0x41, m.r8(p + 0x41) | set);
                let p = m.r32(PLAYER);
                m.w8(p + 0x41, m.r8(p + 0x41) & clear);
                m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xFB);
            }
        }
        3 => {
            m.w8(p + 0x41, m.r8(p + 0x41) & 0xF9);
            ship(m, h);
            h.call(m, 0x8_2487, &[]);
        }
        _ => {}
    }
}

/// 98651: the transport menu: only outdoors ([1789FA] 1; else the
/// message line's "You cannot change transportation..." 7CBA1). Its two
/// pictures loaded (6CB53); the buttons on (mask 11h, bit n button n):
/// on a ship 18h; else the horse (bit 1) and cart (bit 2) found by
/// 9D39E, the ship (bit 3) with one of the player's (+78h) outside the
/// third location kind. Each frame: the mouse read (12B136), the menu and
/// the off buttons' greyed rows (144F68), 8059B(3); a press inside an on
/// button's box (all edges excluded) runs its routine with its number and
/// ends the menu; the frame shown (CDD81). Then both pictures freed
/// (inven.c B36h, B37h).
pub fn transport_menu(m: &mut Machine, h: &mut impl EquipHooks) {
    if m.r8(LOCATION) != 1 {
        h.call(m, 0x7_CBA1, &[0x17_72BC]);
        return;
    }
    let p = h.call(m, 0x6_CB53, &[0x17_72E6, 0]);
    m.w32(MENU, p);
    let p = h.call(m, 0x6_CB53, &[0x17_72F3, 0]);
    m.w32(MENU_ICONS, p);
    m.w8(TRANSPORT, 0);
    crate::travel::find_transport(m);
    let mut on: u32 = 0x11;
    if on_ship(m) != 0 {
        on = 0x18;
    } else {
        if m.r8(TRANSPORT) & 2 != 0 && m.r8(LOCATION) == 1 {
            on |= 2;
        }
        if m.r8(TRANSPORT) & 1 != 0 && m.r8(LOCATION) == 1 {
            on |= 4;
        }
        if m.r32(m.r32(PLAYER).wrapping_add(0x78)) != 0 && m.r8(LOCATION) != 3 {
            on |= 8;
        }
    }
    let mut done = false;
    while !done {
        m.w8(MOUSE_WAS, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        let pic = m.r32(MENU);
        let args = [
            m.r16(pic) as u32,
            m.r16(pic.wrapping_add(2)) as u32,
            m.r16(pic.wrapping_add(4)) as u32,
            m.r16(pic.wrapping_add(6)) as u32,
            pic.wrapping_add(0xC),
        ];
        if m.faulted() {
            return;
        }
        h.call(m, 0x14_4F68, &args);
        for i in 0..4u32 {
            if on & (1 << i) == 0 {
                let icons = m.r32(MENU_ICONS);
                let w = m.r16(icons.wrapping_add(4)) as u32;
                let src = icons.wrapping_add(0xC).wrapping_add(i.wrapping_mul(w.wrapping_mul(9)));
                let b = BUTTONS + i * 0xC;
                let x = m.r16(b) as i16 as i32 as u32;
                let y = m.r16(b + 2) as i16 as i32 as u32;
                if m.faulted() {
                    return;
                }
                h.call(m, 0x14_4F68, &[x, y, w, 9, src]);
            }
        }
        h.call(m, 0x8_059B, &[3]);
        if m.r8(MOUSE) != 0 && m.r8(MOUSE_WAS) == 0 {
            for i in 0..5u32 {
                let b = BUTTONS + i * 0xC;
                let (mx, my) = (m.r16(MOUSE + 4) as i16, m.r16(MOUSE + 6) as i16);
                if on & (1 << i) != 0
                    && (m.r16(b) as i16) < mx
                    && mx < m.r16(b + 4) as i16
                    && (m.r16(b + 2) as i16) < my
                    && my < m.r16(b + 6) as i16
                {
                    let f = m.r32(b + 8);
                    if f != 0 {
                        h.call(m, f, &[i]);
                    }
                    done = true;
                }
            }
        }
        h.call(m, 0xC_DD81, &[0]);
        if m.stopped() {
            return;
        }
    }
    free_menu(m, h);
}

fn free_menu(m: &mut Machine, h: &mut impl EquipHooks) {
    for (var, line) in [(MENU, 0xB36), (MENU_ICONS, 0xB37)] {
        let p = m.r32(var);
        if p != 0 && p != FREED {
            h.call(m, 0xA_0024, &[p, INVEN_C, line]);
            m.w32(var, FREED);
        }
    }
}

/// 77340(o): the walk's visit: with [195B50] still set, a kind-12h object
/// within 40h of it (C7FD9 across, C7FF4 with the height) clears it.
fn near_visit(m: &mut Machine, o: u32) {
    let p = m.r32(NEAR);
    if p == 0 || m.r8(o) != 0x12 {
        return;
    }
    let d = crate::attack::across(m.r32(p + 7), m.r32(p + 0xF), m.r32(o + 7), m.r32(o + 0xF));
    let dy = m.r32(p + 0xB).wrapping_sub(m.r32(o + 0xB));
    if (crate::attack::with_height(dy, d) as i32) < 0x40 {
        m.w32(NEAR, 0);
    }
}

/// 773BE(o): 1 when a kind-12h object (from the world down, 8E3F7 with
/// 77340) is within 40h of `o`, else 0.
pub fn crowded(m: &mut Machine, o: u32) -> Option<u32> {
    m.w32(NEAR, o);
    let world = m.r32(WORLD);
    crate::objwalk::walk(m, world, &mut |m, p| {
        near_visit(m, p);
        if m.faulted() { None } else { Some(()) }
    })?;
    Some((m.r32(NEAR) == 0) as u32)
}

/// 77639(o, row, lo, hi): `o` put on the nearest marked cell of row `row`
/// (0..8) of the camera's block's kind-3Ch map (9A915, 8E767; 64 bytes a
/// row from +47h, 8 by 8 cells of 100h from the block's corner + 80h):
/// the cell nearest the camera (C7FD9) over `lo` and under the best so
/// far (from `hi`) that the stand-in object there isn't in front of the
/// camera (76E98); its height -(row * 100h). Returns `o`'s x (0: none,
/// also when the row is out of range or there's no map).
pub fn on_map_row(m: &mut Machine, h: &mut impl EquipHooks, o: u32, row: u32, lo: u32, hi: u32) -> Option<u32> {
    if (row as i32) < 0 || row as i32 > 8 {
        return Some(0);
    }
    let cam = m.r32(CAMERA);
    let block = crate::objcode::grid_at(m, m.r32(cam + 7), m.r32(cam + 0xF));
    let map = crate::object::find_kind(m, block, 0x3C);
    if m.faulted() {
        return None;
    }
    if map == 0 {
        return Some(0);
    }
    let mut cell = map.wrapping_add(0x47).wrapping_add(row << 6);
    let mut best = hi as i32;
    for i in 0..0x40u32 {
        let marked = m.r8(cell) != 0;
        cell = cell.wrapping_add(1);
        if m.faulted() {
            return None;
        }
        if !marked {
            continue;
        }
        let x = ((i % 8) << 8).wrapping_add(m.r32(map + 7)).wrapping_add(0x80);
        let z = ((i / 8) << 8).wrapping_add(m.r32(map + 0xF)).wrapping_add(0x80);
        let y = (row << 8).wrapping_neg().wrapping_sub(0x50);
        let cam = m.r32(CAMERA);
        let d = crate::attack::across(m.r32(cam + 7), m.r32(cam + 0xF), x, z) as i32;
        if d < best && d > lo as i32 {
            let fake = h.fake_object(m);
            m.w32(fake + 7, x);
            m.w32(fake + 0xB, y);
            m.w32(fake + 0xF, z);
            let seen = crate::uisupport::in_front(m, h, fake)?;
            if seen == 0 {
                best = d;
                m.w32(o + 7, x);
                m.w32(o + 0xF, z);
                m.w32(o + 0xB, y.wrapping_add(0x50));
            }
        }
    }
    Some(m.r32(o + 7))
}

/// 76F3D(o): `o` moved where it stands (2257C with a move of its place
/// and headings; the pointer 187B44, `o` and the two saved values after
/// it), [196277] and [195C74] put back after: 1 when the move's flags
/// [196D64] have neither bit 1 nor bit 3.
pub fn fits(m: &mut Machine, h: &mut impl EquipHooks, o: u32) -> u32 {
    let saved_ground = r8(m, 0x19_6277);
    let saved = m.r32(0x19_5C74);
    let mv = h.move_buffer(m);
    m.w32(mv, m.r32(o + 7));
    m.w32(mv + 4, m.r32(o + 0xB));
    m.w32(mv + 8, m.r32(o + 0xF));
    for (k, off) in [(0xC, 1), (0x10, 3), (0x14, 5)] {
        let v = m.r16(o.wrapping_add(off)) as i16 as i32 as u32;
        m.w32(mv + k, v);
    }
    m.w32(mv + 0x18, 0x18_7B44);
    m.w32(mv + 0x20, o);
    m.w32(mv + 0x24, saved_ground);
    m.w32(mv + 0x28, saved);
    h.call(m, 0x2_257C, &[o, 0, mv, 0]);
    m.w8(0x19_6277, saved_ground as u8);
    m.w32(0x19_5C74, saved);
    (m.r16(0x19_6D64) & 0xA == 0) as u32
}

/// 777B8(o, lo, hi): 77960's third placer (a dungeon): `o` on a marked
/// map cell of the camera's row ((-camera y) / 100h), or of rows 0..7,
/// that nothing is near (773BE); else (with 20 or more ring points) up to
/// 20 random ring points (rand % 20h) between `lo` and `hi` across from
/// the camera where it fits (76F3D); else its place zeroed. 1 when placed.
pub fn place_in_dungeon(m: &mut Machine, h: &mut impl EquipHooks, o: u32, lo: u32, hi: u32) -> Option<u32> {
    let y = m.r32(m.r32(CAMERA).wrapping_add(0xB));
    let row = (y.wrapping_neg() as i32 / 0x100) as u32;
    if on_map_row(m, h, o, row, lo, hi)? != 0 && crowded(m, o)? == 0 {
        return Some(1);
    }
    for r in 0..8u32 {
        if on_map_row(m, h, o, r, lo, hi)? != 0 && crowded(m, o)? == 0 {
            return Some(1);
        }
    }
    if (m.r32(RING_N) as i32) < 0x14 {
        return Some(0);
    }
    for _ in 0..0x14 {
        let k = rand(m) % 0x20;
        let p = RING + k * 0xC;
        let cam = m.r32(CAMERA);
        let d = crate::attack::across(m.r32(cam + 7), m.r32(cam + 0xF), m.r32(p), m.r32(p + 8)) as i32;
        if d > lo as i32 && d < hi as i32 {
            m.w32(o + 7, m.r32(p));
            m.w32(o + 0xB, m.r32(p + 4));
            m.w32(o + 0xF, m.r32(p + 8));
            if m.faulted() {
                return None;
            }
            if fits(m, h, o) != 0 {
                return Some(1);
            }
        }
    }
    m.w32(o + 0xF, 0);
    m.w32(o + 0xB, 0);
    m.w32(o + 7, 0);
    if m.faulted() { None } else { Some(0) }
}
