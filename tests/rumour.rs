//! Rumours (faction.c 1CF3E..1DA9C: RUMOR.DAT written by the world's
//! update and the quests, read by conversations) against the original
//! (harness/gen_rumour.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::rumour::{self, RumourHooks};
use daggerfall::text::{self, TextHooks};
mod common;
use common::{FACTREE_BASE, FACTREE_SIZE, fnv, hex};

const WORK: u32 = 0x28_0000;
const DIRBUF: u32 = 0x2A_0000;
const FONT: u32 = 0x35_0000;
const NAME: u32 = 0x3F_0000;
const PNAME: u32 = 0x3F_0100;
const QSTR: u32 = 0x3F_0200;
const PLAYER: u32 = 0x3A_0000;
const QROOT: u32 = 0x3B_0000;
const BUF: usize = 0x2_0000;

struct Rec {
    log: Vec<String>,
    msg: Vec<u8>,
    /// a 'Q' op: 4A748 runs for real on the quest's QRC (gen_rumour's aim
    /// block), else the synthetic text
    real: bool,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, _: u32, _: u32) -> Option<u32> {
        common::log(m, &mut self.log, format!("S:{name:x}"));
        Some(QSTR)
    }
    /// 342E3 for real (gen_rumour leaves it unstubbed; reached only from a
    /// real quest message's expansion)
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        daggerfall::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.log, format!("E:{msg:x}"));
    }
}

impl RumourHooks for Rec {
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) -> Option<()> {
        common::log(m, &mut self.log, format!("M:{quest:x}:{:x}", msg & 0xFFFF));
        if self.real {
            return text::quest_message(m, self, quest, msg, 0);
        }
        put(m, 0x19_0FE4, &[self.msg.clone(), vec![0]].concat());
        Some(())
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        common::log(m, &mut self.log, format!("N:{text:x}:{flag:x}"));
    }
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" || s == "e" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn zero(m: &mut Machine, at: u32, n: usize) {
    m.mem[at as usize..at as usize + n].fill(0);
}

