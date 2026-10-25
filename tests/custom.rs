//! custom.c / generate.c against the original (harness/gen_custom.py).
use std::collections::VecDeque;

use daggerfall::custom::*;
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const DG: (u32, usize) = (0x17_0000, 0x4_4000);
const CLASS_REC: u32 = 0x30_0000;
const PLAYER_REC: u32 = 0x30_1000;
const WORK_AREA: u32 = 0x31_0000;
const DESC: (u32, usize) = (WORK_AREA + 55000, 0x1000);
const SCREEN_BUF: u32 = 0x32_0000;
const BACK: u32 = 0x33_0000;
const PICS: u32 = 0x34_0000;

/// A recorder of the hooks (the calls in the line's format, the scripted
/// menu choices and mouse buttons); then the per-frame input's override,
/// if any.
macro_rules! recorder {
    ($name:ident $(, { $($frame:tt)* })?) => {
        #[derive(Default)]
        struct $name {
            calls: Vec<String>,
            polls: VecDeque<i32>,
            buttons: VecDeque<u8>,
        }

        impl $name {
            fn log(&mut self, s: String) {
                self.calls.push(s);
            }
        }

        impl CustomHooks for $name {
            $($($frame)*)?
            fn message(&mut self, _: &mut Machine, id: u32, kind: u32) {
                self.log(format!("M {id:x} {kind:x}"));
            }
            fn open_menu(&mut self, _: &mut Machine, list: u32) {
                self.log(format!("O {list:x}"));
            }
            fn poll_menu(&mut self, _: &mut Machine) -> u32 {
                let v = self.polls.pop_front().unwrap_or(0) as u32;
                self.log(format!("P {v:x}"));
                v
            }
            fn input(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
                // the input's callees: logged as the address and its arguments,
                // answered 0 (harness/gen_custom.py's input stubs)
                let mut s = format!("{addr:x}");
                for a in args {
                    s += &format!(" {a:x}");
                }
                common::log(m, &mut self.calls, s);
                0
            }
            fn mouse(&mut self, m: &mut Machine) {
                let v = self.buttons.pop_front().unwrap_or(0);
                self.log(format!("K {v:x}"));
                m.w8(MOUSE_BUTTONS, v);
            }
            fn cursor(&mut self, _: &mut Machine, x: i32, y: i32) {
                self.log(format!("C {:x} {:x}", x as u32, y as u32));
            }
            fn hide_mouse(&mut self, _: &mut Machine) {
                self.log("H".into());
            }
            fn show_mouse(&mut self, _: &mut Machine) {
                self.log("S".into());
            }
            fn font(&mut self, _: &mut Machine, n: u32) {
                self.log(format!("T {n:x}"));
            }
            fn blit(&mut self, _: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
                self.log(format!("B {x:x} {y:x} {w:x} {h:x} {src:x}"));
            }
            fn blit_keyed(&mut self, _: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
                self.log(format!("Q {x:x} {y:x} {w:x} {h:x} {src:x}"));
            }
            fn text(&mut self, _: &mut Machine, s: u32, x: i32, y: i32) {
                self.log(format!("X {s:x} {:x} {:x} 0 0", x as u32, y as u32));
            }
            fn present(&mut self, _: &mut Machine) {
                self.log("R".into());
            }
            fn load_file(&mut self, _: &mut Machine, name: u32, dest: u32) -> u32 {
                self.log(format!("L {name:x} {dest:x}"));
                dest
            }
            fn save_class(&mut self, _: &mut Machine) {
                self.log("W".into());
            }
            fn sound(&mut self, _: &mut Machine, n: u32) {
                self.log(format!("D {n:x}"));
            }
            fn flip(&mut self, _: &mut Machine, src: u32, line: u32) {
                self.log(format!("V {src:x} {line:x}"));
            }
        }
    };
}

