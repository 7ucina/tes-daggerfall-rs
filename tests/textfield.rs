//! The text field's set-up 8C566 (and XnGine's key flush 142790) against
//! the original (harness/gen_textfield.py): DGROUP, the scan table and
//! the heap compared.
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const TEXTS: u32 = 0x1E6_0000;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("textfield.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        put(&mut m, TEXTS, &[0; 0x1000]);
        put(&mut m, 0x1FF_E000, &[0; 0x2000]);
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            if p[0] == "bytes" {
                put(&mut m, hex(p[1]), &bytes(p[2]));
            } else {
                let (a, size, v) = (hex(p[0]), hex(p[1]), hex(p[2]));
                for k in 0..size {
                    m.w8(a + k, (v >> (8 * k)) as u8);
                }
            }
        }
        let a: Vec<u32> = f[2].split(' ').map(hex).collect();
        let got = common::run(&mut m, |m| {
            daggerfall::textfield::open(m, a[0], a[1]);
            Some(())
        });
        assert_eq!(if got.is_some() { "ok" } else { "fault" }, f[3], "result: {}", f[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x14_2300..0x14_2400]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 480);
}
