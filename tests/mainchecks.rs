//! main's copyfile.dat check and version read 44D03 against the original
//! (harness/gen_mainchecks.py), on a booted machine with Z.CFG read.
use daggerfall::config::ConfigHooks;
use daggerfall::gameinit;
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

#[derive(Default)]
struct Rec {
    log: Vec<String>,
}

impl ConfigHooks for Rec {
    fn print(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.log, format!("p {msg:x}"));
    }
    fn exit(&mut self, m: &mut Machine, code: u32) {
        m.exit_code = Some(code);
    }
}

struct Cfg;

impl ConfigHooks for Cfg {
    fn print(&mut self, _m: &mut Machine, msg: u32) {
        panic!("Z.CFG complained: {msg:x}");
    }
    fn exit(&mut self, _m: &mut Machine, code: u32) {
        panic!("Z.CFG exit {code}");
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

const SKIP: [(usize, usize); 2] = [(0x1B_5000, 0x1B_6000), (0x3E_0000, 0x40_0000)];

fn blocks(m: &Machine) -> String {
    let mut out = vec![];
    for a in (0..0x20_0000usize).step_by(0x10_0000) {
        let mut b = m.mem[a..a + 0x10_0000].to_vec();
        for (lo, hi) in SKIP {
            if (a..a + 0x10_0000).contains(&lo) {
                b[lo - a..hi - a].fill(0);
            }
        }
        out.push(format!("{:08x}", fnv(&b)));
    }
    out.join(" ")
}

fn counted(lines: &[String]) -> String {
    format!("{} {:08x}", lines.len(), fnv(lines.join("\n").as_bytes()))
}

fn hexs(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while m.r8(a) != 0 {
        s.push(m.r8(a) as char);
        a += 1;
    }
    s
}

fn put(m: &mut Machine, path: &str, data: &[u8]) {
    let f = m.dos.create(path).unwrap();
    m.dos.write(f, data).unwrap();
    m.dos.close(f).unwrap();
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut n = 0;
    for (k, line) in common::vectors("mainchecks.txt").lines().enumerate() {
        let p: Vec<&str> = line.split(" | ").collect();
        // a fresh session per case
        let b = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
        let mut m = b.m;
        let name = m.r32(b.argv + 4);
        daggerfall::config::load(&mut m, &mut Cfg, name).expect("Z.CFG");
        if p[1] != "-" {
            for w in p[1].split(' ') {
                let (a, b) = w.split_once(':').unwrap();
                let b = unhex(b);
                let a = hex(a) as usize;
                m.mem[a..a + b.len()].copy_from_slice(&b);
            }
        }
        if p[2] != "-" {
            for f in p[2].split(' ') {
                let (tag, data) = f.split_once('=').unwrap_or((f, ""));
                match tag {
                    "c" => put(&mut m, "c:\\dagger\\arena2\\verstr.dat", &unhex(data)),
                    "d" => put(&mut m, "d:\\dagger\\arena2\\verstr.dat", &unhex(data)),
                    "c-" => m.dos.remove("c:\\dagger\\arena2\\verstr.dat").unwrap(),
                    "k" => {
                        let at = if p[1] == "-" { 0x17_0035 } else { hex(p[1].split(':').next().unwrap()) };
                        let name = cstr(&m, at);
                        put(&mut m, &name, &unhex(data));
                    }
                    _ => panic!("file plant {tag}"),
                }
            }
        }
        let before: Vec<(String, Vec<u8>)> =
            m.dos.written_files().into_iter().map(|(k, d)| (k.to_string(), d.to_vec())).collect();
        let mut h = Rec::default();
        let ctx = format!("case {k}: {}", &line[..line.len().min(160)]);
        let r = match p[0] {
            "copy" => common::run(&mut m, |m| gameinit::copy_check(&mut h, m)),
            _ => common::run(&mut m, gameinit::version),
        };
        let out = match (r, m.exit_code) {
            (_, Some(c)) => format!("exit {}", c as i32),
            (Some(_), None) => "ok".into(),
            (None, None) => "none".into(),
        };
        assert_eq!(out, p[3], "{ctx}");
        assert_eq!(counted(&h.log), p[4], "log, {ctx}: {:?}", h.log);
        let mut written: Vec<String> = m
            .dos
            .written_files()
            .into_iter()
            .filter(|(k, d)| !before.iter().any(|(bk, bd)| bk == k && bd == d))
            .map(|(k, d)| format!("{k} {}", hexs(d)))
            .collect();
        written.sort();
        assert_eq!(counted(&written), p[5], "written, {ctx}: {written:?}");
        assert_eq!(blocks(&m), p[6], "memory, {ctx}");
        n += 1;
    }
    assert!(n > 0);
}
