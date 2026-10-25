//! SAVEVARS.DAT round trip against the original (harness/gen_loadvars.py):
//! written by the port's save_vars, loaded back by its load_vars, the
//! faction load (1CA8C) included, over a tiny FACTION.TXT.
use daggerfall::dos::{Dos, root_for};
use daggerfall::factiontxt::FactionLoadHooks;
use daggerfall::machine::Machine;
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

const FACTEXT: &[u8] = b"#1\r\n\t#2\r\n\t\t#3\r\n#4\r\n";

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

fn fill_vars(m: &mut Machine, seed: u64) {
    for (i, (at, n)) in VARS.iter().enumerate() {
        let b = fill(seed * 100 + i as u64, *n as usize);
        m.mem[*at as usize..*at as usize + b.len()].copy_from_slice(&b);
    }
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
    m.mem[0x19_1834..0x19_1834 + cd.len()].copy_from_slice(cd);
    m.w32(0x14_7954, 0x60_0000);
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut cases = 0;
    for line in common::vectors("loadvars.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = p[0].split(' ').map(hex).collect();
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        put_file(&mut m, "\\DAGGER\\ARENA2\\FACTION.TXT", FACTEXT);
        let dir = format!("save{}\\\0", a[3]);
        m.mem[SAVE_DIR as usize..SAVE_DIR as usize + dir.len()].copy_from_slice(dir.as_bytes());
        fill_vars(&mut m, a[1] as u64);
        m.w32(0x19_6710, 0);
        m.w32(0x19_672C, 0);
        save_vars(&mut m).unwrap();
        let path = format!("\\DAGGER\\SAVE{}\\SAVEVARS.DAT", a[3]);
        if (a[4] as i32) < 0x126 {
            // an old save: without the last three globals
            let mut file = m.dos.written(&path).unwrap().to_vec();
            let cut: u32 = VARS[..VARS.len() - 3].iter().map(|v| v.1).sum();
            let n: u32 = VARS[VARS.len() - 3..].iter().map(|v| v.1).sum();
            file.drain(cut as usize..(cut + n) as usize);
            put_file(&mut m, &path, &file);
        }
        if a[5] != 0 {
            m.dos = Dos::new(root.clone());
            put_file(&mut m, "\\DAGGER\\ARENA2\\FACTION.TXT", FACTEXT);
        }
        fill_vars(&mut m, a[2] as u64);
        m.w32(VERSION, a[4]);
        // the aimed lines end with 1CA8C's stale count and record
        let stale = p.get(3).map(|f| {
            let (c, rec) = f.strip_prefix("stale ").unwrap().split_once('.').unwrap();
            let mut b = [0u8; 0x5C];
            for (i, x) in b.iter_mut().enumerate() {
                *x = u8::from_str_radix(&rec[2 * i..2 * i + 2], 16).unwrap();
            }
            (hex(c), b)
        });
        let aimed = stale.is_some();
        let mut h = Rec(Vec::new(), stale);
        let res = load_vars(&mut m, &mut h, a[3]);
        assert!(h.1.is_none(), "the port didn't ask for 1CA8C's stale count: {line}");
        if a[5] != 0 && !aimed {
            // the save is gone: 1CA8C's count would be stale stack
            assert_eq!(res, None, "{line}");
        } else {
            assert_eq!(res, Some(()), "{line}");
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, p[1], "{line}");
            let got = format!(
                "{:x} {:08x} {:08x}",
                m.r32(0x1A_D404),
                fnv(&m.mem[0x17_0000..0x1B_4000]),
                fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
            );
            assert_eq!(got, p[2], "{line}");
        }
        cases += 1;
    }
    assert_eq!(cases, 360);
}
