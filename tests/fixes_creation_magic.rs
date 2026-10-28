//! Round fix-creation-magic's fixes in the class maker's Increased Magery
//! (551B1 kind 8, custom.rs `apply_advantage`): fixes::MAGERY_CLEAR_WIPES
//! and fixes::MAGERY_ONLY_LAST, each off (the original's result, as
//! harness/confirm_fixes.py `magery` runs FALL.EXE: picks of options 0 and
//! 3 leave the word 0C12h, option 3; removing one leaves 1400h) and on.
//! The recast fix's test is tests/spellbook.rs `recast_missing_spell_fixed`.
mod common;

use daggerfall::custom::{CLASS, COUNT, LIST, SPECIALS, apply_advantage};
use daggerfall::fixes::{MAGERY_CLEAR_WIPES, MAGERY_ONLY_LAST};
use daggerfall::machine::Machine;

/// The class block confirm_fixes.py's `magery` builds.
const CLS: u32 = 0x30_5000;
/// No magery (5 in bits 10..12), Athleticism (bit 1), sunlight (bit 4).
const START: u16 = 0x1400 | 2 | 0x10;

/// A class with Increased Magery picked as `picks` (options, in the
/// advantages' list in order) on `fixes`, then entry `remove` taken out
/// where given (the list still holding it, as 550D6 clears it before the
/// entries move up): the class's +4 word after the picks and after.
fn magery(m: &mut Machine, fixes: u64, picks: &[u32], remove: Option<i32>) -> (u16, u16) {
    m.fixes = fixes;
    for i in 0..0x4A {
        m.w8(CLS + i, 0);
    }
    m.w32(CLASS, CLS);
    m.w16(LIST, 0);
    m.w16(CLS + 4, START);
    for (i, &o) in picks.iter().enumerate() {
        m.w8(SPECIALS + 2 * i as u32, 8);
        m.w8(SPECIALS + 2 * i as u32 + 1, o as u8);
        m.w8(COUNT, i as u8 + 1);
        apply_advantage(m, i as i32, 0);
    }
    let picked = m.r16(CLS + 4);
    if let Some(i) = remove {
        apply_advantage(m, i, 1);
    }
    (picked, m.r16(CLS + 4))
}

fn bits(fixes: &[&daggerfall::fixes::Fix]) -> u64 {
    fixes.iter().fold(0, |b, f| b | 1 << f.bit)
}

#[test]
fn magery_fixes_off_and_on() {
    let Some(img) = common::image() else { return };
    let mut m = Machine::new(&img);
    let both = bits(&[&MAGERY_CLEAR_WIPES, &MAGERY_ONLY_LAST]);
    // off: the original's (confirm_fixes.py `magery` on FALL.EXE)
    assert_eq!(magery(&mut m, 0, &[0, 3], Some(1)), (0x0C12, 0x1400));
    // MageryOnlyLast: the stronger pick stands (option 0, 3x, over 3,
    // 1.5x), in either order; removing one leaves the strongest left
    let last = bits(&[&MAGERY_ONLY_LAST]);
    assert_eq!(magery(&mut m, last, &[0, 3], None).0, 0x0012);
    assert_eq!(magery(&mut m, last, &[3, 0], None).0, 0x0012);
    assert_eq!(magery(&mut m, last, &[4, 1], None).0, 0x0412);
    // ... alone it still wipes the word's other specials on removal
    assert_eq!(magery(&mut m, last, &[0, 3], Some(0)).1, 0x0C00);
    // MageryClearWipes: removal keeps Athleticism and sunlight, magery
    // back to none
    let wipes = bits(&[&MAGERY_CLEAR_WIPES]);
    assert_eq!(magery(&mut m, wipes, &[0, 3], Some(1)), (0x0C12, 0x1412));
    // both: the strongest pick left, the rest kept
    assert_eq!(magery(&mut m, both, &[0, 3], Some(1)), (0x0012, 0x0012));
    assert_eq!(magery(&mut m, both, &[0, 3], Some(0)), (0x0012, 0x0C12));
    assert_eq!(magery(&mut m, both, &[2], Some(0)), (0x0812, 0x1412));
}
