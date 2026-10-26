//! XnGine's outdoor ground pass 13E600 against the original
//! (harness/gen_terrain.py).
use daggerfall::machine::Machine;
use daggerfall::render::{reset_spans, HEAD_ROWS, PITCH, WIDTH};
use daggerfall::spans::reciprocals;
use daggerfall::terrain::{self, TerrainHooks};
mod common;
use common::{fill, fnv, hex};

const VERTS: (u32, usize) = (0xC_EAC0, 0x9000);
const SURF: (u32, usize) = (0xD_B320, 0x186C0);
const SBUF: (u32, usize) = (0xF_39E0, 0x232A0);
const LIST: (u32, usize) = (0x11_6C80, 0x400);
const GRID: (u32, usize) = (0x13_7900, 0xC00);
const CORNERS: (u32, usize) = (0x13_8578, 0x6000);
const LIGHTS: (u32, usize) = (0x13_6540, 0x3A0);
const CODE: (u32, usize) = (0x13_E600, 0x1060);
const RINGS: (u32, usize) = (0x15_8EA0, 0x400);
const CLIPG: (u32, usize) = (0x15_8200, 0x14);
const CLIPIMM: (u32, usize) = (0x15_8600, 0x30);
const WALKER: (u32, usize) = (0x15_B9C0, 0xE0);
const FLATQ: (u32, usize) = (0x15_3C44, 0x1008);
const EDGE: (u32, usize) = (0x12_028C, 0x14);
const TOP: (u32, usize) = (0x1FF_0000, 0x10000);
const MAPS: u32 = 0x1D0_0000;
const RECS: u32 = 0x1D3_0000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn glob(m: &Machine) -> Vec<u8> {
    let mut a: Vec<u32> = vec![0xC_28DC, 0xC_28E4, 0xC_EA60, 0xC_EA64, 0xC_EA68, 0x15_B980, 0x15_B984];
    a.extend((0..18).map(|i| 0x13_6E48 + 4 * i));
    a.extend((0..14).map(|i| 0x13_8500 + 4 * i));
    a.iter().flat_map(|a| m.r32(*a).to_le_bytes()).collect()
}

fn digests(m: &Machine) -> String {
    let mut d: Vec<String> = [VERTS, SURF, SBUF, LIST, GRID, CORNERS, LIGHTS, CODE, RINGS, CLIPG, CLIPIMM, WALKER, FLATQ, EDGE, TOP]
        .iter()
        .map(|(a, n)| format!("{:08x}", fnv(&m.mem[*a as usize..*a as usize + n])))
        .collect();
    d.push(format!("{:08x}", fnv(&glob(m))));
    d.join(" ")
}

/// gen_terrain's maps: heights smooth with steps (bit 7 where the fill's
/// byte is under 30h), tiles and rotations the fill.
fn heights(seed: u32, style: &str, base: i32) -> Vec<u8> {
    let mut h = fill((seed ^ 0x4848_4848) as u64, 0x10000);
    for z in 0..256usize {
        for x in 0..256usize {
            let i = z * 256 + x;
            let mut v = match style {
                "flat" => base,
                "hills" => base + (20.0 * (x as f64 / 7.0).sin() + 20.0 * (z as f64 / 5.0).cos()) as i32 + 40,
                "steep" => (base + 37 * ((x ^ z) & 3) as i32) & 0x7F,
                _ => (h[i] & 0x7F) as i32,
            };
            v = v.clamp(0, 0x7F);
            if h[i] < 0x30 {
                v |= 0x80;
            }
            h[i] = v as u8;
        }
    }
    h
}

struct Rec {
    calls: Vec<String>,
    fail: bool,
}

impl TerrainHooks for Rec {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> (u32, bool) {
        common::log(m, &mut self.calls, format!("{file:x} {index:x} ffffffff"));
        let n = self.calls.len();
        let carry = (self.fail && n == 1) || (n > 1 && index & 7 == 7);
        (RECS + 0x20 * (index.wrapping_add(file) & 3), carry)
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    reciprocals(&mut base);
    let text = common::vectors("terrain.txt");
    let mut lines = text.lines();
    lines.next().unwrap();
    let mut m = Machine::new(&img);
    let mut seen = std::collections::HashMap::<String, u32>::new();
    for line in lines {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        put(&mut m, VERTS.0, &fill((seed ^ 0x11) as u64, VERTS.1));
        put(&mut m, SURF.0, &fill((seed ^ 0x77) as u64, SURF.1));
        put(&mut m, SBUF.0, &fill(seed as u64, SBUF.1));
        put(&mut m, LIST.0, &fill((seed ^ 0x44) as u64, LIST.1));
        put(&mut m, GRID.0, &fill((seed ^ 0x22) as u64, GRID.1));
        put(&mut m, CORNERS.0, &fill((seed ^ 0x33) as u64, CORNERS.1));
        put(&mut m, LIGHTS.0, &fill((seed ^ 0x3535_3535) as u64, LIGHTS.1));
        put(&mut m, RINGS.0, &fill((seed ^ 0x98) as u64, RINGS.1));
        put(&mut m, CLIPG.0, &fill((seed ^ 0x55) as u64, CLIPG.1));
        put(&mut m, FLATQ.0, &fill((seed ^ 0x66) as u64, FLATQ.1));
        put(&mut m, EDGE.0, &fill((seed ^ 0x12) as u64, EDGE.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        let maps: Vec<&str> = p[1].split(' ').collect();
        put(&mut m, MAPS, &heights(seed, maps[0], hex(maps[1]) as i32));
        put(&mut m, MAPS + 0x10000, &fill((seed ^ 0x5454_5454) as u64, 0x10000));
        put(&mut m, MAPS + 0x20000, &fill((seed ^ 0x5252_5252) as u64, 0x10000));
        m.w32(HEAD_ROWS, 200);
        m.w32(WIDTH, 0x140);
        m.w32(PITCH, 0x140);
        reset_spans(&mut m);
        let mut fail = false;
        for w in p[2].split(' ') {
            let (a, v) = w.split_once('=').unwrap();
            let (a, v) = (hex(a), hex(v));
            if a == 0 {
                // the levels: i x step plus the fill's byte & jitter, less 8
                let (step, jitter) = (v & 0xFFFF, v >> 16);
                let j = fill((seed ^ 0x4C4C_4C4C) as u64, 128);
                for i in 0..128u32 {
                    let d = if jitter != 0 { (j[i as usize] as u32 & jitter).wrapping_sub(8) } else { 0 };
                    m.w32(0xC_29B8 + 4 * i, i.wrapping_mul(step).wrapping_add(d));
                }
            } else if a == 1 {
                fail = v != 0;
            } else {
                m.w32(a, v);
            }
        }
        let mut h = Rec { calls: Vec::new(), fail };
        let res = common::run(&mut m, |m| terrain::pass(m, &mut h)).map(|_| if fail { "ok:carry" } else { "ok" });
        let out = p[3];
        let ctx = format!("case {case}: {}", &line[..line.len().min(200)]);
        match out {
            "hang" => {
                assert_eq!(res, None, "{ctx}");
                *seen.entry("hang".into()).or_default() += 1;
                continue;
            }
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
            }
            _ => assert_eq!(res, Some(out), "{ctx}"),
        }
        let log = h.calls.join(" ; ");
        assert_eq!(format!("{} {:08x}", h.calls.len(), fnv(log.as_bytes())), p[4], "calls, {ctx}");
        assert_eq!(digests(&m), p[5], "state, {ctx}");
        *seen.entry(out.into()).or_default() += 1;
    }
    eprintln!("{seen:?}");
}
