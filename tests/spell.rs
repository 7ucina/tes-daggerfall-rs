//! Spell rules against the original (harness/gen_spell.py).
use daggerfall::random::SEED;
use daggerfall::spell::*;
mod common;
use common::{bufs, digests, fnv, hex, place};

const REC: u32 = 0x30_0000;
const CASTER: u32 = 0x30_1000;
const TARGET: u32 = 0x30_2000;
const RESIST: u32 = 0x30_3000;
const ARENA: u32 = 0x31_0000;
const OUT: u32 = 0x32_0000;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = [0; 4];
    let mut faults = 0;
    for line in common::vectors("spell.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[1].parse().unwrap();
        let want = p[2];
        match a[0] {
            "cost" => {
                let b = bufs(n * 4, &[0x80, 0x400], p[1]);
                place(&mut m, &[REC, CASTER], &b);
                m.w16(FOUND_SLOT, hex(a[2]) as u16);
                m.w8(0x18_8AAD, hex(a[3]) as u8);
                m.mem[0x18_8A9B..0x18_8A9B + 9].fill(0);
                m.mem[0x18_8ABA..0x18_8ABA + 4].fill(0);
                let got = match spell_cost(&mut m, REC, CASTER) {
                    None => {
                        faults += 1;
                        // a fatal box in the port is not the original's fault
                        if m.exit_code.is_some() { "exit" } else { "fault" }.to_string()
                    }
                    Some(v) => {
                        let mc: Vec<u8> =
                            [&m.mem[0x18_8A9B..0x18_8A9B + 9], &m.mem[0x18_8ABA..0x18_8ABA + 4]].concat();
                        let f: String = m.mem[FACTORS as usize..FACTORS as usize + 8].iter().map(|b| format!("{b:02x}")).collect();
                        format!(
                            "{:x} {:x} {:x} {} {:08x} {}",
                            v as u32,
                            m.r32(COST_RECORD),
                            m.r16(FOUND_SLOT),
                            f,
                            fnv(&mc),
                            digests(&m, &[REC, CASTER], &[0x80, 0x400])
                        )
                    }
                };
                assert_eq!(got, want, "{line:.120}");
                seen[0] += 1;
            }
            "save" => {
                let b = bufs(n * 4, &[0x400, 0x10], p[1]);
                place(&mut m, &[TARGET, RESIST], &b);
                m.w32(SAVE_BONUS, hex(a[6]));
                m.w32(SEED, hex(a[7]));
                let v = saving_throw(&mut m, hex(a[2]), hex(a[3]), TARGET, hex(a[4]), hex(a[5]));
                assert_eq!(format!("{v:x} {:x}", m.r32(SEED)), want, "{line:.120}");
                seen[1] += 1;
            }
            "has" => {
                place(&mut m, &[ARENA], &bufs(n * 4, &[0x2000], p[1]));
                let v = has_effect(&m, ARENA, hex(a[2]), hex(a[3]));
                assert_eq!(format!("{v:x}"), want, "{line:.120}");
                seen[2] += 1;
            }
            "find" => {
                place(&mut m, &[ARENA], &bufs(n * 4, &[0x2000], p[1]));
                m.mem[OUT as usize..OUT as usize + 8].fill(0);
                m.w32(FOUND_OBJECT, 0);
                m.w16(FOUND_SLOT, 0);
                let v = find_effect(&mut m, ARENA, hex(a[2]), hex(a[3]), hex(a[4]));
                let o: String = m.mem[OUT as usize..OUT as usize + 8].iter().map(|b| format!("{b:02x}")).collect();
                let got = format!("{v:x} {o} {:x} {:x}", m.r32(FOUND_OBJECT), m.r16(FOUND_SLOT));
                assert_eq!(got, want, "{line:.120}");
                seen[3] += 1;
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(seen, [2000; 4]);
    let _ = faults; // division faults are gone (the divide-error handler); others may be 0
}
