//! args.c's Z.CFG loader and the stdio under it against the original
//! (harness/gen_config.py).
use daggerfall::config::{ConfigHooks, load};
use daggerfall::machine::Machine;
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const CONTROLS: u32 = 0x3F_0100;

struct Rec(Vec<String>);

impl ConfigHooks for Rec {
    fn print(&mut self, _: &mut Machine, msg: u32) {
        self.0.push(format!("P {msg:x}"));
    }
    fn exit(&mut self, _: &mut Machine, code: u32) {
        self.0.push(format!("X {code:x}"));
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for);
    let mut cases = 0;
    for line in common::vectors("config.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        // a case touches the image's objects, the heap arena (a FILE link
        // and buffer) and the scratch frame: restore those
        for r in [0x1_0000..0x1B_6000, 0x100_0000..0x120_0000, 0x3E_0000..0x40_0000] {
            m.mem[r.clone()].copy_from_slice(&base.mem[r]);
        }
        m.dpmi_top = base.dpmi_top;
        m.dos = daggerfall::dos::Dos::new(root.clone());
        let a: Vec<&str> = p[1].split(' ').collect();
        let name = a[0];
        if p[2] != "real" && name != "MISSING.CFG" {
            let text = if p[2] == "-" { Vec::new() } else { unhex(p[2]) };
            let h = m.dos.create(name).unwrap();
            m.dos.write(h, &text).unwrap();
            m.dos.close(h).unwrap();
        }
        for (i, b) in name.bytes().chain([0]).enumerate() {
            m.w8(NAME + i as u32, b);
        }
        m.mem[CONTROLS as usize..CONTROLS as usize + 16].fill(0);
        m.w32(0x17_88E4, CONTROLS);
        m.w8(0x1A_5C29, hex(a[1]) as u8);
        m.w32(0x18_7CAD, hex(a[2]));
        let mut h = Rec(Vec::new());
        let got = load(&mut m, &mut h, NAME);
        let r: Vec<&str> = p[3].split(' ').collect();
        match r[0] {
            // the calls and state up to the fault are compared below
            "fault" => assert_eq!((got, m.exit_code), (None, None), "{line:.120}"),
            // the program's own exit (9DB11, a hook: its "X" call is compared below)
            "exit" => assert_eq!(got, None, "{line:.120}"),
            _ => assert_eq!(got, Some(()), "{line:.120}"),
        }
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[3][r[0].len() + 1..], "calls: case {}", p[0]);
        // a fault line's state is compared only where the port's None is a
        // latched fault (Machine::latched); a token overrunning the stack
        // frame is a modelled stop before the original's later crash
        if r[0] == "fault" && !m.latched() {
            cases += 1;
            continue;
        }
        let d: Vec<&str> = p[4].split(' ').collect();
        let top = m.dpmi_top as usize;
        let digests = [
            common::fnv(&m.mem[0x17_0000..0x17_0000 + 0x4_4000]),
            common::fnv(&m.mem[0x100_0000..top]),
            common::fnv(&m.mem[CONTROLS as usize..CONTROLS as usize + 16]),
        ];
        assert_eq!(digests.map(|x| format!("{x:08x}")).join(" "), d[..3].join(" "), "state: case {}", p[0]);
        assert_eq!(m.r32(0x1A_D404), hex(d[3]), "errno: case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 600);
}
