//! The message box 3DCF4 against the original (harness/gen_msgbox.py): a
//! TEXT.RSC-style record laid out in SPOP/MPOP's tiles with the game's
//! fonts, drawn into its own block; the screen, DGROUP, the box's block
//! and the heap compared.
use daggerfall::machine::Machine;
use daggerfall::msgbox::{self, BoxHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const SPOP: u32 = 0x1E3_0000;
const MPOP: u32 = 0x1E4_0000;
const REC: u32 = 0x1E5_0000;
const OUT: u32 = 0x1E5_F000;
const REGIONS: [(u32, usize); 2] = [(SCREEN, 64000), (OUT, 4)];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
}

impl BoxHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x3_F71B => common::log(m, &mut self.calls, format!("3f71b {:x}", args[0])),
            0x5_F50B => common::log(m, &mut self.calls, "5f50b".into()),
            _ => panic!("unexpected call {addr:x}"),
        }
        0
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let spop = std::fs::read(dir.join("SPOP.RCI")).unwrap();
    let mpop = std::fs::read(dir.join("MPOP.RCI")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("msgbox.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, at, out, style) = (a[0], a[1] as u64, a[2], a[3], a[4]);
        for (i, &(r, size)) in REGIONS.iter().enumerate() {
            put(&mut m, r, &common::fill(seed ^ (i as u64 + 1), size));
        }
        // the faults' top of memory, which the per-case restore leaves
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        daggerfall::screen::font_reset(&mut m);
        for (i, font) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, font);
            m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
        }
        put(&mut m, SPOP, &spop);
        put(&mut m, MPOP, &mpop);
        let mut styled = false;
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            // the style is made current (3F630) after the size table's
            // writes, before the screen's pointer
            if wa == 0x14_3550 && !styled {
                msgbox::style(&mut m, style);
                styled = true;
            }
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let rec: Vec<u8> = (0..f[2].len() / 2).map(|i| u8::from_str_radix(&f[2][2 * i..2 * i + 2], 16).unwrap()).collect();
        put(&mut m, REC, &[0; 0x1000]);
        put(&mut m, at, &rec);
        let mut h = Rec { calls: Vec::new() };
        let got = common::run(&mut m, |m| msgbox::layout(m, &mut h, at, out));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[4], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[3], "calls, case {n}");
        let mut dig: Vec<String> = REGIONS.iter().map(|&(r, size)| format!("{:08x}", fnv(&m.mem[r as usize..r as usize + size]))).collect();
        dig.push(format!("{:08x}", fnv(&m.mem[0x17_0000..0x1B_0000])));
        dig.push(format!("{:08x}", fnv(&m.mem[0x12_B500..0x12_B510])));
        let blk = if out == OUT { m.r32(OUT) } else { 0 };
        let size = (m.r16(msgbox::BOX_W) as i16 as i64) * (m.r16(msgbox::BOX_H) as i16 as i64);
        if result == "ok" && blk >= 0x10_0000 && size > 0 && size <= 64000 && blk as i64 + size <= 0x200_0000 {
            dig.push(format!("{:08x}", fnv(&m.mem[blk as usize..blk as usize + size as usize])));
        } else {
            dig.push("00000000".into());
        }
        dig.push(format!("{:08x}", fnv(&m.mem[0x100_0000..m.dpmi_top as usize])));
        let want: Vec<&str> = f[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(g, w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 690);
}
