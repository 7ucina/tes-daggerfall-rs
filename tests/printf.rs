//! sprintf against the original (harness/gen_printf.py).
use daggerfall::printf::sprintf;
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const FMT: u32 = 0x31_0000;
const STRS: u32 = 0x32_0000;
const NAREA: u32 = 0x33_0000;
const VA: u32 = 0x34_0000;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut daggerfall::machine::Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = daggerfall::machine::Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    let mut cases = 0;
    for line in common::vectors("printf.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        // the format and string areas start clear (gen_printf.run)
        put(&mut m, FMT, &[0; 0x2_0000]);
        put(&mut m, FMT, &[unhex(p[1]), vec![0]].concat());
        // as many strings as the arguments name (one empty string and
        // none both write an empty field)
        let count = p[2].split(' ').filter_map(|a| a.strip_prefix('s')).map(|i| i.parse::<usize>().unwrap() + 1).max();
        let mut addrs = Vec::new();
        let mut at = STRS;
        for s in p[3].split(';').take(count.unwrap_or(0)) {
            let b = unhex(s);
            addrs.push(at);
            put(&mut m, at, &[b.clone(), vec![0]].concat());
            at += b.len() as u32 + 1;
        }
        let args: Vec<u32> = p[2]
            .split(' ')
            .filter(|a| !a.is_empty())
            .map(|a| if let Some(i) = a.strip_prefix('s') { addrs[i.parse::<usize>().unwrap()] } else { hex(a) })
            .collect();
        for (i, a) in args.iter().enumerate() {
            m.w32(VA + 4 * i as u32, *a);
        }
        put(&mut m, BUF, &[0; 0x400]);
        put(&mut m, NAREA, &[0xAA; 64]);
        let got = sprintf(&mut m, BUF, FMT, VA).expect("no float in the vectors");
        let fmt = String::from_utf8_lossy(&unhex(p[1])).into_owned();
        assert_eq!(got, hex(p[4]), "length: {fmt:?} case {}", p[0]);
        let out = &m.mem[BUF as usize..(BUF + got + 1) as usize];
        assert_eq!(
            String::from_utf8_lossy(out),
            String::from_utf8_lossy(&unhex(p[5])),
            "{fmt:?} case {}",
            p[0]
        );
        let narea = &m.mem[NAREA as usize..NAREA as usize + 64];
        assert_eq!(format!("{:08x}", common::fnv(narea)), p[6], "%n: {fmt:?} case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 7620);
}
