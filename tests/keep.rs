//! What an area keeps between visits and a house's front door against the
//! original (harness/gen_keep.py): each case's world built on a
//! pool-backed session from the steps in its line, then one routine run.
use daggerfall::archive::ArchiveHooks;
use daggerfall::enter::EnterHooks;
use daggerfall::keep;
use daggerfall::machine::Machine;
use daggerfall::map::RegionHooks;
mod common;
use common::{fill, fnv, hex, PoolWorld};

const SCRATCH: u32 = 0x3C_0000;
const COPY: u32 = 0x3D_0000;

struct Rec {
    calls: Vec<String>,
    rets: [u32; 3],
    /// 3D412's stale size words, in call order (gen_keep's aim block 2);
    /// None: the port's own slot, as the earlier lines were made
    stale: Option<std::collections::VecDeque<u16>>,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("E {msg:x}"));
    }
}

impl daggerfall::text::TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        unreachable!("2CE9E {name:x} {kind:x} {other:x}")
    }
    fn building_npc(&mut self, _: &mut Machine, building: u32) -> u32 {
        self.call_q(building)
    }
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        match &mut self.stale {
            Some(q) => q.pop_front().expect("more 3D412 calls than the line's stale words"),
            None => m.r16(0x3E_8C00),
        }
    }
}

impl Rec {
    /// 342E3 as the line answers it (logged as gen_keep's 'Q').
    fn call_q(&mut self, building: u32) -> u32 {
        self.calls.push(format!("Q {building:x} {:x}", self.rets[1]));
        self.rets[1]
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, _: &mut Machine) {
        unreachable!("86314")
    }
    fn load_region(&mut self, _: &mut Machine, region: u32) {
        unreachable!("1DF7F {region:x}")
    }
}

impl EnterHooks for Rec {
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (tag, ret) = match addr {
            0x7_CBA1 => ("MSG", None),
            0x3_F09F => ("BOX", None),
            0x6_9D36 => ("SND", None),
            0x7_6CF7 => ("CF7", None),
            0x6_0430 => ("MAG", None),
            0x6_077F => ("ART", None),
            0x5_F75B => ("BOOK", None),
            0x4_0C87 => ("G", None),
            0x1_38E4 => ("J", None),
            0x6_9938 => ("S", None),
            0x7_0370 => ("REP", None),
            0x9_A6D0 => ("FL", Some(self.rets[0])),
            0x3_42E3 => ("Q", Some(self.rets[1])),
            0x4_1347 => ("SEEN", Some(self.rets[2])),
            a => panic!("unexpected call {a:x}"),
        };
        let mut s = tag.to_string();
        for a in args {
            s += &format!(" {a:x}");
        }
        if let Some(v) = ret {
            s += &format!(" {v:x}");
        }
        self.calls.push(s);
        ret.unwrap_or(0)
    }
}

