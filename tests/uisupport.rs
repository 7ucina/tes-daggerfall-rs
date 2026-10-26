//! Small interface routines against the original (harness/gen_uisupport.py):
//! the message line 7CB4F, the saved views 7E0FB / 7E14E, the trail's step
//! back 784EE, the light toggle 5D486, the debug keys 45F25 / 45F8F and the
//! guild box 7DE23; the calls by address, DGROUP and the areas they touch
//! compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::uisupport::{self, SupportHooks};
mod common;
use common::{fill, fnv, hex};

const CAMERA: u32 = 0x30_2000;
const PLAYER: u32 = 0x30_3000;
const RECORDS: u32 = 0x30_4000;
const TEXT: u32 = 0x30_8000;
const HELD: u32 = 0x30_9000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

struct Rec(Vec<String>);

impl SupportHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.0, s);
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    // what the routines write outside the filled areas, put back each case
    let keep: Vec<(usize, Vec<u8>)> = [(0x17_0000usize, 0x4_0000usize), (0x14_2300, 0x100), (0x12_B500, 0x10), (0x46C, 4)]
        .iter()
        .map(|&(a, k)| (a, m.mem[a..a + k].to_vec()))
        .collect();
    let mut cases = 0;
    for line in common::vectors("uisupport.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [
            (CAMERA, 0x100, 1),
            (PLAYER, 0x400, 2),
            (RECORDS, 0x4000, 3),
            (TEXT, 0x800, 4),
            (HELD, 0x100, 5),
            (0x18_DE14, 0x300, 6),
            (0x1A_4E20, 0x180, 7),
            (0x1FF_F000, 0x1000, 8),
        ] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let arg = if p[1] == "-" { 0 } else { hex(p[1]) };
        let mut h = Rec(Vec::new());
        let got = common::run(&mut m, |m| {
            match head[0] {
                "message" => uisupport::message(m, arg),
                "keep" => uisupport::keep_view(m, arg),
                "restore" => uisupport::restore_view(m, arg),
                "trail" => uisupport::trail_back(m),
                "light" => uisupport::light(m, &mut h),
                "records" => uisupport::raise_records(m, &mut h),
                "skills" => uisupport::raise_skills(m, &mut h),
                "guild" => uisupport::guild_box(m, &mut h, arg),
                op => panic!("op {op}"),
            }
            Some(())
        });
        let res = if got.is_some() { "ok" } else { "fault" };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[CAMERA as usize..CAMERA as usize + 0x100]),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x400]),
            fnv(&m.mem[RECORDS as usize..RECORDS as usize + 0x4000]),
            fnv(&m.mem[0x14_2300..0x14_2400]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x18_DE14..0x18_E114]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
