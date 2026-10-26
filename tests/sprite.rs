//! XnGine's picture drawing against the original (harness/gen_sprite.py):
//! the scaled sprite C0700 (compiled rows), the mirrored run-length frame
//! CDB7A, the block copy CE31C and the fit 7D19B - the screen's region,
//! the source, the work buffer, the code buffer, C0700's state and its
//! patched immediates after each call. Fault and bound lines compared like
//! the others; garbage lines (a skip that doesn't fit its je's byte, a
//! division the handler resumes mid-instruction) on the result only. The
//! last 160 lines are aimed: C0700's quotients at 7FFFh / -8000h, CDB7A's
//! literal ending on the screen's first byte and its height-0 frames,
//! 7D19B's negative sides.
mod common;
use common::{fill, fnv, hex};
use daggerfall::image::{self, Sprite};
use daggerfall::machine::Machine;
use daggerfall::screen;

const SCR: u32 = 0x1E0_0000;
const SRC: u32 = 0x1C0_0000;
const WORK: u32 = 0x1B0_0000;
const CODE: u32 = 0x1A0_0000;
const SHADE: u32 = 0x19F_0000;
const FITW: u32 = 0x19E_0000;
const FITH: u32 = 0x19E_0002;
const MARGIN: u32 = 0x400;
const SCRN: usize = 320 * 200 + 0x24000;
const SRCN: usize = 0x60000;
const WORKN: usize = 0x40000;
const CODEN: usize = 0x40000;
const STATE: (u32, usize) = (0xC_0600, 0x20);
const PATCHES: (u32, usize) = (0xC_08A8, 0x18);
const CASTING: [&str; 5] = ["FIRE00C6.CIF", "FRST00C6.CIF", "MJIC00C6.CIF", "POIS00C6.CIF", "SHOK00C6.CIF"];

/// gen_image.Stream's twin: choices drawn from fill(seed).
struct Stream {
    buf: Vec<u8>,
    pos: usize,
}

impl Stream {
    fn new(seed: u64) -> Stream {
        Stream { buf: fill(seed, 1 << 20), pos: 0 }
    }
    fn b(&mut self) -> u32 {
        let v = self.buf[self.pos];
        self.pos += 1;
        v as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        let hi = self.b();
        ((hi << 8) | self.b()) % n
    }
}

fn coded_row(s: &mut Stream, width: u32, good: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut left = width as i32;
    while left > 0 {
        let n = (left as u32).min(1 + s.below(39));
        if s.b() < 128 {
            let (k, v) = (s.b() % 3, s.b());
            out.extend_from_slice(&(-(n as i16)).to_le_bytes());
            out.push([0, 0xFF, v][k as usize] as u8);
        } else {
            out.extend_from_slice(&(n as i16).to_le_bytes());
            for _ in 0..n {
                out.push(s.b() as u8);
            }
        }
        left -= n as i32;
    }
    if !good {
        out.extend_from_slice(&((1 + s.below(7)) as i16).to_le_bytes());
        out.extend_from_slice(&[0; 8]);
    }
    let total = if good { width } else { width + 1 + s.below(8) };
    let mut r = (total as u16).to_le_bytes().to_vec();
    r.extend(out);
    r
}

fn picture_data(sw: u32, sh: u32, coded: bool, seed: u64) -> Vec<u8> {
    if !coded {
        return fill(seed, SRCN).into_iter().map(|b| if b >= 0x30 { b } else if b < 0x18 { 0 } else { 0xFF }).collect();
    }
    let mut s = Stream::new(seed);
    let (mut table, mut body) = (Vec::new(), Vec::new());
    let start = 0x1C + 4 * sh + s.below(16);
    for _ in 0..sh {
        let at = start + body.len() as u32;
        if s.b() < 154 {
            let good = s.b() != 0;
            body.extend(coded_row(&mut s, sw, good));
            table.push(at | 0x8000_0000);
        } else {
            for _ in 0..sw {
                body.push(s.b() as u8);
            }
            table.push(at);
        }
    }
    let mut data: Vec<u8> = table.iter().flat_map(|t| t.to_le_bytes()).collect();
    data.resize((start - 0x1C) as usize, 0);
    data.extend(body);
    let pad = SRCN - data.len();
    data.extend(fill(seed ^ 0x77, pad));
    data
}