/// gen_keep.build: the plain steps, then the automap marks ('m'), the
/// shelf's old stock ('s') and the automap pointer ('A') in order; the
/// objects made.
fn build(pw: &mut PoolWorld, steps: &str) -> Vec<u32> {
    let mut objs = vec![pw.m.r32(common::WORLD)];
    let steps: Vec<Vec<&str>> = steps.split(' ').map(|s| s.split(':').collect()).collect();
    for s in steps.iter().filter(|s| !matches!(s[0], "m" | "s" | "A")) {
        if s[0] == "N" || s[0] == "S" {
            let bytes: Vec<u8> = (0..s[2].len() / 2).map(|i| u8::from_str_radix(&s[2][2 * i..2 * i + 2], 16).unwrap()).collect();
            let m = &mut pw.m;
            if s[0] == "N" {
                let f = m.dos.create(&format!("\\DAGGER\\{}", s[1].to_uppercase())).unwrap();
                m.dos.write(f, &bytes).unwrap();
                m.dos.close(f).unwrap();
            } else {
                let at = hex(s[1]) as usize;
                m.mem[at..at + bytes.len()].copy_from_slice(&bytes);
                m.mem[at + bytes.len()] = 0;
            }
            continue;
        }
        if s[0] == "F" {
            let data = fill(hex(s[2]) as u64, hex(s[3]) as usize);
            let m = &mut pw.m;
            let f = m.dos.create(&format!("\\DAGGER\\{}", s[1].to_uppercase())).unwrap();
            m.dos.write(f, &data).unwrap();
            m.dos.close(f).unwrap();
            continue;
        }
        let a: Vec<u32> = s[1..].iter().map(|x| hex(x)).collect();
        match s[0] {
            "p" => {
                let p = pw.player_sized(a[0]);
                objs.push(p);
            }
            "c" => {
                let o = pw.child(objs[a[0] as usize], a[1]);
                pw.m.w8(o, a[2] as u8);
                pw.m.w32(o + 0x1F, a[3]);
                objs.push(o);
            }
            "x" => pw.m.w32(objs[a[0] as usize] + a[1], a[2]),
            "y" => pw.m.w16(objs[a[0] as usize] + a[1], a[2] as u16),
            "z" => pw.m.w8(objs[a[0] as usize] + a[1], a[2] as u8),
            "o" => pw.m.w32(a[0], objs[a[1] as usize] + a[2]),
            "w" => pw.m.w32(a[0], a[1]),
            "h" => pw.m.w16(a[0], a[1] as u16),
            "b" => pw.m.w8(a[0], a[1] as u8),
            "f" => {
                let b = fill(a[1] as u64, a[2] as usize);
                pw.m.mem[a[0] as usize..a[0] as usize + b.len()].copy_from_slice(&b);
            }
            k => panic!("step {k}"),
        }
    }
    for s in steps.iter().filter(|s| matches!(s[0], "m" | "s" | "A")) {
        if s[0] == "A" {
            let n = hex(s[1]) as usize;
            let v = if n == 0 { 0 } else { objs[n] };
            pw.m.w32(keep::AUTOMAP, v);
        } else if s[0] == "m" {
            let o = objs[hex(s[1]) as usize] + 0x47;
            let b = fill(hex(s[2]) as u64, 0x2800);
            pw.m.mem[o as usize..o as usize + 0x2800].copy_from_slice(&b);
        } else {
            let c = pw.child(keep::SHELF, 0x40);
            pw.m.w32(c + 0x1F, hex(s[1]));
        }
    }
    objs
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("keep.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if p[4] == "hang" {
            // the original walks the world while moving its things into a
            // holder inside it (7FA4B with the area named by its own id)
            *seen.entry("hang".to_string()).or_insert(0) += 1;
            continue;
        }
        pw.restore();
        pw.m.mem[0..0x100].fill(0);
        pw.m.mem[SCRATCH as usize..SCRATCH as usize + 0x2000].fill(0);
        pw.m.mem[COPY as usize..COPY as usize + 50000].fill(0);
        let objs = build(&mut pw, p[1]);
        let op: Vec<&str> = p[2].split(' ').collect();
        let args: Vec<u32> = if op[1] == "-" { vec![] } else { op[1].split(',').map(hex).collect() };
        let rets = [hex(op[2]), hex(op[3]), hex(op[4])];
        // aim block 2's lines end in 3D412's stale size words
        let stale = p.get(7).map(|f| {
            if *f == "-" { std::collections::VecDeque::new() } else { f.split(',').map(|v| hex(v) as u16).collect() }
        });
        let mut h = Rec { calls: Vec::new(), rets, stale };
        let m = &mut pw.m;
        let r = match op[0] {
            "keep" => m.guard(keep::keep),
            "restore" => m.guard(keep::restore),
            "mark" => m.guard(keep::mark_seen),
            "load" => m.guard(keep::load_automap),
            "sky" => m.guard(|m| {
                keep::sky(m);
                Some(())
            }),
            "door" => m.guard(|m| keep::front_door(m, &mut h, args[0])),
            "grid" => m.guard(|m| {
                keep::grid_flats(m);
                Some(())
            }),
            "grid2" => m.guard(|m| {
                keep::grid_people(m);
                Some(())
            }),
            "mark1" => m.guard(|m| {
                keep::mark_one(m, objs[args[0] as usize]);
                Some(())
            }),
            "amap" => m.guard(|m| {
                keep::automap_buffer(m);
                Some(())
            }),
            "fresh" => m.guard(|m| {
                keep::mark_location(m, args[0], args[1]);
                Some(())
            }),
            "shops" => m.guard(|m| {
                let world = m.r32(common::WORLD);
                daggerfall::object::post_order(m, world, &mut |m, o| {
                    keep::send_home(m, o);
                    0
                });
                Some(())
            }),
            "defer" => m.guard(keep::deferred),
            "note" => m.guard(|m| keep::mark_place(m, &mut h, objs[args[0] as usize], args[1])),
            "note2" => m.guard(|m| {
                keep::mark_place(m, &mut h, objs[args[0] as usize], args[1])?;
                keep::mark_place(m, &mut h, objs[args[0] as usize], args[1])
            }),
            o => panic!("op {o}"),
        }
        .flatten();
        let res = match r {
            Some(()) => "ok",
            None if m.exit_code == Some(10) => {
                h.calls.push("X".to_string());
                "exit"
            }
            None => "fault",
        };
        *seen.entry(format!("{} {}", op[0], res)).or_insert(0) += 1;
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls: {line:.300}");
        assert_eq!(res, p[4], "result: {line:.300}");
        if res == "fault" {
            continue;
        }
        let m = &pw.m;
        let d = format!(
            "{} {:08x} {:08x} {:08x} {:08x}",
            pw.digests(),
            fnv(&m.mem[SCRATCH as usize..SCRATCH as usize + 0x2000]),
            fnv(&m.mem[COPY as usize..COPY as usize + 50000]),
            fnv(&m.mem[0xC_2BB8..0xC_2BB8 + 0x81]),
            fnv(&m.mem[0..0x100])
        );
        assert_eq!(d, p[5], "digests: {line:.300}");
        if let Some(q) = &h.stale {
            assert!(q.is_empty(), "fewer 3D412 calls than the line's stale words: {line:.300}");
        }
        if let Some(want) = p.get(6) {
            let files: Vec<String> =
                m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v))).collect();
            assert_eq!(format!("{:08x}", fnv(files.join("\n").as_bytes())), *want, "files: {line:.300}");
        }
    }
    eprintln!("{seen:?}");
    assert!(seen.values().sum::<i32>() > 2000);
    assert!(seen.get("hang").copied().unwrap_or(0) < 10);
}
