//! SOS's digital sample queries A2460 / A2687 (src/sos.rs sample_done,
//! sample_stop) against the original (harness/gen_sosdigi.py): the
//! answer or the fault, and the sample's flag byte after.
use daggerfall::sos;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let top = m.mem.len() as u32;
    let mut cases = 0;
    for line in common::vectors("sosdigi.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let c: Vec<u32> = p[0].split(' ').skip(1).map(hex).collect();
        let w: Vec<u32> = p[1].split(' ').map(hex).collect();
        let (op, drv, hd) = (c[0], c[1], c[2]);
        let (at, dp, tp, flag) = (w[0], w[1], w[2], w[3]);
        m.w32(at, dp);
        let s = tp.wrapping_add(hd.wrapping_mul(0xF0));
        let has = dp != 0 && tp != 0 && (s as u64) + 0x22 <= top as u64;
        if dp != 0 {
            m.w32(dp + 0x58, tp);
        }
        if tp != 0 && (s as u64) + 0x22 <= top as u64 {
            m.w8(s + 0x21, flag as u8);
        }
        let r = common::run(&mut m, |m| {
            Some(if op == 0xA_2460 { sos::sample_done(m, drv, hd) } else { sos::sample_stop(m, drv, hd) })
        });
        let out = match r {
            Some(v) => format!("ok {v:x}"),
            None => "fault".into(),
        };
        assert_eq!(out, p[2], "case {}", p[0]);
        let after = if has { format!("{:02x}", m.r8(s + 0x21)) } else { "-".into() };
        assert_eq!(after, p[3], "flag, case {}", p[0]);
        // put the planted words back for the next case (the original's
        // session is restored)
        m.w32(at, 0);
        if dp != 0 {
            m.w32(dp + 0x58, 0);
        }
        if has {
            m.w8(s + 0x21, 0);
        }
        cases += 1;
    }
    assert!(cases > 0);
}
