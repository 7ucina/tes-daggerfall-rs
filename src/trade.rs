//! Shop prices and haggling (the routines around 977F2..97C2E), and the
//! guild spell purchase built on them (guilds.c 6F9EF/7069D).
//!
//! State:
//!   [195A9C]+19h  byte  the shop's quality (the building's), 1..20
//!   [196268]      byte  the region; 18F092 + 50h*region the region's price
//!                       factor (word, per mille)
//!   [195BE0]      the player's block: +F1h word mercantile skill, +2Ah word
//!                 personality
//!   195D2C        dword the price asked; 195D30 dword the price offered
//!   195D38        dword the shop kind (2 = buying from the player, 4 = ...)
//!   195B34        the basket object (its children are the items)
//!   1AA5F7        byte  a haggle under way
//!   1940DB bit 80h, holiday 2Bh at a shop of kind 4: the deal is free (1)
//!   196274 = 8, 196271 = 2: the deal is off (-1)
//!   1788DF        dword the spell price factor (/256)
//!
//! Divisions by 256 are the original's signed shifts that round toward
//! zero; multiplications wrap at 32 bits.

use crate::calendar::{CLOCK, holiday_today};
use crate::character::add_skill_uses;
use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::object;
use crate::spell::spell_cost;

pub const SHOP: u32 = 0x19_5A9C;
pub const REGION: u32 = 0x19_6268;
pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const ASKED: u32 = 0x19_5D2C;
pub const OFFERED: u32 = 0x19_5D30;
pub const SHOP_KIND: u32 = 0x19_5D38;
pub const BASKET: u32 = 0x19_5B34;
pub const HAGGLING: u32 = 0x1A_A5F7;
pub const SPELL_FACTOR: u32 = 0x17_88DF;
/// The spell record a guild offers for sale.
pub const SPELL_ON_SALE: u32 = 0x17_8A0A;
const REGION_PRICES: u32 = 0x18_F092;
/// The holiday on which prices change.
const PRICE_HOLIDAY: u32 = 0x2B;

pub trait TradeHooks {
    /// 7DDC9: the shopkeeper's remark `n`.
    fn remark(&mut self, m: &mut Machine, n: u32);
    /// 3F09F: message `n`.
    fn message(&mut self, m: &mut Machine, n: u32, k: u32);
    /// 7F2A8: can the player pay `gold`?
    fn can_pay(&mut self, m: &mut Machine, gold: u32) -> u32;
    /// 7F1E3: take `gold` from the player.
    fn pay(&mut self, m: &mut Machine, gold: u32);
}

fn quality(m: &Machine) -> i32 {
    m.r8(m.r32(SHOP).wrapping_add(0x19)) as i32
}

fn div256(x: i32) -> i32 {
    x / 256
}

/// 977F2: `value` at the region's prices (per mille); negative becomes 1.
pub fn region_price(m: &Machine, value: i32) -> i32 {
    let factor = m.r16(REGION_PRICES + 0x50 * m.r8(REGION) as u32) as i32;
    let p = factor.wrapping_mul(value) / 1000;
    if p < 0 { 1 } else { p }
}

/// 97BD9: a shop's price for `value`: the region's price, then 1% per
/// quality point from 10, then doubled.
pub fn shop_price(m: &Machine, value: i32) -> i32 {
    let mut p = region_price(m, value);
    p = p.wrapping_add((quality(m) - 10).wrapping_mul(p) / 100);
    p.wrapping_add(p)
}

/// One side of the haggle: (skill vs shop) as two 128..256 factors.
fn factor(a: i32, b: i32) -> i32 {
    let x = a.wrapping_shl(8) / 200 + 0x80;
    let y = b.wrapping_shl(8) / 200 + 0x80;
    div256(x.wrapping_mul(y))
}

/// 9784E: the price the haggle comes to for `price` - buying from the shop
/// (`selling` 0: mercantile counts 3/4, personality 1/4 against the
/// shop's quality) or selling to it (179/256 and 51/256); kept in 195D30.
pub fn offer(m: &mut Machine, price: i32, selling: u32) -> i32 {
    let shop = (quality(m) - 10) * 5 + 0x32;
    let player = m.r32(PLAYER);
    let merc = m.r16(player.wrapping_add(0xF1)) as i16 as i32;
    let pers = m.r16(player.wrapping_add(0x2A)) as i16 as i32;
    let f = if selling == 0 {
        let x = factor(100 - merc, shop);
        let y = factor(100 - pers, shop);
        div256(x.wrapping_mul(0xC0)) + div256(y.wrapping_shl(6))
    } else {
        let x = factor(merc, 100 - shop);
        let y = factor(pers, 100 - shop);
        div256(x.wrapping_mul(0xB3)) + div256(y.wrapping_mul(0x33))
    };
    let p = div256(price.wrapping_mul(f));
    m.w32(OFFERED, p as u32);
    p
}

