//! Round fix-investigate-3 (docs/rounds/fix-investigate-3.md): the rest of
//! the catalogue's unconfirmed reports, each on the case
//! harness/confirm_fixes.py runs on the original - with the fix off the
//! port gives the original's result (quoted from its output), with it on
//! the corrected one.
use daggerfall::damage::{infect_lycanthropy, infect_vampirism};
use daggerfall::enchanting::{NAMES, type_list};
use daggerfall::fixes::{self, Fix};
use daggerfall::inventory::{EquipHooks, InvHooks};
use daggerfall::invuse::ActionHooks;
use daggerfall::invwin::{ACTION, PILE, SHOP_KIND, drop_gold, pile_click};
use daggerfall::itemgen::ItemHooks;
use daggerfall::itemmaker::{ITEM as MADE, MakerHooks};
use daggerfall::machine::Machine;
use daggerfall::text::{TextHooks, expand};
mod common;

const PLAYER: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
const CLOCK: u32 = 0x19_5BF4;
const TYPED: u32 = 0x19_5B8C;

fn with(m: &mut Machine, f: &Fix, on: bool) {
    m.fixes = if on { 1 << f.bit } else { 0 };
}

/// The window's callees: the number typed, nothing else.
struct Typing(u32);

impl InvHooks for Typing {
    fn break_item(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        Some(())
    }
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
    fn remove_effect(&mut self, _: &mut Machine, _: u32) {}
    fn start_spell(&mut self, _: &mut Machine, _: u32) {}
}
impl EquipHooks for Typing {
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
}
impl ItemHooks for Typing {
    fn magic_item(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("gold is no magic item")
    }
    fn artifact(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("gold is no artifact")
    }
    fn book(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("gold is no book")
    }
}
impl ActionHooks for Typing {
    fn call(&mut self, m: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        if addr == 0x8_C4E4 {
            m.w32(TYPED, self.0);
        }
        0
    }
}

/// confirm_fixes.py `drop_gold`: "40 of 100: 60 left | 100 of 100: 0 left |
/// 101 of 100: 100 left | 0 of 100: 100 left | objects made: none". Fixed,
/// the gold lies in the pile, and picked up it is all there again; in a
/// shop's window, whose list is the shop's, it stays with the player.
#[test]
fn dropped_gold_vanishes_both_sides() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    for on in [false, true] {
        for shop in [0u32, 2] {
            for (typed, lost) in [(40u32, 40u32), (100, 100), (101, 0), (0, 0)] {
                pw.restore();
                let player = pw.player_sized(0x230);
                let world = pw.m.r32(common::WORLD);
                let pile = pw.child(world, 0);
                let m = &mut pw.m;
                with(m, &fixes::DROPPED_GOLD_VANISHES, on);
                let gold = m.r32(PLAYER) + 0x85;
                m.w32(gold, 100);
                m.w16(m.r32(PLAYER) + 0x20, 50); // strength: what it may carry
                m.w32(CAMERA, player);
                m.w32(PILE, pile);
                m.w32(SHOP_KIND, shop);
                let mut h = Typing(typed);
                drop_gold(m, &mut h);
                let made = m.r32(pile + 0x3F);
                let what = format!("fix {on}, shop kind {shop}, {typed} typed");
                if !on {
                    assert_eq!((m.r32(gold), made), (100 - lost, 0), "the original: gone, nothing made; {what}");
                } else if shop != 0 || lost == 0 {
                    assert_eq!((m.r32(gold), made), (100, 0), "nothing dropped; {what}");
                } else {
                    assert_eq!(m.r32(gold), 100 - lost, "{what}");
                    assert_ne!(made, 0, "a pile of gold; {what}");
                    let b = made + 0x47;
                    assert_eq!((m.r8(made), m.r16(b + 0x20), m.r16(b + 0x22), m.r32(b + 0x24)), (2, 0x1C, 0, lost), "{what}");
                    assert_eq!(m.r32(made + 0x37), 0, "one object only; {what}");
                    // clicked in the pile with the "take" button lit
                    m.w32(ACTION, 2);
                    pile_click(m, &mut h, made).expect("the gold taken");
                    assert_eq!((m.r32(gold), m.r32(pile + 0x3F)), (100, 0), "all of it back; {what}");
                }
                assert!(!m.stopped(), "{what}");
            }
        }
    }
}

