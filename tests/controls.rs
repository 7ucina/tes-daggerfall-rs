//! controls.rs (init.c 4F07D..4F19C) against harness/gen_controls.py: the
//! default bindings, CONTROLS.DAT (or another name) read or absent, the
//! XnGine sensitivity calls, every byte of DGROUP and the heap arena.
mod common;

use common::{fill, fnv, hex};
use daggerfall::controls::{self, ControlsHooks};
use daggerfall::dos::Dos;
use daggerfall::machine::Machine;

const NAMEBUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    answer: (u8, u8),
}

impl ControlsHooks for Rec {
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32) {
        common::log(m, &mut self.calls, format!("G {x:x} {y:x}"));
        m.w8(x, self.answer.0);
        m.w8(y, self.answer.1);
    }
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32) {
        common::log(m, &mut self.calls, format!("S {x:x} {y:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    for (i, &v) in b.iter().enumerate() {
        m.w8(at + i as u32, v);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for);
    let mut n = 0;
    for line in common::vectors("controls.txt").lines() {
        common::fresh_case(&mut m);
        m.dos = Dos::new(root.clone());
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(a[1]) as u64;
        let s: Vec<&str> = p[1].split(' ').collect();
        let (name, size) = (s[0], s[1].parse::<i64>().unwrap());
        let sens = (hex(s[2]) as u8, hex(s[3]) as u8);
        let mut h = Rec { answer: (hex(s[4]) as u8, hex(s[5]) as u8), ..Rec::default() };
        put(&mut m, 0x19_5E7A, &fill(seed, 0x5C));
        put(&mut m, 0x15_2A00, &fill(seed + 2, 0x34));
        for at in [0x19_17E4, 0x19_1834] {
            put(&mut m, at, b"c:\\dagger\\arena2\\\0");
        }
        for (at, v) in [(0x1A_49F4, FILES_AREA), (0x1A_4A00, FILES_AREA), (0x1A_49F8, DIRS_AREA), (0x1A_49FC, DIRS_AREA), (0x1A_4A08, 0)] {
            m.w32(at, v);
        }
        put(&mut m, FILES_AREA, &[0; 8]);
        put(&mut m, DIRS_AREA, &[0; 8]);
        let fname = match name {
            "default" => "controls.dat",
            "keys" => "keys.cfg",
            "subdir" => "sub\\ctl.dat",
            // the install's own BETAPLYR.DAT (Z.CFG's `controls`), read
            // through the DOS model from the game directory
            "real" => "betaplyr.dat",
            x => panic!("{x}"),
        };
        if name != "default" {
            put(&mut m, NAMEBUF, fname.as_bytes());
            m.w8(NAMEBUF + fname.len() as u32, 0);
            m.w32(controls::NAME, NAMEBUF);
        }
        if size >= 0 {
            let mut body = fill(seed + 1, size as usize);
            if size > 3 {
                body[2] = sens.0;
                body[3] = sens.1;
            }
            let fh = m.dos.create(&format!("c:\\dagger\\arena2\\{fname}")).unwrap();
            m.dos.write(fh, &body).unwrap();
            m.dos.close(fh).unwrap();
        }
        let r = common::run(&mut m, |m| controls::load(m, &mut h));
        let res = match r {
            Some(()) => "ok",
            None if m.exit_code.take().is_some() => "exit",
            None => "fault",
        };
        assert_eq!(res, p[4], "case {}", a[0]);
        assert_eq!(h.calls.join(" ; "), if p[2] == "-" { "" } else { p[2] }, "case {}", a[0]);
        if std::env::var("CONTROLS_DUMP").ok().as_deref() == Some(a[0]) {
            std::fs::write(std::env::var("CONTROLS_DUMP_TO").unwrap(), &m.mem[0x17_0000..0x1B_6000]).unwrap();
        }
        let dg = format!(
            "{:08x} {:08x} {:08x}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x15_2A00..0x15_2A34])
        );
        assert_eq!(dg, p[3], "case {} ({name} {size})", a[0]);
        n += 1;
    }
    assert_eq!(n, 620);
}