fn mirror_cif(frames: u32, seed: u64) -> Vec<u8> {
    let mut s = Stream::new(seed);
    let mut out = Vec::new();
    for _ in 0..frames {
        let (x, y) = (s.below(160), s.below(190));
        let k = s.b() % 3;
        let w = if k == 2 { 1 + s.below(79) } else { [1, 2][k as usize] };
        let h = if s.b() % 2 == 0 { 1 } else { 1 + s.below(59) };
        let mut data = Vec::new();
        for _ in 0..h {
            let mut left = w;
            while left > 0 {
                let n = left.min(1 + s.below(127));
                if s.b() < 128 {
                    let v = s.b();
                    data.push((0x80 | (n - 1)) as u8);
                    data.push(if v < 64 { 0 } else { v as u8 });
                } else {
                    data.push((n - 1) as u8);
                    for _ in 0..n {
                        let v = s.b();
                        data.push(if v < 64 { 0 } else { v as u8 });
                    }
                }
                left -= n;
            }
            if s.b() < 3 {
                data.push(s.b() as u8);
            }
        }
        for v in [x, y, w, h, 0, data.len() as u32] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        out.extend(data);
    }
    out
}

/// The aimed frame (gen_sprite.py aimed_cif): one frame at x, row 0, `w`
/// wide; per row (4 when `h` is 0) a literal of 80h + i or a run of
/// `kind >> 1`.
fn aimed_cif(x: u32, w: u32, h: u32, kind: u32) -> Vec<u8> {
    let mut data = Vec::new();
    for row in 0..if h == 0 { 4 } else { h } {
        if kind & 1 != 0 {
            data.extend([(0x80 | (w - 1)) as u8, (kind >> 1) as u8]);
        } else {
            data.push((w - 1) as u8);
            data.extend((0..w).map(|i| (0x80 + ((i + row) & 0x7F)) as u8));
        }
    }
    let mut out = Vec::new();
    for v in [x, 0, w, h, 0, data.len() as u32] {
        out.extend_from_slice(&(v as u16).to_le_bytes());
    }
    out.extend(data);
    out
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn get(m: &Machine, at: u32, n: usize) -> &[u8] {
    &m.mem[at as usize..at as usize + n]
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let cifs: Vec<Vec<u8>> = CASTING.iter().map(|n| std::fs::read(dir.join(n)).unwrap()).collect();
    let state0 = get(&m, STATE.0, STATE.1).to_vec();
    let patches0 = get(&m, PATCHES.0, PATCHES.1).to_vec();
    let mut cases = 0;
    for line in common::vectors("sprite.txt").lines() {
        common::leak_case(&mut m);
        put(&mut m, STATE.0, &state0.clone());
        put(&mut m, PATCHES.0, &patches0.clone());
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let op = a[0];
        let seed = hex(a[1]) as u64;
        let v: Vec<u32> = a[2..].iter().map(|s| hex(s)).collect();
        let c: Vec<u32> = f[1].split(' ').map(hex).collect();
        put(&mut m, SCR - MARGIN, &fill(seed, SCRN + 2 * MARGIN as usize));
        for i in 0..400 {
            m.w32(screen::ROWS + 4 * i, 320 * i);
        }
        for (i, &x) in c.iter().enumerate() {
            m.w32(screen::CLIP + 4 * i as u32, x);
        }
        m.w32(screen::PITCH, 320);
        m.w32(screen::SCREEN, SCR);
        m.w32(image::CODE, CODE);
        m.w32(image::WORK, WORK);
        m.w32(image::SHADE, SHADE);
        put(&mut m, WORK, &fill(seed ^ 0x1111, WORKN));
        put(&mut m, CODE, &fill(seed ^ 0x2222, CODEN));
        put(&mut m, SHADE, &fill(seed ^ 0x3333, 0x100));
        put(&mut m, FITW, &fill(seed ^ 0x4444, 4));
        // fit leaves the picture alone: wiped, not an earlier case's
        put(&mut m, SRC, &vec![0; SRCN]);
        let got: Option<Sprite> = match op {
            "sprite" => {
                let (sw, sh, flags) = (v[4], v[5], v[6]);
                let coded = flags & 8 != 0 && sh > 0 && sw > 0;
                put(&mut m, SRC, &picture_data(sw, sh, coded, seed ^ 0x5A5A));
                image::sprite(&mut m, v[0], v[1], v[2], v[3], sw, sh, flags, SRC)
            }
            "mirror" => {
                let mut data = match v[2] {
                    0xFF => mirror_cif(v[3], seed ^ 0x6B6B),
                    0xFE => {
                        if v[6] == 0 {
                            // the stream runs on past the picture and the copy up to
                            // the top of memory: the gaps filled (no restore reaches)
                            let (lo, hi) = (SRC + SRCN as u32, SCR - MARGIN);
                            put(&mut m, lo, &fill(seed ^ 0x88, (hi - lo) as usize));
                            let lo = SCR + SCRN as u32 + MARGIN;
                            put(&mut m, lo, &fill(seed ^ 0x89, (0x200_0000 - lo) as usize));
                        }
                        aimed_cif(v[4], v[5], v[6], v[7])
                    }
                    k => cifs[k as usize].clone(),
                };
                let pad = SRCN - data.len();
                data.extend(fill(seed ^ 0x77, pad));
                put(&mut m, SRC, &data);
                image::cif_mirror(&mut m, SRC, v[0], v[1]).map(|_| Sprite::Done)
            }
            "block" => {
                put(&mut m, SRC, &fill(seed ^ 0x99, SRCN));
                image::copy_block(&mut m, SRC, SCR + v[3], v[0], v[1], v[2]).map(|_| Sprite::Done)
            }
            "fit" => {
                m.w16(FITW, v[0] as u16);
                m.w16(FITH, v[1] as u16);
                image::fit(&mut m, FITW, FITH, v[2], v[3]);
                Some(Sprite::Done)
            }
            _ => panic!("{op}"),
        };
        match f[2] {
            "ok" => assert_eq!(got, Some(Sprite::Done), "{line}"),
            "fault" => assert!(got.is_none() && m.latched(), "fault expected: {line}"),
            "bound" => assert!(got.is_none() && m.bounded(), "bound expected: {line}"),
            "garbage" => {
                assert!(got == Some(Sprite::Garbage) || (got.is_none() && !m.latched()), "garbage expected: {line}");
                cases += 1;
                continue;
            }
            r => panic!("{r}"),
        }
        let d = format!(
            "{:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
            fnv(get(&m, SCR - MARGIN, SCRN + 2 * MARGIN as usize)),
            fnv(get(&m, SRC, SRCN)),
            fnv(get(&m, WORK, WORKN)),
            fnv(get(&m, CODE, CODEN)),
            fnv(get(&m, STATE.0, STATE.1)),
            fnv(get(&m, PATCHES.0, PATCHES.1)),
            fnv(get(&m, FITW, 4))
        );
        if d != f[3] {
            if let Some(p) = std::env::var_os("IMAGE_DUMP") {
                std::fs::write(&p, get(&m, SCR - MARGIN, SCRN + 2 * MARGIN as usize)).unwrap();
                std::fs::write(format!("{}.code", p.to_string_lossy()), get(&m, CODE, 0x400)).unwrap();
            }
        }
        assert_eq!(d, f[3], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 2160);
}