/// The object chain gen_rumour builds: records 80h apart after `root`,
/// linked through +37h from the root's +3Fh.
fn chain(m: &mut Machine, root: u32, items: &[(u8, impl Fn(&mut Machine, u32))]) {
    let mut prev = 0;
    for (i, (kind, fill)) in items.iter().enumerate() {
        let o = root + 0x80 * (i as u32 + 1);
        m.w8(o, *kind);
        fill(m, o);
        m.w32(if prev != 0 { prev + 0x37 } else { root + 0x3F }, o);
        prev = o;
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let (mut cases, mut unported, mut kinds) = (0, 0, std::collections::BTreeMap::new());
    let mut faults = 0;
    for line in common::vectors("rumour.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let ctx = format!("case {} ({})", a[1], a[0]);
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        m.exit_code = None;
        zero(&mut m, 0, 0x1_0000);
        zero(&mut m, WORK, BUF);
        zero(&mut m, DIRBUF, BUF);
        // past the buffer too, as gen_rumour (a runaway copy reads it)
        zero(&mut m, DIRBUF + BUF as u32, 0x1_0000);
        // the quest symbols' record (zero at boot; gen_rumour's snapshot
        // restores it): a real quest message's expansion reads it
        zero(&mut m, QSTR, 0x100);
        m.w32(0x12_DA74, FONT + 0x100);
        for i in -0x21i32..0xDF {
            m.w16((FONT + 0x100 + 6) as i32 as u32 + (4 * i) as u32, ((i * 7).rem_euclid(11) + 1) as u16);
        }
        m.w32(SEED, hex(a[3]));
        put(&mut m, NAME, b"ARENA2\\TEXT.RSC\0");
        let fd = daggerfall::clib::open(&mut m, NAME, 0x200, 0);
        m.w32(text::TEXT_RSC, fd);
        m.w32(text::RSC_HANDLE, 0);
        let (spec, secret) = p[1].rsplit_once(' ').unwrap();
        common::faction_tree(&mut m, spec);
        let secret = hex(secret);
        for i in 0..32 {
            if secret >> i & 1 != 0 {
                m.w16(FACTREE_BASE + FACTREE_SIZE * i + 0x25, 1);
            }
        }
        zero(&mut m, PLAYER, 0x80 * 12);
        let members: Vec<(u8, u16)> = p[2]
            .split(' ')
            .filter(|s| *s != "-")
            .map(|s| s.split_once('.').map(|(k, i)| (hex(k) as u8, hex(i) as u16)).unwrap())
            .collect();
        let items: Vec<_> = members.iter().map(|&(k, id)| (k, move |m: &mut Machine, o: u32| m.w16(o + 0x4A, id))).collect();
        chain(&mut m, PLAYER, &items);
        m.w32(0x19_5AA0, PLAYER);
        zero(&mut m, QROOT, 0x80 * 10);
        let quests: Vec<(u16, Vec<u8>)> = p[3]
            .split(' ')
            .filter(|s| *s != "-")
            .map(|s| s.split_once('.').map(|(k, nm)| (hex(k) as u16, unhex(nm))).unwrap())
            .collect();
        let items: Vec<_> = quests
            .iter()
            .map(|(num, name)| {
                (0x0Eu8, move |m: &mut Machine, o: u32| {
                    m.w16(o + 0x47, *num);
                    put(m, o + 0x4D, &[name.clone(), vec![0]].concat());
                })
            })
            .collect();
        chain(&mut m, QROOT, &items);
        m.w32(0x19_5A00, QROOT);
        let g: Vec<&str> = p[4].split(' ').collect();
        m.w8(0x19_62A5, hex(g[0]) as u8);
        m.w8(0x19_6268, hex(g[1]) as u8);
        m.w32(0x19_5BF4, hex(g[2]));
        m.w32(0x19_5B84, hex(g[3]));
        m.w32(rumour::HANDLE, hex(g[4]));
        let (hd, cd): (&[u8], &[u8]) = match g[5] {
            "c" => (b"", b""),
            "a" => (b"ARENA2\\", b"ARENA2\\"),
            "h" => (b"", b"ARENA2\\"),
            _ => (b"ARENA2\\", b""),
        };
        put(&mut m, 0x19_17E4, &[hd, b"\0"].concat());
        put(&mut m, 0x19_1834, &[cd, b"\0"].concat());
        m.w32(0x14_7954, WORK);
        m.w32(0x19_5C44, DIRBUF);
        put(&mut m, PNAME, b"Mara Brightstar\0");
        m.w32(0x19_5BDC, PNAME);
        if p[5] != "-" && p[5] != "real" {
            let f = m.dos.create("\\DAGGER\\RUMOR.DAT").unwrap();
            m.dos.write(f, &unhex(p[5])).unwrap();
            m.dos.close(f).unwrap();
        }
        let mut h = Rec { log: Vec::new(), msg: Vec::new(), real: false };
        let want: Vec<&str> = p[7].split(';').collect();
        let mut got = Vec::new();
        for op in p[6].split(';') {
            let f: Vec<&str> = op.split('.').collect();
            let arg = |i: usize| hex(f[i]);
            let res: Option<Option<u32>> = match f[0] {
                "o" => rumour::open(&mut m).map(|_| None),
                "x" => {
                    rumour::close(&mut m);
                    Some(None)
                }
                "w" => rumour::write(&mut m, &mut h, arg(1), arg(2), arg(3), arg(4), arg(5)).map(|_| None),
                "n" => rumour::show_news(&mut m, &mut h).map(|_| None),
                "r" => rumour::random_rumour(&mut m, &mut h, arg(1)).map(Some),
                "p" => rumour::about_person(&mut m, &mut h, arg(1)).map(Some),
                "q" | "Q" => {
                    h.real = f[0] == "Q";
                    h.msg = unhex(f[5]);
                    let long = unhex(f[6]);
                    if !long.is_empty() {
                        put(&mut m, arg(1) + 6, &[long, vec![0]].concat());
                    }
                    rumour::quest_rumour(&mut m, &mut h, arg(1), arg(2), arg(3), arg(4)).map(|_| None)
                }
                _ => rumour::compact(&mut m, &mut h).map(|_| None),
            };
            let w = want[got.len()];
            match res {
                None => {
                    if m.exit_code == Some(10) {
                        got.push("exit");
                    } else {
                        got.push("fault");
                    }
                    break;
                }
                Some(Some(v)) => {
                    assert_eq!(format!("{v:x}"), w, "{ctx}: {op}");
                    got.push(w);
                }
                Some(None) => got.push(w),
            }
        }
        *kinds.entry(a[0]).or_insert(0) += 1;
        cases += 1;
        let last = *got.last().unwrap();
        if a[2] == "U" && last == "fault" {
            // the original ran a text handler the port lacks
            unported += 1;
            continue;
        }
        // a hang ends the case where the original faults in the port
        let want_last = want.last().copied().unwrap();
        if want_last == "hang" {
            assert_eq!(last, "fault", "{ctx}");
            continue;
        }
        assert_eq!(got.join(";"), p[7], "{ctx}");
        if last == "fault" && !m.latched() {
            // a modelled stop: the result only
            continue;
        }
        if last == "fault" {
            // the calls and state up to the fault are compared below
            faults += 1;
        }
        let calls = if h.log.is_empty() { "-".to_string() } else { h.log.join(";") };
        assert_eq!(calls, p[8], "{ctx}");
        let files: Vec<String> =
            m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v))).collect();
        let digests = format!(
            "{:08x} {:08x} {:08x} {:08x} {} {:x}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[WORK as usize..WORK as usize + BUF]),
            fnv(&m.mem[DIRBUF as usize..DIRBUF as usize + BUF]),
            fnv(&m.mem[0..0x1_0000]),
            if files.is_empty() { "-".to_string() } else { files.join(" ") },
            m.r32(SEED)
        );
        assert_eq!(digests, p[9], "{ctx}");
    }
    eprintln!("{kinds:?}, {unported} unported");
    assert!(unported * 20 < cases, "{unported} of {cases} unported");
    // 2000 random cases, then the aim block's 300 'Q'
    assert_eq!(cases, 2300);
    assert_eq!(kinds.get("Q"), Some(&300));
    eprintln!("fault lines compared: {faults}");
}