/// 97764: the basket's worth (its items' values +6Bh, except those flagged
/// 20h in +15h) at the shop's prices, and the offer for it.
pub fn basket_price(m: &mut Machine) -> i32 {
    let mut total: i32 = 0;
    let mut p = m.r32(m.r32(BASKET).wrapping_add(0x3F));
    while p != 0 {
        if m.r16(p + 0x15) & 0x20 == 0 {
            total = total.wrapping_add(m.r32(p + 0x6B) as i32);
        }
        p = m.r32(p + 0x37);
    }
    let asked = shop_price(m, total);
    m.w32(ASKED, asked as u32);
    offer(m, asked, 1);
    asked
}

fn free_deal(m: &Machine) -> bool {
    let holiday = holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32);
    (m.r32(SHOP_KIND) == 4 && holiday == PRICE_HOLIDAY) || m.r8(0x19_40DB) & 0x80 != 0
}

/// 97A85: start a haggle and remark on the offer: below half the asking
/// price 104h, below three quarters 105h, else 106h (3 more when the shop
/// buys); nothing on a free deal.
pub fn remark(m: &mut Machine, h: &mut impl TradeHooks) {
    m.w8(HAGGLING, 1);
    if free_deal(m) {
        return;
    }
    let asked = m.r32(ASKED) as i32;
    let offered = m.r32(OFFERED) as i32;
    let mut n = if asked >> 1 > offered {
        0x104
    } else if asked - (asked >> 2) > offered {
        0x105
    } else {
        0x106
    };
    if m.r32(SHOP_KIND) == 2 {
        n += 3;
    }
    h.remark(m, n);
}

/// 97B2A: the deal: 0 without a haggle, 1 when free, -1 when off, else the
/// offered price (and a use of the mercantile skill).
pub fn deal(m: &mut Machine) -> i32 {
    if m.r8(HAGGLING) == 0 {
        return 0;
    }
    if free_deal(m) {
        return 1;
    }
    if m.r8(0x19_6274) == 8 {
        return -1;
    }
    m.w8(HAGGLING, 0);
    if m.r8(0x19_6271) == 2 {
        return -1;
    }
    add_skill_uses(m, 0xE, 1);
    m.r32(OFFERED) as i32
}

/// 7069D: haggle for a spell worth `value`: the shop's price, the buying
/// offer scaled by the spell factor, the remark, the deal.
pub fn spell_price(m: &mut Machine, h: &mut impl TradeHooks, value: i32) -> i32 {
    m.w32(ASKED, value as u32);
    let asked = shop_price(m, value);
    m.w32(ASKED, asked as u32);
    let o = offer(m, asked, 0);
    let o = div256(o.wrapping_mul(m.r32(SPELL_FACTOR) as i32));
    m.w32(OFFERED, o as u32);
    remark(m, h);
    deal(m)
}

/// 6F9EF: buy the spell on sale: 4 times its casting cost (half on the
/// price holiday), haggled; if paid, a copy goes into the spellbook (the
/// item 1Bh/0 the player carries). None where the cost or the object pool
/// fails.
pub fn buy_spell(m: &mut Machine, h: &mut impl TradeHooks) -> Option<()> {
    let record = m.r32(SPELL_ON_SALE);
    let mut cost = spell_cost(m, record, m.r32(PLAYER))?.wrapping_shl(2);
    if holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32) == PRICE_HOLIDAY {
        cost >>= 1;
    }
    let price = spell_price(m, h, cost);
    if price < 0 {
        return Some(());
    }
    if h.can_pay(m, price as u32) == 0 {
        h.message(m, 0x1C6, 1);
        return Some(());
    }
    h.pay(m, price as u32);
    let book = object::find_item(m, m.r32(m.r32(PLAYER_OBJECT).wrapping_add(0x3F)), 0x1B, 0);
    let spell = object::create_child(m, book, 0, 0x59)?;
    m.w8(spell, 9);
    let id = object::new_id(m, 100);
    m.w32(spell + 0x1F, id);
    memcpy_at(m, spell + 0x47, m.r32(SPELL_ON_SALE), 0x59, 0x17_5EAA, 0x3E0, 4);
    Some(())
}