/// confirm_fixes.py `lycan_vampire`: "a werewolf: pending 0 .. | bitten:
/// pending 5320, kind+1 0, flags 14 .. | come due: pending 0 .., shown
/// nothing". A werebeast bitten by a vampire (2F2FA), or by another
/// werebeast (2F288), gets a pending curse - and its dream - that never
/// takes hold; fixed, none. Anyone else is infected both ways.
#[test]
fn lycan_vampire_both_sides() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    for on in [false, true] {
        for beast in [false, true] {
            for vampire in [false, true] {
                pw.restore();
                let player = pw.player_sized(0x230);
                if beast {
                    // the lycanthropy record 66D3C makes (65h: a wolf)
                    let dis = pw.child(player, 0x2F);
                    pw.m.w8(dis, 0xB);
                    pw.m.w8(dis + 0x47, 0x65);
                }
                let m = &mut pw.m;
                with(m, &fixes::LYCAN_VAMPIRE, on);
                let p = m.r32(PLAYER);
                m.w8(p + 0x81, 5);
                m.w32(CLOCK, 1000);
                assert_eq!(daggerfall::disease::is_werebeast(m), beast);
                if vampire { infect_vampirism(m) } else { infect_lycanthropy(m, 1) }
                let got = (m.r32(p + 0x1F3), m.r16(p + 0x6C), m.r8(p + 0x40) & 0x10);
                let want = if on && beast { (0, 0, 0) } else { (5320, if vampire { 0 } else { 2 }, 0x10) };
                assert_eq!(got, want, "fix {on}, werebeast {beast}, vampire {vampire}");
            }
        }
    }
}

