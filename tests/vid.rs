//! XnGine's VID player and intro.c's movies against the original
//! (harness/gen_vid.py): the CD's movies and made-up ones opened (C1654),
//! stepped (C17D6, with the timer's ticks C1CDC and SOS's end-of-buffer
//! call C1D00 between) and closed (C1844); C1500 played whole; the intro
//! 3A325 and the new game's movies 3AF3F. The screen, the player's
//! variables, the stream buffer, DGROUP and the heap compared, and every
//! call the player makes outside itself.
//!
//! Needs the CD's ARENA2 (ESdagger/arena2) beside the game's directory;
//! without it the test skips.
use daggerfall::machine::Machine;
use daggerfall::vid::{self, VidHooks};
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const STREAM: u32 = 0x1E2_0000;
const REQ: u32 = 0x1E4_0000;
const NAME: u32 = 0x1E4_1000;
const MOUSE: u32 = 0x12_AC00;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    timer: u32,
    handle: u32,
    ticks: u32,
    every: u32,
    press: u32,
    key: u32,
    shows: u32,
    reads: u32,
    keys: u32,
}

impl VidHooks for Rec {
    fn dac(&mut self, m: &mut Machine, pal: u32) {
        let b: Vec<u8> = (0..0x300).map(|i| m.r8(pal + i)).collect();
        common::log(m, &mut self.calls, format!("dac {:08x}", fnv(&b)));
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0;
        }
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (s, ret) = match addr {
            0x9_94F0 => (format!("l {:x} {:x}", a(0), a(1)), 0),
            0x9_957D => (format!("u {:x}", a(0)), 0),
            0x6_9B0E => (format!("t {:x} {:x} {:x}", a(0), a(1), self.timer), self.timer),
            0x6_9B53 => (format!("r {:x}", a(0)), 0),
            0x14_395C => {
                let s = format!("v {:x} {:08x} {}", a(0), fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]), clip(m));
                self.shows += 1;
                for _ in 0..self.ticks {
                    vid::tick(m);
                }
                if self.every != 0 && self.shows % self.every == 0 {
                    vid::block_end(m, REQ);
                }
                (s, 0)
            }
            0x12_B136 => {
                let i = self.reads;
                self.reads += 1;
                m.w8(MOUSE, (i == self.press) as u8);
                ("m".into(), 0)
            }
            0x14_27A8 => {
                let i = self.keys;
                self.keys += 1;
                let k = if i == self.key { 0x1C } else { 0 };
                (format!("k {k:x}"), k)
            }
            0x12_D851 => (format!("p {:x}", a(0)), 0),
            0xA_2504 => {
                let b: Vec<u8> = (0..0x60).map(|i| m.r8(0xC_100F + i)).collect();
                (format!("S {:x} {:x} {:x} {:08x}", a(0), a(1), self.handle, fnv(&b)), self.handle)
            }
            0xA_2687 => (format!("X {:x} {:x}", a(0), a(1)), 0),
            0x4_FF2E => ("g".into(), 0),
            0xA_0040 => (format!("z {:x} {:x} {:x} {:x} {:x} {:x}", a(0), a(1), a(2), a(3), a(4), a(5)), 0),
            _ => panic!("unexpected call {addr:x}"),
        };
        self.calls.push(s);
        ret
    }
}

fn calls_field(c: &[String]) -> String {
    let first: Vec<&str> = c.iter().take(40).map(|s| s.as_str()).collect();
    format!("{} {:08x} {}", c.len(), fnv(c.join("\n").as_bytes()), first.join(","))
}

fn digests(m: &Machine) -> String {
    let f = |a: u32, n: u32| fnv(&m.mem[a as usize..(a + n) as usize]);
    format!(
        "{:08x} {:08x} {:08x} {:08x} {:08x} {}",
        f(SCREEN, 0x1_0000),
        f(0xC_1000, 0x4F1),
        f(STREAM, 0xFA00),
        f(0x17_0000, 0x4_0000),
        fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        clip(m)
    )
}

/// The clipping rectangle 14395C shows (142940..142950), hex.
fn clip(m: &Machine) -> String {
    m.mem[0x14_2940..0x14_2950].iter().map(|b| format!("{b:02x}")).collect()
}

fn cd_dir() -> Option<std::path::PathBuf> {
    let exe = daggerfall::exe::Image::path();
    let root = exe.parent()?.parent()?;
    std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ARENA2")) && p.is_dir()
    })
}

fn put_file(m: &mut Machine, path: &str, b: &[u8]) {
    let h = m.dos.create(path).unwrap();
    m.dos.write(h, b).unwrap();
    m.dos.close(h).unwrap();
}

fn read_cd(cd: &std::path::Path, name: &str) -> Vec<u8> {
    let p = std::fs::read_dir(cd)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
        .unwrap();
    std::fs::read(p).unwrap()
}