// custom.txt: 425F2 is the generator's stub, logged 'F'
recorder!(Rec, {
    fn frame(&mut self, _: &mut Machine) -> Option<()> {
        self.log("F".into());
        Some(())
    }
});
// custominput.txt: the trait's default, the real 425F2
recorder!(Real);

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digests(m: &Machine) -> String {
    [DG, (CLASS_REC, 0x4A), (PLAYER_REC, 0x400), DESC, (SCREEN_BUF, 64000)]
        .iter()
        .map(|&(a, n)| format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n])))
        .collect::<Vec<_>>()
        .join(" ")
}

fn ints<T: std::str::FromStr>(s: &str) -> VecDeque<T>
where
    T::Err: std::fmt::Debug,
{
    if s == "-" { VecDeque::new() } else { s.split(',').map(|v| v.parse().unwrap()).collect() }
}

/// Run the routine at `addr` with the case's registers; Some(ret) for the
/// routines that return a value, None for a fault.
fn dispatch(m: &mut Machine, h: &mut impl CustomHooks, addr: u32, eax: u32, edx: u32, ebx: u32) -> Option<Option<u32>> {
    let void = Some(None);
    match addr {
        0x54DC5 => difficulty(m).map(|v| Some(v as u32)),
        0x551B1 => {
            apply_advantage(m, eax as i32, edx);
            void
        }
        0x553B2 => {
            apply_disadvantage(m, eax as i32, edx);
            void
        }
        0x549DB => Some(Some(drop_duplicate(m, eax as i32) as u32)),
        0x555E5 => Some(Some(conflicts(m, eax as i32, edx as i32, ebx) as u32)),
        0x5400B => {
            raise_attribute(m);
            void
        }
        0x54082 => {
            lower_attribute(m);
            void
        }
        0x9190C => {
            step_attribute(m, eax as i32);
            void
        }
        0x5425C => {
            set_reputation(m, eax as i32);
            void
        }
        0x543F9 => {
            close_reputations(m, h);
            void
        }
        0x539D2 => {
            accept(m, h);
            void
        }
        0x55748 => describe(m).map(Some),
        0x550D6 => {
            remove_special(m, h);
            void
        }
        0x54526 => specials_page(m, h).map(|_| None),
        0x52DC3 => {
            new_class(m, h);
            void
        }
        0x9063D => {
            start_generation(m, h);
            void
        }
        0x91A99 => {
            roll_attributes(m, h);
            void
        }
        0x91C91 => {
            save_roll(m);
            void
        }
        0x91BFB => {
            restore_roll(m);
            void
        }
        0x91B80 => {
            select_rolled_attribute(m, eax as i32);
            void
        }
        0x54F81 => {
            more_hit_points(m);
            void
        }
        0x54FC8 => {
            fewer_hit_points(m);
            void
        }
        0x53E83 => {
            select_attribute(m, eax as i32);
            void
        }
        0x53DE6 => {
            advantages_page(m);
            void
        }
        0x53E24 => {
            disadvantages_page(m);
            void
        }
        0x53E62 => {
            reputations_page(m);
            void
        }
        0x54AAF => {
            main_page(m, h);
            void
        }
        0x54D75 => {
            end_pick(m);
            void
        }
        0x54AE0 => {
            open_pick(m, h);
            void
        }
        a if (0x53B51..=0x53D77).contains(&a) && (a - 0x53B51) % 0x32 == 0 => {
            pick_skill(m, h, (a - 0x53B51) / 0x32).map(|_| None)
        }
        _ => panic!("no port for {addr:x}"),
    }
}

/// The routine and registers each kind's generator loop used (the line
/// keeps only what the port needs: the address comes from the kind and
/// the arguments).
struct Case<'a> {
    kind: &'a str,
    seed: u32,
    specials: Vec<u8>,
    counts: [u8; 2],
    args: Vec<(u32, u32, u32)>,
}

