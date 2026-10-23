//! bank.c: the money rules of the bank screen.
//!
//! The account of the current region is a record [1A41EC] points at:
//!   +00 dword balance (signed)
//!   +04 dword loan owed
//!   +08 dword loan due (clock minutes; 0 = no loan)
//!   +0C byte  bit 1: the bank refuses loans here (defaulted)
//! Player block [195BE0]: +74 house owned (id), +78 ship owned (id),
//! +81 level, +85 gold carried (unsigned).
//! Screen state: 1A41F1 byte page (0 account, 1 houses, 2 ships), 1A41F2
//! byte selected row, 1A41F3 byte houses on offer, 1A41F0 byte ships on
//! offer, 1A413C dword first house row shown (11 rows a page).
//! Offers: houses at 1A3FAC, 14h bytes each (+0 house block, +4 building,
//! +8 price, +C house id, +10); ships at 1A4148, 4Ah bytes each (+0 model
//! word, +2 variant byte, +4 model lookup, +42 id, +46 price).
//! Prices last paid: house 1959A4, ship 1959A0; 195D30 the sale price.

use crate::calendar::{CLOCK, YEAR};
use crate::cstring::strcpy_at;
use crate::machine::Machine;
use crate::itemgen::{NoItemHooks, item_of_kind};
use crate::object::{create_child, delete_tree, post_order};

pub const ACCOUNT: u32 = 0x1A_41EC;
pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const PAGE: u32 = 0x1A_41F1;
pub const ROW: u32 = 0x1A_41F2;
pub const HOUSES: u32 = 0x1A_41F3;
pub const SHIPS: u32 = 0x1A_41F0;
pub const FIRST_ROW: u32 = 0x1A_413C;
pub const HOUSE_OFFERS: u32 = 0x1A_3FAC;
pub const SHIP_OFFERS: u32 = 0x1A_4148;
pub const HOUSE_PRICE: u32 = 0x19_59A4;
pub const SHIP_PRICE: u32 = 0x19_59A0;
pub const SALE: u32 = 0x19_5D30;
/// Pointer row under the mouse (screen y).
pub const MOUSE_Y: u32 = 0x12_AC06;
/// Nonzero where the town has a harbour (ships on sale).
pub const HARBOUR: u32 = 0x19_68BB;
/// Where letters of credit are created (the player's inventory object).
pub const INVENTORY: u32 = 0x19_59E0;
const BANK_C: u32 = 0x17_5CC4;
const CANNOT_CARRY: u32 = 0x17_5CD0;

/// Routines outside bank.c the rules reach.
pub trait BankHooks {
    /// 3F09F: show text message `id`.
    fn message(&mut self, m: &mut Machine, id: u32, wait: u32);
    /// 3EC2A: show the string at `text`.
    fn notice(&mut self, m: &mut Machine, text: u32, wait: u32);
    /// 6CA5C: the amount the player types (0 or less: cancelled).
    fn ask_amount(&mut self, m: &mut Machine) -> u32;
    /// 6C9E2: ask yes/no with message `id`; nonzero = yes.
    fn confirm(&mut self, m: &mut Machine, id: u32) -> u32;
    /// 85163: the 3D object `id` loaded (its record).
    fn load_model(&mut self, m: &mut Machine, id: u32) -> u32;
}

/// 8523E: the 3D object of model `model`, variant `variant` for climate
/// `climate` (85163 of climate << 17 + model * 100 + variant); model 4's
/// variants 2Eh and 2Fh follow [196280] (set: 2Eh).
pub fn ship_model(m: &mut Machine, h: &mut impl BankHooks, model: u32, variant: u32, climate: u32) -> u32 {
    let mut variant = variant;
    if model == 4 && (variant == 0x2E || variant == 0x2F) {
        variant = if m.r8(0x19_6280) != 0 { 0x2E } else { 0x2F };
    }
    h.load_model(m, climate.wrapping_shl(17).wrapping_add(variant).wrapping_add(model.wrapping_mul(100)))
}

fn account(m: &Machine) -> u32 {
    m.r32(ACCOUNT)
}

fn balance(m: &Machine) -> i32 {
    m.r32(account(m)) as i32
}

