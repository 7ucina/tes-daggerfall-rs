//! The court's optional fixes (docs/fixes.md, round fix-court), each case
//! harness/confirm_fixes.py's on the original: with the fix off the port
//! gives the original's result, with it on the corrected one.
use daggerfall::crime::{self, CrimeHooks};
use daggerfall::damage::ScreenHooks;
use daggerfall::fixes;
use daggerfall::machine::Machine;
use daggerfall::time::TimeHooks;
mod common;

/// Every call the court makes outside crime.c answered 0, as
/// confirm_fixes.py's stubs and records leave them.
struct Quiet;

impl TimeHooks for Quiet {
    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
}

impl ScreenHooks for Quiet {
    fn screen(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
}

impl CrimeHooks for Quiet {
    fn load_image(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
    fn show(&mut self, _: &mut Machine, _: u32) {}
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn after_walk(&mut self, _: &mut Machine) {}
    fn ask(&mut self, _: &mut Machine, _: [u32; 7]) {}
    fn faction_event(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn release(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn delete_object(&mut self, _: &mut Machine, _: u32) {}
}

const PLAYER: u32 = 0x19_5BE0;
const P: u32 = 0x30_0000;
const ITEM: u32 = 0x0100_2000;

/// confirm_fixes.py `plea`: 2118B's step 8 (a debate) with Etiquette 40 and
/// the item in slot 8 at +18Fh; the slot's pointer and Etiquette's uses.
fn plea(fixes: u64) -> Option<(u32, u16)> {
    let mut m = common::machine()?;
    m.fixes = fixes;
    let (scr, img) = (0x31_0000u32, 0x33_0000u32);
    m.mem[P as usize..P as usize + 0x400].fill(0);
    m.w16(P + 0xA3, 40);
    m.w16(P + 0x2A, 50);
    m.w32(P + 0x18F, ITEM);
    m.mem[scr as usize..scr as usize + 64000].fill(0);
    m.mem[img as usize..img as usize + 64000].fill(0);
    m.w32(PLAYER, P);
    m.w32(0x14_3550, scr);
    m.w32(0x19_5BE8, img);
    // confirm_fixes.py answers the session check 20C87 with 1: in session,
    // the mode the court sets (15h)
    m.w8(0x19_6274, 0x15);
    m.w8(0x19_0D18, 8);
    m.w8(crime::PLEA, 1);
    m.w8(0x19_6268, 0);
    m.w32(daggerfall::random::SEED, 5);
    crime::court_step(&mut m, &mut Quiet).expect("step 8");
    Some((m.r32(P + 0x18F), m.r16(P + 0x9F + 6)))
}

#[test]
fn plea_practises_the_skill_not_its_value() {
    let Some(off) = plea(0) else { return };
    // the original (confirm_fixes.py plea): "slot 8 item pointer 01002000
    // -> 01002001 ...; Etiquette uses +9Fh+6: 0"
    assert_eq!(off, (ITEM + 1, 0), "off: the original's");
    let on = plea(1 << fixes::PLEA_SKILL_BY_VALUE.bit).unwrap();
    assert_eq!(on, (ITEM, 1), "on: the item kept, Etiquette practised once");
}

/// 20C87's sentence for crime 4 at legal reputation `rep` (region 0) and
/// the days it makes with every coin tails (confirm_fixes.py holds rand()
/// at 0): three a 40-gold chunk.
fn sentence(fixes: u64, rep: i16) -> Option<(i32, i32)> {
    let mut m = common::machine()?;
    m.fixes = fixes;
    m.w8(0x19_6268, 0);
    m.w16(0x18_F08C + 2, rep as u16);
    let s = crime::sentence(&m, 3);
    Some((s, s / 0x28 * 3))
}

#[test]
fn a_good_name_shortens_the_sentence() {
    let Some(_) = common::machine() else { return };
    let days = |f: u64, rep: i16| sentence(f, rep).unwrap().1;
    // the original (confirm_fixes.py sentence, crime 4: base 1000,
    // multiplier 6, clamp 10..1500): "rep -50: 96 days | rep 0: 75 days |
    // rep 50: 96 days"
    assert_eq!([-50, 0, 50].map(|r| days(0, r)), [96, 75, 96], "off: the original's");
    let on = 1 << fixes::SENTENCE_REP_SIGN.bit;
    assert_eq!([-50, 0, 50].map(|r| days(on, r)), [96, 75, 51], "on: +50 takes 300 off");
    // the clamp still bounds it: the top reputation leaves 1000 - 600 =
    // 400 (30 days), the bottom 1600 held at the maximum 1500
    assert_eq!(sentence(on, 100).unwrap(), (400, 30));
    assert_eq!(sentence(on, -100).unwrap().0, 1500);
    assert_eq!(sentence(0, 100).unwrap().0, 1500, "off: the top reputation as the bottom");
    // a crime whose multiplier takes it under its minimum is held there
    let mut m = common::machine().unwrap();
    m.fixes = on;
    m.w16(0x18_F08C + 2, 100);
    for c in 0..14u32 {
        let rec = 0x17_9EE0 + 8 * c;
        let (lo, hi) = (m.r16(rec + 4) as i16 as i32, m.r16(rec + 6) as i16 as i32);
        let s = crime::sentence(&m, c);
        assert!(s >= lo && (s <= hi || hi < lo), "crime {}: {s} outside {lo}..{hi}", c + 1);
    }
}
