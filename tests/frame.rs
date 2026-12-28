//! The game's frame 1025B (with 10585, 10B11, 10EA6 and the ported
//! systems it runs) for several frames in a row against the original
//! (harness/gen_frame.py).
use daggerfall::frame::{FrameHooks, frame};
use daggerfall::mainloop;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::HashMap;
mod common;
use common::{PoolWorld, fill, hex, time_digest};

/// What the frame writes outside DGROUP (gen_frame.XN).
const XN: [(usize, usize); 4] = [(0xC_23B8, 0x18), (0xC_287D, 4), (0x12_B508, 1), (0x13_2F58, 1)];
/// Main's loop writes these besides (gen_frame.py's PART 'main'): CE7BB's
/// count, tick and average, the frames per second, [12B504].
/// Options' picture, OPTN00I0.IMG, answering 6CB53 for its name 170EDB.
const OPTN_AT: u32 = 0x1F4_0000;
const XN_MAIN: [(usize, usize); 3] = [(0xC_DE06, 12), (0x12_AA04, 4), (0x12_B504, 1)];

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    answers: HashMap<u32, Vec<u32>>,
    stales: HashMap<u32, Vec<u32>>,
}

fn pop(v: Option<&mut Vec<u32>>) -> u32 {
    match v {
        Some(v) if !v.is_empty() => v.remove(0),
        _ => 0,
    }
}

impl Rec {
    /// (past the fault the original made no more calls: the port's run-on
    /// is discarded with its writes, see Machine::stopped)
    fn log(&mut self, m: &Machine, addr: u32, args: &[u32]) {
        if m.stopped() {
            return;
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        self.calls.push(s);
    }
}

impl FrameHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(m, addr, args);
        if addr == 0x6_CB53 && args.first() == Some(&0x17_0EDB) {
            // options' picture (gen_frame.py's OPTN_AT)
            return OPTN_AT;
        }
        if addr == 0x12_B136 {
            // the mouse event taken: the button let go (gen_frame's stub)
            m.w8(0x12_AC00, 0);
        }
        if matches!(
            addr,
            0x4_333B | 0x4_3500 | 0x5_D911 | 0x5_6073 | 0x5_60F0 | 0x5_61E6 | 0x3_7740 | 0x7_5A83 | 0x7_5D0D | 0x7_6970 | 0x1_5F5C | 0x1_4FCE
        ) {
            // a wait on escape: the keyboard interrupt lets it go
            m.w8(0x14_2309, 0);
        }
        pop(self.answers.get_mut(&addr))
    }
    /// (gen_frame.py logs EAX alone for these)
    fn show(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, &args[..args.len().min(1)])
    }
    fn call2(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> (u32, u32) {
        self.log(m, addr, args);
        (pop(self.answers.get_mut(&addr)), pop(self.answers.get_mut(&(addr + 1))))
    }
    fn call_out(&mut self, m: &mut Machine, addr: u32, args: &[u32], out: &mut [u32]) -> u32 {
        self.log(m, addr, args);
        for o in out.iter_mut() {
            *o = pop(self.answers.get_mut(&addr));
        }
        0
    }
    fn stale(&mut self, _: &mut Machine, addr: u32) -> u32 {
        pop(self.stales.get_mut(&addr))
    }
}

fn queues(s: &str) -> HashMap<u32, Vec<u32>> {
    s.split(' ')
        .filter_map(|kv| kv.split_once('='))
        .map(|(a, v)| (hex(a), v.split(',').filter(|x| !x.is_empty()).map(hex).collect()))
        .collect()
}

