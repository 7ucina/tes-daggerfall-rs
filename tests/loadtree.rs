//! SAVETREE.DAT round trip against the original (harness/gen_loadtree.py):
//! a world saved by the port's save_trees, read back by its load_trees.
use daggerfall::factiontxt::FactionLoadHooks;
use daggerfall::machine::Machine;
use daggerfall::object::create_child;
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

const COPYBUF: u32 = 0x32_0000;
const RECBUF: u32 = 0x32_9000;
const ARRAY: u32 = 0x32_A000;
const DIR: u32 = 0x3D_0000 - 0x440;
const QPARENT: u32 = 0x32_C000;
const WORK: u32 = 0x33_0000;

struct Rec(Vec<String>);

impl FactionLoadHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("E {text:x}"));
    }
}

impl TreeLoadHooks for Rec {
    fn place_player(&mut self, _: &mut Machine, x: u32, z: u32) {
        self.0.push(format!("P {x:x} {z:x}"));
    }
    fn load_area(&mut self, _: &mut Machine, region: u32, outdoors: u32, location: u32) -> Option<()> {
        self.0.push(format!("R {region:x} {outdoors:x} {location:x} 0"));
        Some(())
    }
    fn area_call(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        unreachable!("gen_loadtree stubs 876AD whole ({addr:x})")
    }
    fn reset_camera(&mut self, _: &mut Machine) {
        self.0.push("C".into());
    }
}

/// The save side's error box: silent (not compared).
struct Save;

