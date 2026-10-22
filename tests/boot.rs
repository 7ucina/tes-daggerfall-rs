//! The C runtime start-up against the original (harness/gen_boot.py).
use daggerfall::boot::boot;
mod common;
use common::hex;

const DGROUP: u32 = 0x17_0000;
const STACK: u32 = 0x1B_4000;

/// Python's unicode_escape, as far as the vectors use it.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                other => panic!("escape {other:?}"),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/boot.txt").lines() {
        let p: Vec<&str> = line.split(" # ").collect();
        let args = unescape(p[0]);
        let env = unescape(p[1]);
        let args: Vec<&str> = if args.is_empty() { vec![] } else { args.split('|').collect() };
        let env: Vec<&str> = env.split('~').collect();
        let b = boot(&img, &args, &env).unwrap();
        let m = &b.m;
        let r: Vec<&str> = p[2].split(' ').collect();
        assert_eq!((b.argc, b.argv, m.r16(0x9_E189) as u32), (hex(r[0]), hex(r[1]), hex(r[2])), "{line:.80}");
        let a: Vec<&str> = p[3].split(' ').collect();
        assert_eq!(m.dpmi_top, hex(a[0]), "arena top: {line:.80}");
        let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", common::fnv(arena)), a[1], "arena: {line:.80}");
        for (i, want) in p[4].split(' ').enumerate() {
            let at = (DGROUP + 0x1000 * i as u32) as usize;
            assert_eq!(format!("{:08x}", common::fnv(&m.mem[at..at + 0x1000])), want, "page {:x}: {line:.80}", at);
        }
        assert_eq!(p[4].split(' ').count() as u32, (STACK - DGROUP) / 0x1000);
        cases += 1;
    }
    assert_eq!(cases, 218);
}
