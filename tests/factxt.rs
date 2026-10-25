//! FACTION.TXT loading and saved factions against the original
//! (harness/gen_factxt.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::factiontxt::{FactionLoadHooks, load_saved, load_text};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::{fnv, hex};

const WORKBUF: u32 = 0x60_0000;
const WORKLEN: usize = 90001;
const SAVENAME: u32 = 0x3F_0000;

/// The calls, and the aimed lines' stale count and record (1CA8C's slots)
struct Rec(Vec<String>, Option<(u32, [u8; 0x5C])>);

impl FactionLoadHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("E {text:x}"));
    }
    fn saved_stale(&mut self, _: &mut Machine) -> Option<(u32, [u8; 0x5C])> {
        self.1.take()
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put_file(m: &mut Machine, path: &str, bytes: &[u8]) {
    let h = m.dos.create(path).unwrap();
    m.dos.write(h, bytes).unwrap();
    m.dos.close(h).unwrap();
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let cd = b"d:\\dagger\\arena2\\\0";
    let hd = b"c:\\dagger\\arena2\\\0";
    m.mem[0x19_1834..0x19_1834 + cd.len()].copy_from_slice(cd);
    m.mem[0x19_17E4..0x19_17E4 + hd.len()].copy_from_slice(hd);
    m.w32(0x14_7954, WORKBUF);
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let (mut cases, mut real, mut saved) = (0, 0, 0);
    for line in common::vectors("factxt.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        m.mem[WORKBUF as usize..WORKBUF as usize + WORKLEN].fill(0);
        m.mem[0..0x1_0000].fill(0);
        m.w32(SEED, hex(a[1]));
        if p[1] == "real" {
            real += 1;
        } else {
            put_file(&mut m, "\\DAGGER\\ARENA2\\FACTION.TXT", &unhex(p[1]));
        }
        // the aimed lines end with the planted stale count and record ('-':
        // FACTION.TXT's own error box ended the game before the count)
        let stale = p.get(5).and_then(|f| {
            let (c, rec) = f.strip_prefix("stale ").unwrap().split_once('.')?;
            Some((hex(c), <[u8; 0x5C]>::try_from(unhex(rec)).unwrap()))
        });
        let mut h = Rec(Vec::new(), stale);
        if a[2] == "nofile" {
            m.mem[0x19_1834..0x19_1834 + 12].copy_from_slice(b"d:\\nowhere\\\0");
            m.mem[0x19_17E4..0x19_17E4 + 12].copy_from_slice(b"c:\\nowhere\\\0");
        }
        let res = if a[2] != "saved" {
            load_text(&mut m, &mut h)
        } else {
            saved += 1;
            put_file(&mut m, "\\DAGGER\\SAVE0\\FACVARS.DAT", &unhex(p[2]));
            let name = b"SAVE0\\FACVARS.DAT\0";
            m.mem[SAVENAME as usize..SAVENAME as usize + name.len()].copy_from_slice(name);
            let fd = daggerfall::clib::open(&mut m, SAVENAME, 0x200, 0);
            load_saved(&mut m, &mut h, fd)
        };
        assert!(h.1.is_none(), "the port didn't ask for 1CA8C's stale count: case {}", a[0]);
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "fault" {
            assert_eq!((res, m.exit_code), (None, None), "{}", &line[..80.min(line.len())]);
        } else {
            if r[0] == "exit" {
                // the fatal error box ended the game: the state is where it stopped
                assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {}", a[0]);
            } else {
                assert_eq!(res, Some(()), "case {}", a[0]);
            }
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, r[1], "case {}", a[0]);
            let got = format!(
                "{:x} {:x} {:08x} {:08x} {:08x} {:08x}",
                m.r32(0x1A_D404),
                m.r32(SEED),
                fnv(&m.mem[0x17_0000..0x1B_4000]),
                fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
                fnv(&m.mem[WORKBUF as usize..WORKBUF as usize + WORKLEN]),
                fnv(&m.mem[0..0x100])
            );
            assert_eq!(got, p[4], "case {} ({})", a[0], a[2]);
        }
        cases += 1;
    }
    assert!(real > 0 && saved > 0);
    assert_eq!(cases, 750);
}