fn add_balance(m: &mut Machine, n: u32) {
    let a = account(m);
    m.w32(a, m.r32(a).wrapping_add(n));
}

fn player(m: &Machine) -> u32 {
    m.r32(PLAYER)
}

/// 6B987: the two ships on offer (models 19Fh variants 6 and 8 for this
/// region's climate; 100000 and 200000 gold).
pub fn offer_ships(m: &mut Machine, h: &mut impl BankHooks) {
    let climate = |m: &Machine| m.r8(0x19_5E2A + m.r8(0x19_6268) as u32) as u32 + m.r8(0x19_627B) as u32 * 4;
    m.w16(0x1A_4148, 0x19F);
    m.w8(0x1A_414A, 6);
    let c = climate(m);
    let v = ship_model(m, h, 0x19F, 6, c);
    m.w32(0x1A_414C, v);
    m.w32(0x1A_418A, 0x3E0_0001);
    m.w32(0x1A_418E, 100_000);
    m.w16(0x1A_4192, 0x19F);
    m.w8(0x1A_4194, 0xB);
    let c = climate(m);
    let v = ship_model(m, h, 0x19F, 8, c);
    m.w32(0x1A_4196, v);
    m.w32(0x1A_41D4, 0x3E1_0001);
    m.w32(0x1A_41D8, 200_000);
    m.w8(SHIPS, 2);
}

/// 6BCCC: deposit gold carried.
pub fn deposit(m: &mut Machine, h: &mut impl BankHooks) {
    let n = h.ask_amount(m);
    if (n as i32) < 1 {
        return;
    }
    let p = player(m);
    if m.r32(p + 0x85) < n {
        h.message(m, 0x1C6, 1);
    } else {
        add_balance(m, n);
        m.w32(p + 0x85, m.r32(p + 0x85).wrapping_sub(n));
    }
}

/// 6BD2D: withdraw gold (all of it, if asked for more and agreed).
pub fn withdraw(m: &mut Machine, h: &mut impl BankHooks) {
    if balance(m) <= 0 {
        return;
    }
    let mut n = h.ask_amount(m);
    if (n as i32) < 1 {
        return;
    }
    if balance(m) < n as i32 {
        if h.confirm(m, 0x122) == 0 {
            return;
        }
        n = balance(m) as u32;
    }
    if crate::money::can_carry(m, n) == 0 {
        h.notice(m, CANNOT_CARRY, 1);
    } else {
        add_balance(m, n.wrapping_neg());
        let p = player(m);
        m.w32(p + 0x85, m.r32(p + 0x85).wrapping_add(n));
    }
}

/// 6BDB8: a letter of credit (item 1Bh/2) goes into the account and is
/// deleted with whatever it holds (8DA91). None where the deletion meets
/// a broken pool (the original faults).
pub fn cash_letter(m: &mut Machine, obj: u32) -> Option<()> {
    if m.r8(obj) != 2 {
        return Some(());
    }
    let block = obj + 0x47;
    if m.r16(block + 0x20) != 0x1B || m.r16(block + 0x22) != 2 {
        return Some(());
    }
    let v = m.r32(block + 0x24);
    add_balance(m, v);
    delete_tree(m, obj).map(|_| ())
}

/// 6BE24: cash in every letter of credit the player carries.
pub fn cash_letters(m: &mut Machine, h: &mut impl BankHooks) -> Option<()> {
    if h.confirm(m, 0x123) == 0 {
        return Some(());
    }
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    // 8E3F7 (object.rs)
    let mut ok = true;
    post_order(m, first, &mut |m, o| {
        if ok && cash_letter(m, o).is_none() {
            ok = false;
        }
        0
    });
    ok.then_some(())
}

