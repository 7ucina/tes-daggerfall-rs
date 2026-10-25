//! runspell.c 5B408 against the original (harness/gen_lands.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::spell::*;
mod common;
use common::{bufs, digests, hex, place};

const SPELL: u32 = 0x33_0000;
const TARGET: u32 = 0x33_1000;
const CASTER: u32 = 0x33_2000;
const PTR: u32 = 0x33_3000;
const AT: [u32; 5] = [SPELL, TARGET, CASTER, 0x33_4000, 0x33_6000];
const SIZES: [usize; 5] = [0x100, 0x400, 0x400, 0x1000, 0x1000];

struct Rec(Vec<String>);

impl SpellHooks for Rec {
    fn message(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("M {text:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut cases, mut faults) = (0, 0);
    for line in common::vectors("lands.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[0].parse().unwrap();
        place(&mut m, &AT, &bufs(n * 8, &SIZES, p[1]));
        m.w32(PTR, TARGET);
        m.w32(GAME_TIME, hex(a[1]));
        m.w8(OUTDOORS, hex(a[2]) as u8);
        m.w32(SAVE_BONUS, hex(a[3]));
        m.w32(SEED, hex(a[4]));
        m.w32(FOUND_OBJECT, 0);
        m.w16(FOUND_SLOT, 0);
        let mut h = Rec(Vec::new());
        let got = match spell_lands(&mut m, &mut h, SPELL, PTR, hex(a[5])) {
            None => {
                faults += 1;
                // a fatal box in the port is not the original's fault
                if m.exit_code.is_some() { "exit" } else { "fault" }.to_string()
            }
            Some(v) => format!(
                "{v:x} {:x} {:x} {:x} {:x} {}",
                m.r32(SEED),
                m.r32(PTR),
                m.r32(FOUND_OBJECT),
                m.r16(FOUND_SLOT),
                digests(&m, &AT, &SIZES)
            ),
        };
        assert_eq!(got, p[2], "{line:.120}");
        if got != "fault" {
            assert_eq!(h.0.join(" ; "), p.get(3).copied().unwrap_or(""), "{line:.120}");
        }
        cases += 1;
    }
    assert_eq!(cases, 5000);
    let _ = faults; // division faults are gone (the divide-error handler); others may be 0
}