/// gen_frame.py's mon_snap (PART 2's creature block): MONSTER.BSA and
/// CLASS00..18.CFG in the disk tables, MONSTER.BSA open at [195AC8], as
/// gen_creature.py's session - here with the port's disk and archive.
fn monster_session(m: &mut Machine) {
    use daggerfall::disk;
    const NAME: u32 = 0x3F_0000;
    const FILES_AREA: u32 = 0x36_0000;
    const DIRS_AREA: u32 = 0x36_8000;
    let put = |m: &mut Machine, b: &[u8]| m.mem[NAME as usize..NAME as usize + b.len()].copy_from_slice(b);
    m.mem[disk::HD_PATH as usize..disk::HD_PATH as usize + 18].copy_from_slice(b"c:\\dagger\\arena2\\\0");
    m.mem[disk::CD_PATH as usize..disk::CD_PATH as usize + 18].copy_from_slice(b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    for f in std::iter::once("MONSTER.BSA".to_string()).chain((0..19).map(|i| format!("CLASS{i:02}.CFG"))) {
        put(m, &[f.as_bytes(), &[0]].concat());
        disk::add_file(m, NAME);
    }
    put(m, b"dummy\0");
    disk::add_dir(m, NAME);
    put(m, b"MONSTER.BSA\0");
    let bsa = daggerfall::archive::open(m, NAME, 0, false).unwrap();
    m.w32(0x19_5AC8, bsa);
}

fn write(m: &mut Machine, ws: &str) {
    for t in ws.split(' ').filter(|t| !t.is_empty() && *t != "-") {
        let f: Vec<&str> = t.split(':').collect();
        let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
        m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
    }
}

#[test]
fn matches_original() {
    run("frame.txt", false);
}

/// gen_frame2.py's cases (their own stream).
#[test]
fn matches_original_2() {
    run("frame2.txt", false);
}

/// gen_mainloop.py's cases: each frame one turn of main's loop 10010
/// (src/mainloop.rs) - the frame, then CE7BB and the input 425F2, or 50E3F
/// and the restart.
#[test]
fn main_loop() {
    run("mainloop.txt", true);
}

fn run(file: &str, main: bool) {
    let Some(mut pw) = PoolWorld::new() else { return };
    let low = pw.m.mem[..0x1_0000].to_vec();
    let exe = daggerfall::exe::Image::path();
    let mut optn = std::fs::read(exe.parent().unwrap().join("ARENA2").join("OPTN00I0.IMG")).unwrap();
    optn.resize(0x1_0000, 0);
    let debug = std::env::var_os("FRAME_DEBUG").is_some();
    let (mut cases, mut frames, mut exits) = (0, 0, 0);
    for line in common::vectors(file).lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let n: u64 = p[0].parse().unwrap();
        pw.restore();
        let monster = p[1].starts_with("monster ");
        if monster {
            monster_session(&mut pw.m);
        }
        pw.m.mem[..0x1_0000].copy_from_slice(&low);
        pw.m.mem[OPTN_AT as usize..OPTN_AT as usize + optn.len()].copy_from_slice(&optn);
        // gen_frame.py's MODE_TEXT..MODE_SCREEN (the modes block's texts,
        // lists, pictures and screen)
        pw.m.mem[0x1F0_0400..0x1F1_0000 + 64000].fill(0);
        let player = pw.player_sized(0x300);
        let world = pw.m.r32(common::WORLD);
        let _cam = pw.child(world, 0x80);
        let crs: Vec<u32> = (0..4).map(|_| pw.child(world, 0x300)).collect();
        let _weapon = pw.child(world, 0x6B);
        let _text = pw.child(world, 0x100);
        let _gear = pw.child(crs[3], 0x10);
        let _spell = pw.child(player, 0x59);
        let _lyc = pw.child(player, 0x50);
        if main {
            // gen_frame.py's PART 'main': a spellbook and its spell
            let book = pw.child(player, 0x70);
            let _spell = pw.child(book, 0x59);
        }
        for (k, &o) in [player].iter().chain(&crs).enumerate() {
            let b = fill(n * 8 + k as u64, 0x300);
            pw.m.mem[o as usize + 0x47..o as usize + 0x347].copy_from_slice(&b);
        }
        write(&mut pw.m, p[1].trim_start_matches("monster "));
        if monster {
            // the creature's texture record (gen_frame.py's TEX)
            pw.m.mem[0x37_0000..0x37_0100].fill(0);
        }
        let mut h = Rec { answers: queues(p[2]), stales: queues(p[4]), ..Default::default() };
        let outs: Vec<&str> = p[5].split(" ; ").collect();
        for (f, fw) in p[3].split(" ; ").enumerate() {
            write(&mut pw.m, fw);
            h.calls.clear();
            let got = if main {
                pw.m.guard(|m| mainloop::iteration(m, &mut h)).flatten()
            } else {
                pw.m.guard(|m| frame(m, &mut h)).flatten()
            };
            if debug {
                eprintln!("# {n} {f} {}", h.calls.join(" ; "));
            }
            let o: Vec<&str> = outs[f].split(' ').collect();
            match o[0] {
                "ok" => assert!(got.is_some(), "frame {f}: {line}"),
                "exit" => {
                    assert!(got.is_none() && pw.m.exit_code == Some(10), "frame {f}: {line}");
                    exits += 1;
                }
                // a hang ran out the generator's budget anywhere: result only
                "hang" => {
                    assert!(got.is_none() && pw.m.exit_code.is_none(), "frame {f}: {line}");
                    break;
                }
                // stopped where the port gives up on an endless loop (the
                // pass-out recursion): the state up to it is compared below
                "bound" => assert!(
                    got.is_none() && pw.m.exit_code.is_none() && pw.m.bounded() && !pw.m.latched(),
                    "frame {f}: {line}"
                ),
                // a fault: the state up to it is compared below
                _ => assert!(got.is_none() && pw.m.exit_code.is_none(), "frame {f}: {line}"),
            }
            assert_eq!(time_digest(&h.calls), o[1], "frame {f} calls: {line}");
            assert_eq!(pw.digests(), o[2..5].join(" "), "frame {f} state: {line}");
            let extra: &[(usize, usize)] = if main { &XN_MAIN } else { &[] };
            let xn: Vec<u8> = XN.iter().chain(extra).flat_map(|&(a, k)| pw.m.mem[a..a + k].to_vec()).collect();
            assert_eq!(format!("{:08x}", common::fnv(&xn)), o[5], "frame {f} view: {line}");
            assert_eq!(pw.m.r32(SEED), hex(o[6]), "frame {f} seed: {line}");
            frames += 1;
            if o[0] == "exit" || o[0] == "fault" || o[0] == "bound" {
                break;
            }
        }
        cases += 1;
    }
    let least = if main { 100 } else { 500 };
    assert!(cases >= 200 && frames >= least && exits >= 1, "{cases} {frames} {exits}");
}
