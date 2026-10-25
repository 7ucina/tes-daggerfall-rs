//! The music chooser against the original (harness/gen_audiomusic.py):
//! 77B03 set_tables, 77B9E choose, 78463 quest_song.
use daggerfall::machine::Machine;
use daggerfall::music::{MusicHooks, choose, quest_song, set_tables};
use daggerfall::random::SEED;
mod common;
use common::hex;

const TABLES: [u32; 6] = [0x1A_4FB0, 0x1A_4FA8, 0x1A_4FAC, 0x1A_4FA4, 0x1A_4FB4, 0x1A_4FA0];
const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);
const SCRATCH: (usize, usize) = (0x30_0000, 0x1000);

struct Rec(Vec<String>);

impl MusicHooks for Rec {
    fn play(&mut self, _: &mut Machine, name: u32) {
        self.0.push(format!("p {name:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let dgroup = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    let mut n = 0;
    for line in common::vectors("audiomusic.txt").lines() {
        common::leak_case(&mut m);
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&dgroup);
        m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].fill(0);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[1].split(' ').collect();
        for w in p[2].split(' ') {
            let f: Vec<&str> = w.split(':').collect();
            let (a, v) = (hex(f[0]), hex(f[2]));
            match f[1] {
                "1" => m.w8(a, v as u8),
                "2" => m.w16(a, v as u16),
                _ => m.w32(a, v),
            }
        }
        set_tables(&mut m);
        let mut rec = Rec(Vec::new());
        let got = if head[0] == "quest" {
            format!("{:x}", quest_song(&m))
        } else {
            choose(&mut m, &mut rec);
            "-".to_string()
        };
        let r: Vec<&str> = p[3].split(" ; ").collect();
        assert_eq!(got, r[0], "result, case {}", p[0]);
        let plays = if rec.0.is_empty() { "-".to_string() } else { rec.0.join(",") };
        assert_eq!(plays, r[1], "plays, case {}", p[0]);
        assert_eq!(format!("{:x}", m.r32(SEED)), r[2], "seed, case {}", p[0]);
        let t: Vec<String> = TABLES.iter().map(|&a| format!("{:x}", m.r32(a))).collect();
        assert_eq!(t.join(" "), r[3], "tables, case {}", p[0]);
        n += 1;
    }
    assert_eq!(n, 3300);
}
