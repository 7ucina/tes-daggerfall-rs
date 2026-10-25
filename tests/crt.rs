//! The C runtime's clock and write side, and the memory checker's report,
//! against the original (harness/gen_crt.py).
use daggerfall::crt::{self, Tm};
use daggerfall::printf;
use daggerfall::stdio;
mod common;
use common::{fnv, hex};

const T: u32 = 0x30_0000;
const TM: u32 = 0x30_0100;
const NAME: u32 = 0x30_3000;

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let (image, stack, top) = (m.mem[0x1_0000..0x1B_6000].to_vec(), m.mem[0x3E_0000..0x40_0000].to_vec(), m.dpmi_top);
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    // the digested buffer T (the tm struct at +100h): back to the session's
    // bytes each case, or an earlier case's time stays there (gen_crt)
    let t0 = m.mem[T as usize..T as usize + 0x200].to_vec();
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("crt.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        // dos.Snapshot's restore, and low memory cleared
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        m.mem[0x3E_0000..0x40_0000].copy_from_slice(&stack);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.mem[0..0x1_0000].fill(0);
        m.mem[T as usize..T as usize + 0x200].copy_from_slice(&t0);
        m.dos = dos.clone();
        m.exit_code = None;
        let clk: Vec<u16> = p[1].split(' ').map(|s| hex(s) as u16).collect();
        m.dos.clock.copy_from_slice(&clk);
        if !p[2].is_empty() {
            for w in p[2].split(',') {
                let (a, b) = w.split_once(':').unwrap();
                let a = hex(a);
                for (i, k) in (0..b.len()).step_by(2).enumerate() {
                    m.w8(a + i as u32, u8::from_str_radix(&b[k..k + 2], 16).unwrap());
                }
            }
        }
        let ops: Vec<Vec<u32>> = if p[3] == "-" { vec![] } else { p[3].split(';').map(|o| o.split(' ').skip(1).filter(|s| !s.is_empty()).map(hex).collect()).collect() };
        let names: Vec<&str> = if p[3] == "-" { vec![] } else { p[3].split(';').map(|o| o.split(' ').next().unwrap()).collect() };
        let va = |m: &mut daggerfall::machine::Machine, vals: &[u32]| {
            for (i, &v) in vals.iter().enumerate() {
                m.w32(0x3E_F800 + 4 * i as u32, v);
            }
            0x3E_F800
        };
        let mut res: Vec<Option<u32>> = vec![];
        match head[0] {
            "time" => res.push(crt::time(&mut m, T)),
            "mktime" => {
                let mut tm = Tm::load(&m, TM);
                let r = crt::mktime(&m, &mut tm);
                tm.store(&mut m, TM);
                res.push(r);
            }
            "ctime" => res.push(crt::ctime(&mut m, T)),
            "report" => {
                for o in &ops {
                    let a = va(&mut m, &o[2..]);
                    res.push(printf::sprintf(&mut m, o[0], o[1], a));
                }
            }
            _ => {
                let mut fp = 0;
                for (o, &name) in ops.iter().zip(&names) {
                    let r = match name {
                        "o" => {
                            fp = stdio::fopen(&mut m, NAME, NAME + 0x10).unwrap_or(0);
                            Some(fp)
                        }
                        "or" => {
                            fp = stdio::fopen(&mut m, NAME + 0x20, NAME + 0x28).unwrap_or(0);
                            Some(fp)
                        }
                        "so" => {
                            fp = stdio::STDOUT;
                            continue;
                        }
                        _ if fp == 0 => Some(0),
                        "g" => stdio::fgetc(&mut m, fp),
                        "c" => Some(stdio::fputc(&mut m, o[0], fp)),
                        "p" => Some(stdio::fputs(&mut m, o[0], fp)),
                        "f" => {
                            let a = va(&mut m, &o[1..]);
                            stdio::vfprintf(&mut m, fp, o[0], a)
                        }
                        "P" => {
                            let a = va(&mut m, &o[1..]);
                            stdio::printf(&mut m, o[0], a)
                        }
                        "F" => stdio::fflush(&mut m, fp),
                        "C" if fp == stdio::STDOUT => stdio::fflush(&mut m, fp),
                        "C" => {
                            let r = stdio::fclose(&mut m, fp);
                            fp = 0;
                            r
                        }
                        o => panic!("{o}"),
                    };
                    res.push(r);
                }
            }
        }
        let got = if res.iter().any(|r| r.is_none()) {
            // the vectors know no fatal box here: a port exit must not pass as a fault
            if m.exit_code.is_some() { "exit" } else { "fault" }.to_string()
        } else {
            res.iter().map(|r| format!("{:x}", r.unwrap())).collect::<Vec<_>>().join(",")
        };
        *seen.entry(head[0]).or_insert(0) += 1;
        assert_eq!(got, p[4], "result: {} {}", head[0], head[1]);
        let mut files: Vec<String> = m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v))).collect();
        files.sort();
        let digs = format!(
            "{:08x} {:08x} {:08x} {:08x} {}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0..0x1000]),
            fnv(&m.mem[T as usize..T as usize + 0x200]),
            if files.is_empty() { "-".to_string() } else { files.join(" ") }
        );
        assert_eq!(digs, p[5], "digests: {} {}", head[0], head[1]);
    }
    eprintln!("{seen:?}");
    assert!(seen.len() == 5, "{seen:?}");
}
