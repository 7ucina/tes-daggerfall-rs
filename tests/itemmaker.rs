//! The item maker's frame 56004 against the original
//! (harness/gen_itemmaker.py): ITEM00I0.IMG shaded on, the category's tab,
//! the gold, the item's name, cost and points and the chosen
//! enchantments' lists drawn with the game's fonts; the pick list run for
//! real (392AD, clickscreen.rs), escape and the buttons; the whole screen, DGROUP, the colours,
//! the scan codes, the heap, the mouse and the font's state compared.
use daggerfall::item::ItemHooks;
use daggerfall::itemmaker::{self, MakerHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const BACK: u32 = 0x1E1_0000;
const TABS: u32 = 0x1E2_0000;
const SPELLS: u32 = 0x1E2_8000;
const SHADE: u32 = 0x1E3_0000;
const FONTBASE: u32 = 0x1E4_0000;
/// The pick list's picture (PICK00I0.IMG, loaded already) and strings.
const PICK: u32 = 0x1EA_0000;
const PTEXTS: u32 = 0x1EB_0000;
const PLAYER: u32 = 0x1E6_0000;
const POBJ: u32 = 0x1E6_1000;
const ITEM: u32 = 0x1E6_2000;
const BOOK: u32 = 0x1E6_3000;
const WORK: u32 = 0x1E7_0000;
const KEYS: u32 = 0x14_2308;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn cstr(m: &Machine, at: u32) -> String {
    let mut s = String::new();
    for i in 0..0x20 {
        let c = m.r8(at + i);
        if c == 0 {
            break;
        }
        s.push((c as char).to_ascii_uppercase());
    }
    s
}

struct Rec {
    calls: Vec<String>,
}

/// The pick list's opening (7D24F): its picture is loaded already, so it
/// reaches nothing by address.
struct Opening;

impl daggerfall::building::BuildingHooks for Opening {
    fn call(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        panic!("7D24F reached {addr:x}");
    }
}

impl ItemHooks for Rec {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        let v = spell.wrapping_mul(0x9E37_79B1) >> 22;
        common::log(m, &mut self.calls, format!("3a0c0 {spell:x} {caster:x}={v:x}"));
        v
    }
}

impl MakerHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            itemmaker::SPIN_PICKED | itemmaker::SPIN_CANCEL | itemmaker::SPIN_CLOSE => {
                common::log(m, &mut self.calls, format!("spin {addr:x}"));
                m.w8(KEYS + 1, 0);
                0
            }
            0x6_CB53 => {
                let name = cstr(m, args[0]);
                let v = match name.as_str() {
                    "ITEM00I0.IMG" => BACK,
                    "ITEM01I0.IMG" => TABS,
                    _ => SPELLS,
                };
                common::log(m, &mut self.calls, format!("6cb53 {name} {v:x}"));
                v
            }
            0x12_B136 => {
                common::log(m, &mut self.calls, "12b136".into());
                m.w8(0x12_AC00, 0);
                0
            }
            _ => {
                let mut s = format!("{addr:x}");
                for a in args {
                    s += &format!(" {a:x}");
                }
                common::log(m, &mut self.calls, s);
                0
            }
        }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let background = std::fs::read(dir.join("ITEM00I0.IMG")).unwrap();
    let tabs = std::fs::read(dir.join("ITEM01I0.IMG")).unwrap();
    let pick_pic = std::fs::read(dir.join("PICK00I0.IMG")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("itemmaker.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed) = (a[0], a[1] as u64);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, 0x19_0484, &[0; 0x100]);
        put(&mut m, BACK, &background);
        put(&mut m, TABS, &tabs);
        put(&mut m, SHADE, &common::fill(seed ^ 2, 0x2000));
        put(&mut m, BOOK, &common::fill(seed ^ 3, 0x80 * 0x59));
        put(&mut m, WORK, &common::fill(seed ^ 4, 0x10000));
        put(&mut m, PLAYER, &common::fill(seed ^ 5, 0x200));
        put(&mut m, POBJ, &[0; 0x100]);
        put(&mut m, ITEM, &common::fill(seed ^ 6, 0x100));
        put(&mut m, PICK, &pick_pic);
        put(&mut m, PICK + pick_pic.len() as u32, &vec![0; 0x1_0000 - pick_pic.len()]);
        put(&mut m, PTEXTS, &[0; 0x1000]);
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
        let mut h = Rec { calls: Vec::new() };
        for wr in f[1].split(' ') {
            if let Some(kind) = wr.strip_prefix("open:") {
                // the maker opened first (55E35 with a kind), its calls not
                // logged
                common::run(&mut m, |m| Some(itemmaker::open(m, &mut h, hex(kind))));
                h.calls.clear();
                continue;
            }
            if let Some(t) = wr.strip_prefix("popup:") {
                // the pick list opened (7D24F)
                let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
                put(&mut m, PTEXTS, &b);
                let _ = common::run(&mut m, |m| {
                    daggerfall::clickscreen::open(m, &mut Opening, PTEXTS);
                    Some(())
                });
                continue;
            }
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let got = common::run(&mut m, |m| itemmaker::frame(m, &mut h));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[3], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}");
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_AC00..0x12_AC10]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 440);
}
