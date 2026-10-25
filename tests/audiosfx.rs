//! sound.c's sound-effect channels and music controls against the
//! original (harness/gen_audiosfx.py).
use daggerfall::damage::ScreenHooks;
use daggerfall::machine::Machine;
use daggerfall::sound;
mod common;
use common::hex;

const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);
const SCRATCH: (usize, usize) = (0x30_0000, 0x1000);

/// The SOS calls by address: their log tag and how many register
/// arguments the generator logs.
fn tag(addr: u32) -> (&'static str, usize) {
    match addr {
        0xA_2460 => ("done", 2),
        0xA_2504 => ("start", 2),
        0xA_2687 => ("stop", 2),
        0xA_20BF => ("pan", 3),
        0xA_1ED5 => ("vol", 3),
        0xA_2857 => ("mstop", 1),
        0xA_0517 => ("munload", 1),
        0xA_277F => ("mchan", 1),
        0x9_957D => ("unlock", 2),
        0xA_0024 => ("free", 3),
        0xA_1D3C => ("mvol", 1),
        0xA_2941 => ("mdone", 1),
        0xA_27A0 => ("mstart", 1),
        _ => panic!("unexpected call {addr:x}"),
    }
}

/// Calls that return a value the generator drew.
fn returns(addr: u32) -> bool {
    matches!(addr, 0xA_2460 | 0xA_2504 | 0xA_277F | 0xA_2941)
}

struct Replay {
    want: Vec<Vec<u32>>,
    tags: Vec<String>,
    at: usize,
}

impl ScreenHooks for Replay {
    fn screen(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (t, n) = tag(addr);
        let i = self.at;
        assert!(i < self.want.len(), "extra call {t} {args:x?}");
        assert_eq!(self.tags[i], t, "call {i}");
        assert_eq!(&self.want[i][..n], &args[..n], "call {i} ({t}) arguments");
        self.at += 1;
        if returns(addr) { self.want[i][n] } else { 0 }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let dgroup = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    let mut n = 0;
    for line in common::vectors("audiosfx.txt").lines() {
        common::leak_case(&mut m);
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&dgroup);
        m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].fill(0);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[1].split(' ').collect();
        let args: Vec<u32> = if head[1] == "-" { vec![] } else { head[1..].iter().map(|s| hex(s)).collect() };
        for w in p[2].split(' ') {
            let f: Vec<&str> = w.split(':').collect();
            let (a, v) = (hex(f[0]), hex(f[2]));
            match f[1] {
                "1" => m.w8(a, v as u8),
                "2" => m.w16(a, v as u16),
                _ => m.w32(a, v),
            }
        }
        let r: Vec<&str> = p[3].split(" ; ").collect();
        let mut want = Vec::new();
        let mut tags = Vec::new();
        if r[1] != "-" {
            for c in r[1].split(',') {
                let f: Vec<&str> = c.split(' ').collect();
                tags.push(f[0].to_string());
                want.push(f[1..].iter().map(|s| hex(s)).collect());
            }
        }
        let mut h = Replay { want, tags, at: 0 };
        let got = match head[0] {
            "update" => common::run(&mut m, |m| sound::update(m, &mut h)).map(|_| None),
            "at" => common::run(&mut m, |m| sound::play_at(m, &mut h, args[0], args[1], args[2], args[3])).map(Some),
            "ui" => Some(Some(sound::play_plain(&mut m, &mut h, args[0], args[1], true))),
            "low" => Some(Some(sound::play_plain(&mut m, &mut h, args[0], args[1], false))),
            "source" => {
                sound::set_source(&mut m, args[0], args[1]);
                Some(None)
            }
            "stop" => {
                sound::stop(&mut m, &mut h, args[0]);
                Some(None)
            }
            "finished" => Some(Some(sound::finished(&mut m, &mut h, args[0]))),
            "stopmusic" => {
                sound::stop_music(&mut m, &mut h);
                Some(None)
            }
            "volagain" => {
                sound::music_volume_again(&mut m, &mut h);
                Some(None)
            }
            "setvol" => {
                sound::set_music_volume(&mut m, &mut h, args[0]);
                Some(None)
            }
            "replay" => {
                sound::replay_music(&mut m, &mut h);
                Some(None)
            }
            o => panic!("{o}"),
        };
        let got = got.unwrap_or_else(|| panic!("port gave None, case {}", p[0]));
        if let Some(v) = got {
            assert_eq!(format!("{v:x}"), r[0], "result, case {}", p[0]);
        }
        assert_eq!(h.at, h.want.len(), "missing calls, case {}", p[0]);
        // DGROUP below 1B4000: above it lies the boot's stack, which the
        // emulated and the ported boots leave differently
        let dg = common::fnv(&m.mem[DGROUP.0..0x1B_4000]);
        assert_eq!(format!("{dg:08x}"), r[2], "DGROUP, case {}", p[0]);
        n += 1;
    }
    assert_eq!(n, 3700);
}