fn setup(m: &mut Machine, dgroup: &[u8], c: &Case) {
    // (custominput.txt: the pool world's restore put DGROUP back)
    if !dgroup.is_empty() {
        put(m, DG.0, dgroup);
    }
    let s = c.seed as u64 * 16;
    put(m, CLASS_REC, &fill(s + 1, 0x4A));
    put(m, PLAYER_REC, &fill(s + 2, 0x400));
    put(m, DESC.0, &fill(s + 5, DESC.1));
    put(m, SCREEN_BUF, &vec![0; 64000]);
    put(m, BACK, &fill(s + 3, 64000));
    put(m, PICS, &fill(s + 4, 0x400));
    m.w32(CLASS, CLASS_REC);
    m.w32(PLAYER, PLAYER_REC);
    m.w32(WORK, WORK_AREA);
    m.w32(SCREEN, SCREEN_BUF);
    m.w32(0x19_0DF4, BACK);
    for (k, a) in [0x19_0E00u32, 0x19_0DFC, 0x19_0DEC, 0x19_0DE4].iter().enumerate() {
        m.w32(*a, PICS + k as u32 * 0x100);
    }
    put(m, SPECIALS, &c.specials);
    m.w8(COUNT, c.counts[0]);
    m.w8(COUNT + 1, c.counts[1]);
    m.w32(daggerfall::random::SEED, c.seed);
    for &(a, size, v) in &c.args {
        match size {
            1 => m.w8(a, v as u8),
            2 => m.w16(a, v as u16),
            _ => m.w32(a, v),
        }
    }
}

#[test]
fn custom_class_matches_original() {
    let Some(mut m) = common::machine() else { return };
    let dgroup = m.mem[DG.0 as usize..DG.0 as usize + DG.1].to_vec();
    let (mut cases, mut faults) = (0, 0);
    for line in common::vectors("custom.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let f: Vec<&str> = p[0].split(' ').collect();
        let c = Case {
            kind: f[0],
            seed: hex(f[2]),
            specials: (0..0x1C).map(|i| u8::from_str_radix(&f[3][2 * i..2 * i + 2], 16).unwrap()).collect(),
            counts: [hex(f[4]) as u8, hex(f[5]) as u8],
            args: if f[6] == "-" {
                vec![]
            } else {
                f[6].split(',')
                    .map(|a| {
                        let v: Vec<&str> = a.split(':').collect();
                        (hex(v[0]), v[1].parse().unwrap(), hex(v[2]))
                    })
                    .collect()
            },
        };
        let regs: Vec<u32> = f[7..].iter().map(|v| hex(v)).collect();
        let addr = regs[0];
        let (sp, bt) = p[1].split_once(" ; ").unwrap();
        setup(&mut m, &dgroup, &c);
        let mut h = Rec { polls: ints(sp), buttons: ints(bt), ..Default::default() };
        let r = dispatch(&mut m, &mut h, addr, regs[1], regs[2], regs[3]);
        let what = format!("{} case {} ({line})", c.kind, f[1]);
        match r {
            None => {
                assert_eq!(p[2], "fault", "{what}: port faulted");
                assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                // the calls and memory up to the fault
                assert_eq!(h.calls.join(" ; "), p[4], "{what}: calls");
                assert_eq!(digests(&m), p[3], "{what}: memory at the fault");
                faults += 1;
            }
            Some(ret) => {
                assert_ne!(p[2], "fault", "{what}: original faulted");
                if let Some(v) = ret {
                    assert_eq!(format!("{v:x}"), p[2], "{what}: return");
                }
                assert_eq!(h.calls.join(" ; "), p[4], "{what}: calls");
                assert_eq!(digests(&m), p[3], "{what}: memory");
            }
        }
        cases += 1;
    }
    assert!(cases > 3000, "{cases} cases");
    eprintln!("{cases} cases, {faults} faults");
}