/// 6BE5C: buy a letter of credit; the fee is amount/100 + 1. The letter
/// is a new object (8DCE3) under the inventory container, made item
/// 1Bh/2 (5E540). None where the pool is full (the original goes on
/// writing through object 0).
pub fn buy_letter(m: &mut Machine, h: &mut impl BankHooks) -> Option<()> {
    if balance(m) <= 0 {
        return Some(());
    }
    let n = h.ask_amount(m) as i32;
    if n < 1 {
        return Some(());
    }
    if n < 100 {
        h.message(m, 0x125, 1);
        return Some(());
    }
    let cost = (n / 100 + 1).wrapping_add(n);
    if cost > balance(m) {
        h.message(m, 0x124, 1);
        return Some(());
    }
    add_balance(m, (cost as u32).wrapping_neg());
    let parent = m.r32(INVENTORY);
    let obj = create_child(m, parent, 0, 0x6B)?;
    m.w8(obj, 2);
    m.w16(obj + 0x15, 1);
    item_of_kind(m, &mut NoItemHooks, 0x1B, 2, obj + 0x47)?;
    m.w32(obj + 0x6B, n as u32);
    Some(())
}

/// 6BF30: pay back the loan, from the account first and then the gold
/// the player carries.
pub fn repay(m: &mut Machine, h: &mut impl BankHooks) -> Option<()> {
    let a = account(m);
    if m.r32(a + 4) == 0 {
        return Some(());
    }
    let mut n = h.ask_amount(m) as i32;
    if n < 1 {
        return Some(());
    }
    let have = crate::money::wealth(m).wrapping_add(m.r32(account(m))) as i32;
    if have < n {
        h.message(m, 0x1C6, 1);
        return Some(());
    }
    let a = account(m);
    if n > m.r32(a + 4) as i32 {
        n = m.r32(a + 4) as i32;
        h.message(m, 0x126, 1);
    }
    let a = account(m);
    m.w32(a, m.r32(a).wrapping_sub(n as u32));
    m.w32(a + 4, m.r32(a + 4).wrapping_sub(n as u32));
    if (m.r32(account(m)) as i32) < 0 {
        let short = (m.r32(account(m)) as i32).wrapping_neg() as u32;
        crate::money::take_gold(m, short)?;
        let a = account(m);
        m.w32(a, 0);
    }
    let a = account(m);
    if m.r32(a + 4) == 0 {
        m.w32(a + 8, 0);
    }
    Some(())
}

/// 6C008: take a loan: at least 100, at most 50000 per level, due in a
/// year with 10% interest; one at a time, none where defaulted.
pub fn loan(m: &mut Machine, h: &mut impl BankHooks) {
    let a = account(m);
    if m.r8(a + 0xC) & 1 != 0 {
        h.message(m, 0x120, 1);
        return;
    }
    if m.r32(a + 8) != 0 {
        h.message(m, 0x121, 1);
        return;
    }
    let n = h.ask_amount(m) as i32;
    if n < 1 {
        return;
    }
    if n < 100 {
        h.message(m, 0x128, 1);
        return;
    }
    let cap = (m.r8(player(m) + 0x81) as i32).wrapping_mul(50_000);
    if cap < n {
        h.message(m, 0x127, 1);
        return;
    }
    let due = m.r32(CLOCK).wrapping_add(YEAR);
    let a = account(m);
    m.w32(a + 8, due);
    let owed = n.wrapping_add(n.wrapping_mul(10) / 100);
    m.w32(a + 4, owed as u32);
    add_balance(m, n as u32);
}

/// 6C0F7: open the houses page (some on offer, none owned).
pub fn houses_page(m: &mut Machine, h: &mut impl BankHooks) {
    if m.r8(HOUSES) == 0 {
        h.message(m, 0x11F, 1);
    } else if m.r32(player(m) + 0x74) != 0 {
        h.message(m, 0x11E, 1);
    } else {
        m.w8(PAGE, 1);
        m.w8(ROW, 0);
    }
}

/// 6C153: sell the house back for 85% of its price.
pub fn sell_house(m: &mut Machine, h: &mut impl BankHooks) {
    if m.r32(player(m) + 0x74) == 0 {
        return;
    }
    let price = m.r32(HOUSE_PRICE) as i32;
    m.w32(SALE, price.wrapping_sub(price.wrapping_mul(15) / 100) as u32);
    if h.confirm(m, 0x12A) != 0 {
        let s = m.r32(SALE);
        add_balance(m, s);
        m.w32(HOUSE_PRICE, 0);
        let p = player(m);
        m.w32(p + 0x74, 0);
    }
}

