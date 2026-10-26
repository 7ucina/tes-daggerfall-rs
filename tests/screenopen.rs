//! Opening and closing the character sheet (3B1F3, 3B436) and the
//! logbook (6A683, 6A852) against the original
//! (harness/gen_screenopen.py).
use daggerfall::charsheet::{self, SheetOpenHooks};
use daggerfall::logbook::{self, LogOpenHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const PLAYER: u32 = 0x1F0_0000;
const CLASS: u32 = 0x1F0_1000;
const LOADS: u32 = 0x1F1_0000;
const SLOT: u32 = 0x100;

struct Rec {
    calls: Vec<String>,
    key: u32,
    /// 6CB53's answers, as the vector logs them.
    loads: Vec<u32>,
}

impl SheetOpenHooks for Rec {
    fn key(&mut self, m: &mut Machine, a: u32) -> u32 {
        common::log(m, &mut self.calls, format!("42f0f {a:x}"));
        self.key
    }
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        let at = if self.loads.is_empty() { 0 } else { self.loads.remove(0) };
        common::log(m, &mut self.calls, format!("6cb53 {name:x} 0 {at:x}"));
        at
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        common::log(m, &mut self.calls, format!("69938 {sound:x} {source:x} {volume:x}"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("3ec2a {text:x} {flag:x}"));
    }
    fn release_key(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "release".into());
        m.w8(0x14_2309, 0);
    }
}

impl LogOpenHooks for Rec {
    fn key(&mut self, m: &mut Machine, a: u32) -> u32 {
        SheetOpenHooks::key(self, m, a)
    }
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        SheetOpenHooks::load(self, m, name)
    }
    fn gather(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "6aba8".into());
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        SheetOpenHooks::sound(self, m, sound, source, volume)
    }
    fn release_key(&mut self, m: &mut Machine) {
        SheetOpenHooks::release_key(self, m)
    }
    fn back(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "6b0ed".into());
    }
    fn sheet(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "3b1f3 1".into());
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    // the pictures' heap blocks, made once after boot (gen_sheetopen.BLOCKS)
    for _ in 0..3 {
        daggerfall::heap::alloc(&mut m, 0x40, 0x17_0C67, 0x99);
    }
    let mut cases = 0;
    for line in common::vectors("screenopen.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, op, forced) = (hex(a[1]), hex(a[2]) as u64, a[3], hex(a[4]));
        put(&mut m, PLAYER, &fill(seed ^ 1, 0x200));
        put(&mut m, CLASS, &fill(seed ^ 2, 0x40));
        put(&mut m, LOADS, &fill(seed ^ 3, 3 * SLOT as usize));
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (at, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(at + k, (v >> (8 * k)) as u8);
            }
        }
        let loads = f[3]
            .split(" ; ")
            .filter_map(|c| c.strip_prefix("6cb53 "))
            .map(|c| hex(c.split(' ').nth(2).unwrap()))
            .collect();
        let mut h = Rec { calls: Vec::new(), key: hex(f[2]), loads };
        let got = common::run(&mut m, |m| match op {
            "open" => charsheet::open(m, &mut h, forced),
            "close" => charsheet::close(m, &mut h),
            "logopen" => logbook::open(m, &mut h, forced),
            _ => logbook::key(m, &mut h),
        });
        let result = match got {
            Some(v) => format!("ok {v:x}"),
            None if m.latched() => "fault".into(),
            None if m.exit_code.is_some() => "exit".into(),
            None => "stop".into(),
        };
        if let Some(msg) = m.unhooked_fatal {
            common::log(&m, &mut h.calls, format!("E {msg:x}"));
        }
        assert_eq!(result, f[4], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[3], "calls, case {n}");
        let dig: Vec<String> = [
            &m.mem[0x17_0000..0x1B_0000],
            &m.mem[0x100_0000..m.dpmi_top as usize],
            &m.mem[PLAYER as usize..PLAYER as usize + 0x200],
            &m.mem[LOADS as usize..(LOADS + 3 * SLOT) as usize],
        ]
        .iter()
        .map(|b| format!("{:08x}", fnv(b)))
        .collect();
        assert_eq!(dig.join(" "), f[5], "digests, case {n}: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 670);
}
