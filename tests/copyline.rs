//! Talk's copy to the logbook: the button 15F1E, the append 6B130 and its
//! trim 6B24F (logbook::copy_button) against the original
//! (harness/gen_copyline.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::logbook;
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const WORK: u32 = 0x28_0000;
const WORKN: usize = 0xA_0000;
const HD: &str = "c:\\dagger\\arena2\\copyfile.dat";

struct Rec {
    log: Vec<String>,
}

impl daggerfall::archive::ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.log, format!("E {msg:x}"));
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let low = m.mem[0..0x1_0000].to_vec();
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut seen = std::collections::BTreeMap::new();
    let mut faults = 0;
    for line in common::vectors("copyline.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let ctx = format!("case {}", a[1]);
        m.mem[0..0x1_0000].copy_from_slice(&low);
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        m.exit_code = None;
        put(&mut m, WORK, &common::fill(hex(a[2]) as u64, WORKN));
        for poke in p[1].split(' ') {
            let (at, b) = poke.split_once(':').unwrap();
            put(&mut m, hex(at), &unhex(b));
        }
        let save = a[0] == "saveclass";
        if p[2] != "-" {
            // copyfile.dat, or the class file named at 195C94 (saveclass)
            let path = if save {
                let name = p[1].split(' ').find_map(|k| k.strip_prefix("195c94:")).unwrap();
                let name = unhex(name);
                format!("c:\\dagger\\arena2\\{}", String::from_utf8_lossy(&name[..name.len() - 1]))
            } else {
                HD.to_string()
            };
            let f = m.dos.create(&path).unwrap();
            m.dos.write(f, &unhex(p[2])).unwrap();
            m.dos.close(f).unwrap();
        }
        let mut h = Rec { log: Vec::new() };
        let r = common::run(&mut m, |m| if save { daggerfall::custom::save_class(m) } else { logbook::copy_button(m, &mut h) });
        let res = match (r, m.exit_code) {
            (Some(_), _) => "ok".to_string(),
            (None, Some(c)) => format!("exit {c}"),
            (None, None) => "fault".to_string(),
        };
        if res == "fault" {
            faults += 1;
        }
        let files: Vec<String> =
            m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v))).collect();
        let got = format!(
            "{} | {res} | {:x} | {} {:08x} {:08x}",
            if h.log.is_empty() { "-".to_string() } else { h.log.join(",") },
            m.r32(daggerfall::disk::LOADED_LENGTH),
            if files.is_empty() { "-".to_string() } else { files.join(" ") },
            fnv(&m.mem[WORK as usize..WORK as usize + WORKN]),
            fnv(&[&m.mem[0x17_0000..0x1B_53D8], &m.mem[0x1B_5520..0x1B_6000]].concat())
        );
        assert_eq!(got, p[3..].join(" | "), "{ctx}");
        *seen.entry(res.split(' ').next().unwrap().to_string()).or_insert(0) += 1;
    }
    eprintln!("{seen:?}, fault lines compared: {faults}");
    assert!(seen.len() >= 2, "{seen:?}");
}