/// 6C1C9: open the ships page (none owned, a harbour here).
pub fn ships_page(m: &mut Machine, h: &mut impl BankHooks) {
    if m.r32(player(m) + 0x78) != 0 {
        h.message(m, 0x11C, 1);
    } else if m.r8(HARBOUR) == 0 {
        h.message(m, 0x11D, 1);
    } else {
        m.w8(PAGE, 2);
        m.w8(ROW, 0);
    }
}

/// 6C225: sell the ship back for 85% of its price.
pub fn sell_ship(m: &mut Machine, h: &mut impl BankHooks) {
    if m.r32(player(m) + 0x78) == 0 {
        return;
    }
    let price = m.r32(SHIP_PRICE) as i32;
    m.w32(SALE, price.wrapping_sub(price.wrapping_mul(15) / 100) as u32);
    if h.confirm(m, 0x12B) != 0 {
        let s = m.r32(SALE);
        add_balance(m, s);
        m.w32(SHIP_PRICE, 0);
        let p = player(m);
        m.w32(p + 0x78, 0);
    }
}

fn pointed_row(m: &Machine) -> i32 {
    (m.r16(MOUSE_Y) as i16 as i32 - 0x26) / 7
}

/// 6C722: select the house row under the pointer.
pub fn pick_house(m: &mut Machine) {
    let i = (m.r32(FIRST_ROW) as i32).wrapping_add(pointed_row(m));
    if (m.r8(HOUSES) as i32) > i {
        m.w8(ROW, i as u8);
    }
}

/// 6C76F: scroll the house list up.
pub fn scroll_up(m: &mut Machine) {
    let f = m.r32(FIRST_ROW);
    if f != 0 {
        m.w32(FIRST_ROW, f - 1);
    }
}

/// 6C796: scroll the house list down while rows remain below the page.
pub fn scroll_down(m: &mut Machine) {
    let n = m.r8(HOUSES) as i32;
    if n > 0xB && n - 0xB > m.r32(FIRST_ROW) as i32 {
        m.w32(FIRST_ROW, m.r32(FIRST_ROW).wrapping_add(1));
    }
}

/// 6C7D2: select the ship row under the pointer.
pub fn pick_ship(m: &mut Machine) {
    let i = pointed_row(m);
    if (m.r8(SHIPS) as i32) > i {
        m.w8(ROW, i as u8);
    }
}

/// 6C818: buy the selected house; notes where it is (region name to
/// 18DDB4, the town name to 18DD94).
pub fn buy_house(m: &mut Machine, h: &mut impl BankHooks) {
    let o = HOUSE_OFFERS + m.r8(ROW) as u32 * 0x14;
    if balance(m) < m.r32(o + 8) as i32 {
        h.message(m, 0x1C6, 1);
        return;
    }
    let price = m.r32(o + 8);
    m.w32(HOUSE_PRICE, price);
    add_balance(m, price.wrapping_neg());
    let p = player(m);
    m.w32(p + 0x74, m.r32(o + 0xC));
    m.w32(0x1A_41E4, m.r32(o).wrapping_sub(0x47));
    m.w32(0x1A_41DC, m.r32(o + 4));
    h.message(m, 0x11A, 1);
    let region_name = m.r32(0x18_37E8 + 4 * m.r8(0x19_6268) as u32);
    strcpy_at(m, 0x18_DDB4, region_name, 0x20, BANK_C, 0x287);
    let town = m.r32(0x19_5BDC);
    strcpy_at(m, 0x18_DD94, town, 0x20, BANK_C, 0x288);
    m.w8(PAGE, 0);
}

/// 6C924: buy the selected ship.
pub fn buy_ship(m: &mut Machine, h: &mut impl BankHooks) {
    let o = SHIP_OFFERS + m.r8(ROW) as u32 * 0x4A;
    if balance(m) < m.r32(o + 0x46) as i32 {
        h.message(m, 0x1C6, 1);
        return;
    }
    let price = m.r32(o + 0x46);
    add_balance(m, price.wrapping_neg());
    m.w32(SHIP_PRICE, price);
    let p = player(m);
    m.w32(p + 0x78, m.r32(o + 0x42));
    h.message(m, 0x11B, 1);
    m.w8(PAGE, 0);
}

/// 6C9C3: back to the account page.
pub fn back(m: &mut Machine) {
    m.w8(PAGE, 0);
}