struct NoText;
impl TextHooks for NoText {
    fn quest_symbol(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        None
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
}

fn text(m: &mut Machine, code: &str) -> String {
    let (src, dst) = (0x30_7000u32, 0x30_7100u32);
    m.mem[src as usize..src as usize + 0x200].fill(0);
    m.mem[src as usize..src as usize + code.len()].copy_from_slice(code.as_bytes());
    expand(m, &mut NoText, src, dst).expect("the code expands");
    m.mem[dst as usize..].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

const ITEM: u32 = 0x30_6000;

fn item(m: &mut Machine, group: u16, kind: u16, metal: u8, class: u8) {
    m.mem[ITEM as usize..ITEM as usize + 0x80].fill(0);
    m.w16(ITEM + 0x43, 0xFFFF);
    m.w16(ITEM + 0x20, group);
    m.w16(ITEM + 0x22, kind);
    m.w8(ITEM + 0x36, metal);
    m.w8(ITEM + 0x37, class);
    m.w32(0x19_5A80, ITEM);
}

/// confirm_fixes.py `info_figures`: "leather: +1, doll +3 | chain: +3, doll
/// +6 | plate 0: +3, doll +7 | .. | plate 9: +10, doll +21". Fixed, the box
/// gives the doll's figure; a shield's and a weapon's %mod don't change.
#[test]
fn info_armour_value_both_sides() {
    let Some(pw) = common::PoolWorld::new() else { return };
    let mut m = pw.m;
    let original = [(0u8, 0u8, 1), (1, 0, 3), (2, 0, 3), (2, 1, 4), (2, 2, 4), (2, 3, 5), (2, 4, 6), (2, 5, 7), (2, 6, 7),
        (2, 7, 8), (2, 8, 9), (2, 9, 10)];
    let doll = [3, 6, 7, 9, 9, 11, 13, 15, 15, 17, 19, 21];
    for ((class, metal, info), doll) in original.into_iter().zip(doll) {
        item(&mut m, 2, 1, metal, class);
        with(&mut m, &fixes::INFO_ARMOUR_VALUE, false);
        assert_eq!(text(&mut m, "%mod"), format!("+{info}"), "off: class {class}, metal {metal}");
        with(&mut m, &fixes::INFO_ARMOUR_VALUE, true);
        assert_eq!(text(&mut m, "%mod"), format!("+{doll}"), "on: class {class}, metal {metal}");
        assert_eq!(daggerfall::armour::item_value(&m, ITEM) / 5, doll, "the doll's own figure");
    }
    for (group, kind) in [(2, 7), (2, 10), (3, 0), (3, 5)] {
        item(&mut m, group, kind, 5, 2);
        with(&mut m, &fixes::INFO_ARMOUR_VALUE, false);
        let off = text(&mut m, "%mod");
        with(&mut m, &fixes::INFO_ARMOUR_VALUE, true);
        assert_eq!(text(&mut m, "%mod"), off, "a shield or a weapon: group {group}, kind {kind}");
    }
}

/// confirm_fixes.py `info_figures`: "metal 0 (word -10): 0 - 4, struck 0-5
/// | metal 1: 1 - 6, struck 1-6 | metal 3: 3 - 8, struck 2-7 | .. | metal 9
/// (word 60): 13 - 18, struck 7-12" (a dagger, 1-6). Fixed, what the blow
/// 2D62F rolls.
#[test]
fn info_damage_range_both_sides() {
    let Some(pw) = common::PoolWorld::new() else { return };
    let mut m = pw.m;
    let original = ["0 - 4", "1 - 6", "1 - 6", "3 - 8", "5 - 10", "7 - 12", "7 - 12", "9 - 14", "11 - 16", "13 - 18"];
    let struck = ["0 - 5", "1 - 6", "1 - 6", "2 - 7", "3 - 8", "4 - 9", "4 - 9", "5 - 10", "6 - 11", "7 - 12"];
    for metal in 0..10u8 {
        item(&mut m, 3, 0, metal, 2);
        with(&mut m, &fixes::INFO_DAMAGE_RANGE, false);
        assert_eq!(text(&mut m, "%wdm"), original[metal as usize], "off: metal {metal}");
        with(&mut m, &fixes::INFO_DAMAGE_RANGE, true);
        assert_eq!(text(&mut m, "%wdm"), struck[metal as usize], "on: metal {metal}");
    }
}

impl daggerfall::item::ItemHooks for Typing {
    fn spell_cost(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        unreachable!("no cost is asked")
    }
}
impl MakerHooks for Typing {
    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
}

/// confirm_fixes.py `item_maker`: the positive list 574DA offers, the same
/// fifteen for an armour (group 2) and a weapon (3): 0 to 0Eh. Fixed, types
/// 2 ("Cast when strikes") and 4 ("Potent vs") are a weapon's alone.
#[test]
fn item_maker_weapon_only_both_sides() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    const POSITIVE: u32 = 0x18_0A7A;
    for on in [false, true] {
        for group in [2u16, 3, 0x19] {
            pw.restore();
            let m = &mut pw.m;
            with(m, &fixes::ITEM_MAKER_WEAPON_ONLY, on);
            m.mem[ITEM as usize..ITEM as usize + 0x80].fill(0);
            m.w16(ITEM + 0x20, group);
            m.w32(MADE, ITEM);
            m.w32(0x19_5C44, 0x31_0000);
            m.mem[0x19_9868..0x19_98E0].fill(0xFF); // nothing excluded
            m.mem[0x19_0CE4..0x19_0CEE].fill(0xFF); // no slot chosen
            type_list(m, &mut Typing(0), POSITIVE, 0).expect("the list");
            let shown: Vec<u32> = (0..32).map(|i| m.r32(NAMES + 4 * i)).take_while(|&p| p != 0).collect();
            let want: Vec<u32> =
                (0..15).filter(|k| !(on && group != 3 && [2, 4].contains(k))).map(|k| m.r32(POSITIVE + 4 * k)).collect();
            assert_eq!(shown, want, "fix {on}, group {group:x}");
        }
    }
}