impl SaveHooks for Save {
    fn error(&mut self, _: &mut Machine, _: u32) {}
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Snap {
    image: Vec<u8>,
    top: u32,
    arena: Vec<u8>,
}

fn restore(m: &mut Machine, s: &Snap) {
    m.mem[0x1_0000..0x1B_6000].copy_from_slice(&s.image);
    if m.dpmi_top > s.top {
        m.mem[s.top as usize..m.dpmi_top as usize].fill(0);
    }
    m.dpmi_top = s.top;
    m.mem[0x100_0000..s.top as usize].copy_from_slice(&s.arena);
}

fn set_area_records(m: &mut Machine, cnt: u32) {
    put(m, RECBUF, &[0; 0x40]);
    m.w16(RECBUF + 0x29, cnt as u16);
    m.w32(RECBUF + 0x2B, ARRAY);
    m.w32(0x19_5BDC, RECBUF);
    m.w32(0x19_5C44, COPYBUF);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    daggerfall::object::init(&mut m).unwrap();
    let snap = Snap {
        image: m.mem[0x1_0000..0x1B_6000].to_vec(),
        top: m.dpmi_top,
        arena: m.mem[0x100_0000..m.dpmi_top as usize].to_vec(),
    };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for);
    let (mut cases, mut fresh, mut faults) = (0, 0, 0);
    for line in common::vectors("loadtree.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(a[1]) as u64;
        restore(&mut m, &snap);
        m.dos = daggerfall::dos::Dos::new(root.clone());
        put(&mut m, SAVE_DIR, b"save2\\\0");
        let roots = [m.r32(0x19_5AC4), m.r32(0x19_59A8)];
        let area = create_child(&mut m, roots[0], 0, 0x20).unwrap();
        m.w8(area, 4);
        put(&mut m, area + 0x47, &fill(seed * 1000 + 999, 0x20));
        m.w32(0x19_5AA4, area);
        let mut objs: Vec<u32> = Vec::new();
        let mut desc: Vec<Vec<&str>> = Vec::new();
        if p[1] != "-" {
            for (i, o) in p[1].split(" ; ").enumerate() {
                let f: Vec<&str> = o.split(' ').collect();
                // the parent's index in hex, -1 for a root
                let parent = if f[1].starts_with('-') { -1 } else { hex(f[1]) as i32 };
                let rt = hex(f[0]) as usize;
                let (size, kind, f1b) = (hex(f[2]), hex(f[3]) as u8, hex(f[4]) as u16);
                let at = if parent < 0 { roots[rt] } else { objs[parent as usize] };
                let o = create_child(&mut m, at, 0, size).unwrap();
                put(&mut m, o + 0x47, &fill(seed * 1000 + i as u64, size as usize));
                m.w8(o, kind);
                m.w8(o + 0x26, 0);
                m.w16(o + 0x15, 0);
                m.w16(o + 0x1B, f1b);
                m.w32(o + 0x33, 0);
                if kind == 9 {
                    m.w32(o + 0x2F, 0);
                }
                if matches!(kind, 3 | 0x12 | 0x2C) {
                    for s in 0..0x1B {
                        m.w32(o + 0x47 + 0x16F + 4 * s, 0);
                    }
                    m.w32(o + 0xB7, 0);
                }
                objs.push(o);
                desc.push(f);
            }
        }
        let g: Vec<u32> = p[2].split(' ').map(hex).collect();
        m.w32(0x18_7B38, g[0]);
        m.w16(roots[0] + 0x1B, g[4] as u16);
        m.w8(0x17_89FA, g[2] as u8);
        set_area_records(&mut m, g[3]);
        put(&mut m, ARRAY, &fill(seed * 1000 + 901, 0x1A * g[3] as usize));
        put(&mut m, COPYBUF, &[0; 0x400]);
        // no running quest; the links over the world's objects
        put(&mut m, QPARENT, &[0; 0x100]);
        m.w32(0x19_5A00, QPARENT);
        m.w32(0x14_7954, WORK);
        put(&mut m, WORK, &[0; 0x8000]);
        let l: Vec<&str> = p[5].split(' ').collect();
        let nl = hex(l[0]);
        put(&mut m, 0x19_9D78, &fill(seed * 1000 + 902, nl as usize * 0x27));
        if l[1] != "-" {
            for (j, t) in l[1].split(',').enumerate() {
                let o = if t.starts_with('-') { 0 } else { objs[t.parse::<usize>().unwrap()] };
                m.w32(0x19_9D78 + 0x27 * j as u32 + 0x23, o);
            }
        }
        let active: Vec<u32> = if l[2] == "-" { vec![] } else { l[2].split(',').map(|a| a.parse().unwrap()).collect() };
        for (j, a) in active.iter().enumerate() {
            m.w32(0x1A_3978 + 4 * j as u32, 0x19_9D78 + 0x27 * a);
        }
        m.w32(0x1A_3A78, nl);
        m.w32(0x1A_3A7C, active.len() as u32);
        let _ = save_trees(&mut m, &mut Save);
        if a[2] == "fresh" {
            fresh += 1;
            restore(&mut m, &snap);
            set_area_records(&mut m, g[3]);
        } else {
            for (i, f) in desc.iter().enumerate() {
                let o = objs[i];
                m.w32(o + 0x33, 0x1111_1111); // stale partner: the merge copies over it
                if f.len() > 5 {
                    m.w16(o + 0x1B, m.r16(o + 0x1B) ^ 1);
                }
            }
        }
        put(&mut m, ARRAY, &[0; 0x1A * 4]);
        m.w8(0x19_6268, g[5] as u8);
        put(&mut m, DIR, b"save2\\\0");
        let mut h = Rec(Vec::new());
        let res = load_trees(&mut m, &mut h, DIR);
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "fault" {
            faults += 1;
            assert_eq!((res, m.exit_code), (None, None), "case {}", a[0]);
        } else {
            if r[0] == "exit" {
                // the fatal error box ended the game: the state is where it stopped
                assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {}", a[0]);
            } else {
                assert_eq!(res, Some(()), "case {}", a[0]);
            }
            assert_eq!(h.0.join(" ; "), r[1], "case {}", a[0]);
            let got = format!(
                "{:08x} {:08x} {:08x}",
                fnv(&m.mem[COPYBUF as usize..COPYBUF as usize + 0x400]),
                fnv(&m.mem[0x17_0000..0x1B_4000]),
                fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
            );
            assert_eq!(got, p[4], "case {} ({})", a[0], a[2]);
        }
        cases += 1;
    }
    assert!(fresh > 0 && fresh < cases);
    let _ = faults;
    assert_eq!(cases, 300);
}