fn parse_case<'a>(f: &[&'a str]) -> Case<'a> {
    Case {
        kind: f[0],
        seed: hex(f[2]),
        specials: (0..0x1C).map(|i| u8::from_str_radix(&f[3][2 * i..2 * i + 2], 16).unwrap()).collect(),
        counts: [hex(f[4]) as u8, hex(f[5]) as u8],
        args: if f[6] == "-" {
            vec![]
        } else {
            f[6].split(',')
                .map(|a| {
                    let v: Vec<&str> = a.split(':').collect();
                    (hex(v[0]), v[1].parse().unwrap(), hex(v[2]))
                })
                .collect()
        },
    }
}

/// The custom screens' menus with the real per-frame input 425F2 on a
/// pool world (harness/gen_custominput.py): the player, a spellbook with
/// one spell, maybe a held spell, then the case's class state and the
/// input's state.
#[test]
fn custom_input_matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let (mut cases, mut faults) = (0, 0);
    for line in common::vectors("custominput.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let f: Vec<&str> = p[0].split(' ').collect();
        let c = parse_case(&f);
        let addr = hex(f[7]);
        let objs: Vec<u32> = p[6].split(' ').map(hex).collect();
        pw.restore();
        let player = pw.player();
        let book = pw.child(player, 0x70);
        let bspell = pw.child(book, 0x59);
        assert_eq!([player, book, bspell], objs[..3], "objects");
        if objs[3] != 0 {
            let held = pw.child(player, 0x59);
            assert_eq!(held, objs[3], "held spell");
            pw.m.w8(held, 9);
        }
        if objs[4] != 0 {
            // a lycanthropy (kind 0Bh; its record's first byte is a poke)
            let dis = pw.child(player, 0x59);
            assert_eq!(dis, objs[4], "disease");
            pw.m.w8(dis, 0xB);
        }
        let m = &mut pw.m;
        setup(m, &[], &c);
        for w in p[5].split(' ') {
            let v: Vec<&str> = w.split(':').collect();
            let (a, size, val) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
            match size {
                1 => m.w8(a, val as u8),
                2 => m.w16(a, val as u16),
                _ => m.w32(a, val),
            }
        }
        let (sp, bt) = p[1].split_once(" ; ").unwrap();
        let mut h = Real { polls: ints(sp), buttons: ints(bt), ..Default::default() };
        let r = common::run(m, |m| dispatch(m, &mut h, addr, 0, 0, 0));
        let what = format!("{} case {} ({line})", c.kind, f[1]);
        let digs = format!(
            "{} {:08x} {:x} {:08x} {:08x}",
            digests(m),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            m.dpmi_top,
            fnv(&m.mem[0x14_2308..0x14_2308 + 0x300]),
            fnv(&m.mem[0x12_AC00..0x12_AC00 + 0x1000])
        );
        let (out, ret) = p[2].split_once(' ').unwrap();
        match out {
            "hang" => {
                assert_eq!(r, None, "{what}: the original ran out of steps");
                continue;
            }
            "exit" => {
                assert_eq!(r, None, "{what}: the original ended the game");
                assert_eq!(m.exit_code, Some(10), "{what}: exit code");
            }
            "fault" => {
                assert_eq!(r, None, "{what}: the original faulted");
                assert_eq!(m.exit_code, None, "{what}: the port ended the game where the original faulted");
                faults += 1;
            }
            _ => {
                let v = r.unwrap_or_else(|| panic!("{what}: the port stopped"));
                if let Some(v) = v {
                    assert_eq!(format!("{v:x}"), ret, "{what}: return");
                }
            }
        }
        assert_eq!(h.calls.join(" ; "), if p[4] == "-" { "" } else { p[4] }, "{what}: calls");
        assert_eq!(digs, p[3], "{what}: memory");
        cases += 1;
    }
    assert!(cases > 250, "{cases} cases");
    eprintln!("{cases} cases, {faults} faults");
}
