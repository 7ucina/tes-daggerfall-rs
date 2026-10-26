//! The item maker end to end in the Engine (enchanting.rs through its
//! hooks): an item chosen from the shown slots (586AF), a type without a
//! parameter and one with chosen from the positive list (56B40 then the
//! pick handlers 569D7 / 568D6), and the item made (56EF0): its
//! enchantments written into the block, its flag set, the maker reset.
use daggerfall::enchanting;
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::item;
use daggerfall::itemmaker;
mod common;

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

#[test]
fn an_item_is_enchanted() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    answer(&mut e, 0x5_5E35, &[1]);
    assert_eq!(e.m.r8(0x19_6274), 0xA, "the item maker is open");
    let player = e.m.r32(0x19_5AA0);
    let obj = daggerfall::object::create_child(&mut e.m, player, 0, 0xC0).unwrap();
    let blk = obj + 0x47;
    e.m.w16(blk + 0x20, 0);
    e.m.w16(blk + 0x3D, 1000);
    e.m.w16(blk + 0x43, 0xFFFF);
    e.m.w8(blk + 0x2A, 0);
    e.m.w32(0x1A_A568, obj);
    // free: no points or gold checked
    e.m.w8(0x19_5AE8, e.m.r8(0x19_5AE8) | 4);

    answer(&mut e, 0x5_86AF, &[9]);
    assert_eq!(e.m.r32(itemmaker::ITEM), blk, "the item chosen");
    assert_eq!(e.m.r32(enchanting::CAPACITY), 1000);

    // type 8 (no parameter)
    answer(&mut e, 0x5_6B40, &[]);
    assert_eq!(e.m.r32(itemmaker::PICKED), enchanting::POSITIVE_TYPE);
    assert_ne!(e.m.r8(0x19_40D4) & 4, 0, "the type list is up");
    answer(&mut e, enchanting::POSITIVE_TYPE, &[8]);
    assert_eq!(e.m.r8(item::SIDE), 0);
    assert_eq!((e.m.r16(item::PAIRS), e.m.r16(item::PAIRS + 2)), (8, 0xFFFF));

    // type 3 and its parameter 1
    answer(&mut e, 0x5_6B40, &[]);
    answer(&mut e, enchanting::POSITIVE_TYPE, &[3]);
    assert_eq!(e.m.r32(itemmaker::PICKED), enchanting::POSITIVE_SUB, "its parameters listed");
    answer(&mut e, enchanting::POSITIVE_SUB, &[1]);
    assert_eq!((e.m.r16(item::PAIRS + 4), e.m.r16(item::PAIRS + 6)), (3, 1));

    // type 0 ("cast when used"): its parameters are spells, named from
    // SPELLS.STD (39E5F) into the work buffer
    answer(&mut e, 0x5_6B40, &[]);
    answer(&mut e, enchanting::POSITIVE_TYPE, &[0]);
    assert_eq!(e.m.r32(itemmaker::PICKED), enchanting::POSITIVE_SUB, "the spells listed");
    let (work, first) = (e.m.r32(0x19_5C44), e.m.r32(enchanting::NAMES));
    assert!(first >= work && first < work + 0x1_0000, "a spell's name in the work buffer: {first:x}");
    answer(&mut e, enchanting::POSITIVE_SUB, &[0]);
    let spell = e.m.r8(e.m.r32(0x18_5875)) as u16;

    answer(&mut e, 0x5_6EF0, &[]);
    assert_eq!((e.m.r16(blk + 0x43), e.m.r16(blk + 0x45)), (8, 0xFFFF), "the first enchantment");
    assert_eq!((e.m.r16(blk + 0x47), e.m.r16(blk + 0x49)), (3, 1), "the second");
    assert_eq!((e.m.r16(blk + 0x4B), e.m.r16(blk + 0x4D)), (0, spell), "the third: the spell's id");
    assert_eq!(e.m.r16(blk + 0x4F), 0xFFFF, "the rest empty");
    assert_ne!(e.m.r8(blk + 0x2A) & 0x20, 0, "made");
    assert_eq!(e.m.r32(itemmaker::ITEM), 0, "given and the maker reset");
    assert_eq!(e.m.r8(item::SIDE), 0xFF);
}