/// The case's set-up (gen_vid.setup): the fills, the sound driver, the
/// answers; "seed digi timer handle" from the line.
fn setup(m: &mut Machine, rec: &mut Rec, audio: bool, v: &[u32]) {
    let (seed, digi) = (v[0], v[1]);
    let put = |m: &mut Machine, a: u32, b: Vec<u8>| m.mem[a as usize..a as usize + b.len()].copy_from_slice(&b);
    put(m, SCREEN, fill(seed as u64, 0x1_0000));
    put(m, STREAM, fill((seed ^ 1) as u64, 0xFA00));
    put(m, REQ, fill((seed ^ 2) as u64, 0x60));
    m.w32(0x18_DD5C, if audio { 0 } else { 0xFFFF_FFFF });
    m.w32(0x18_DD60, digi);
    rec.timer = v[2];
    rec.handle = v[3];
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let Some(cd) = cd_dir() else {
        eprintln!("skipping: no ARENA2 (the CD's movies) beside the game's directory");
        return;
    };
    let text = common::vectors("vid.txt");
    for line in text.lines().filter(|l| l.starts_with("file ")) {
        let f: Vec<&str> = line.split(' ').collect();
        let b: Vec<u8> = (0..f[2].len() / 2).map(|i| u8::from_str_radix(&f[2][2 * i..2 * i + 2], 16).unwrap()).collect();
        put_file(&mut m, &format!("C:\\VID\\{}.VID", f[1]), &b);
    }
    for n in ["ANIM0000.VID", "ANIM0001.VID", "ANIM0011.VID", "DAG2.VID"] {
        let b = read_cd(&cd, n);
        put_file(&mut m, n, &b);
    }
    m.w32(0x14_7954, STREAM);
    m.w32(0x14_3550, SCREEN);
    m.w32(0x14_2930, 320);
    for y in 0..200 {
        m.w32(0x14_2950 + 4 * y, y * 320);
    }
    let real: Vec<String> = {
        let mut v: Vec<String> = std::fs::read_dir(&cd)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_uppercase())
            .filter(|n| n.ends_with(".VID"))
            .collect();
        v.sort();
        v
    };
    let synth = text.lines().filter(|l| l.starts_with("file ")).count();
    let files: Vec<String> = real
        .iter()
        .map(|n| format!("C:\\ARENA2\\{n}"))
        .chain((0..synth).map(|i| format!("C:\\VID\\S{i}.VID")))
        .collect();
    let mut seen = std::collections::BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with("file ")) {
        common::fresh_case(&mut m);
        for h in 5..64 {
            if m.dos.is_open(h) {
                let _ = m.dos.close(h);
            }
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let p: Vec<&str> = f[0].split(' ').collect();
        let mut rec = Rec::default();
        let got = match p[0] {
            "step" => {
                let (fi, x, y, audio) = (hex(p[2]), hex(p[3]), hex(p[4]), p[5] == "1");
                let v: Vec<u32> = p[6..10].iter().map(|s| hex(s)).collect();
                setup(&mut m, &mut rec, audio, &v);
                let plan = p[10];
                put_name(&mut m, &files[fi as usize]);
                let mut ok = common::run(&mut m, |m| vid::open(m, &mut rec, x, y, NAME)).is_some();
                let (mut done, mut chain) = (0, 0x811C_9DC5u32);
                for c in plan.bytes() {
                    if !ok || m.r8(vid::DONE) == 1 {
                        break;
                    }
                    let (t, cb) = if c >= b'A' { (c - b'A', true) } else { (c - b'0', false) };
                    for _ in 0..t {
                        vid::tick(&mut m);
                    }
                    if cb {
                        vid::block_end(&mut m, REQ);
                        let s = format!("q {:08x}", fnv(&m.mem[REQ as usize..REQ as usize + 0x10]));
                        rec.calls.push(s);
                    }
                    ok = common::run(&mut m, |m| vid::step(m, &mut rec)).is_some();
                    done += 1;
                    let mut b = chain.to_le_bytes().to_vec();
                    b.extend(fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]).to_le_bytes());
                    b.extend(fnv(&m.mem[0xC_1000..0xC_14F1]).to_le_bytes());
                    chain = fnv(&b);
                }
                if ok && m.r8(vid::DONE) != 1 {
                    ok = common::run(&mut m, |m| vid::close(m, &mut rec)).is_some();
                }
                let res = if ok { "ok" } else { "fault" };
                *seen.entry(format!("step {res}")).or_insert(0) += 1;
                format!("{} | {res} {done} {chain:08x} | {}", calls_field(&rec.calls), digests(&m))
            }
            "play" => {
                let (x, y, skip, audio) = (hex(p[3]), hex(p[4]), hex(p[5]), p[6] == "1");
                let v: Vec<u32> = p[7..11].iter().map(|s| hex(s)).collect();
                setup(&mut m, &mut rec, audio, &v);
                rec.ticks = hex(p[11]);
                rec.every = hex(p[12]);
                rec.press = hex(p[13]);
                rec.key = hex(p[14]);
                put_name(&mut m, p[15]);
                let r = common::run(&mut m, |m| vid::play(m, &mut rec, NAME, x, y, skip));
                let res = match r {
                    Some(v) => format!("ok {v:x}"),
                    None => "fault -".into(),
                };
                *seen.entry(format!("play {res}")).or_insert(0) += 1;
                format!("{} | {res} | {}", calls_field(&rec.calls), digests(&m))
            }
            "intro" => {
                let (which, audio) = (hex(p[2]), p[3] == "1");
                let v: Vec<u32> = p[4..8].iter().map(|s| hex(s)).collect();
                setup(&mut m, &mut rec, audio, &v);
                rec.ticks = hex(p[8]);
                rec.every = hex(p[9]);
                rec.press = hex(p[10]);
                rec.key = u32::MAX;
                m.w8(MOUSE, hex(p[11]) as u8);
                let r = common::run(&mut m, |m| match which {
                    0x3_A325 => vid::intro(m, &mut rec),
                    _ => vid::new_game(m, &mut rec),
                });
                let res = if r.is_some() { "ok" } else { "fault" };
                *seen.entry(format!("intro {which:x} {res}")).or_insert(0) += 1;
                format!("{} | {res} | {}", calls_field(&rec.calls), digests(&m))
            }
            k => panic!("unknown case {k}"),
        };
        assert_eq!(got, f[1..].join(" | "), "{}", &line[..line.len().min(400)]);
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 5, "{seen:?}");
}

fn put_name(m: &mut Machine, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(NAME + i as u32, b);
    }
}
