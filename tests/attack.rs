//! The player's attack, doors and stealing (733AD, 7425E, 1374D, 97488,
//! 73980, 73DF9, 73F5D, 99922, 13A00, 138E4, 40BCD, 72851, 62EF7, 63DDC)
//! against the original (harness/gen_attack.py).
use daggerfall::attack::*;
use daggerfall::combat::BlowHooks;
use daggerfall::damage::HitHooks;
use daggerfall::itemgen::NoItemHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::{PoolWorld, fill, fnv, hex};

const SCR: u32 = 0x3A_0000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
    seen: Vec<u32>,
    sight: Vec<u32>,
    hear: Vec<u32>,
    has: Vec<u32>,
    pick: (u32, u32),
    key: Vec<u32>,
    at: Vec<u32>,
    stale: Vec<u32>,
    /// The pick block: XnGine's planted record, and per 13F4B call the
    /// buffer's address and the two dwords the original's stack held
    /// there (13F4B then runs for real).
    real: Option<u32>,
    pbuf: Vec<(u32, u32, u32)>,
    /// 3D412's stale directory-size words in 287BD's name (a line's
    /// "dstale:"), in order
    dstale: Vec<u32>,
}


damage_hooks!(Rec);

fn pop(v: &mut Vec<u32>) -> u32 {
    if v.is_empty() { 0 } else { v.remove(0) }
}

impl Rec {
    /// through common::log: no calls after the machine stopped at a fault
    fn log(&mut self, m: &Machine, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        common::log(m, &mut self.calls, s);
    }
}

impl HitHooks for Rec {
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32) {
        self.log(m, "Z", &[target, table]);
    }
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32 {
        let v = pop(&mut self.has);
        self.log(m, "H", &[target, effect, v]);
        v
    }
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.log(m, "effect", &[attacker, target, effect]);
    }
    fn black_out(&mut self, m: &mut Machine, target: u32) {
        self.log(m, "B", &[target]);
    }
}

impl BlowHooks for Rec {
    // 2F72F, knock-back, runs for real
    fn wear(&mut self, m: &mut Machine, item: u32, dealt: i32) {
        self.log(m, "W", &[item, dealt as u32]);
    }
}

impl AttackHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let v = match addr {
            0x4_1347 => pop(&mut self.seen),
            0x2_3C72 => pop(&mut self.sight),
            0x6_328F => pop(&mut self.hear),
            0x4_2F0F => pop(&mut self.key),
            0xC_B381 => pop(&mut self.at),
            // 9A6D0 (the world's flag, for the front door): bit 3 of its
            // first argument, as the generator answers
            0x9_A6D0 => (args[0] >> 3) & 1,
            _ => {
                let tag = if addr == 0x2_F490 { "hurt".to_string() } else { format!("{addr:x}") };
                self.log(m, &tag, args);
                return 0;
            }
        };
        let mut a = args.to_vec();
        a.push(v);
        self.log(m, &format!("{addr:x}"), &a);
        v
    }
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        let v = (x0 ^ z0 ^ x1 ^ z1) & 0x7FF;
        self.log(m, "H", &[x0, z0, x1, z1, v]);
        v
    }
    fn pick(&mut self, m: &mut Machine) -> (u32, u32) {
        if self.real.is_none() {
            self.log(m, "pick", &[self.pick.0, self.pick.1]);
            return self.pick;
        }
        // AttackHooks' default, with the original's buffer and stack
        daggerfall::attack::cursor_pick(m, self)
    }
    fn pick_buffer(&mut self, _: &mut Machine) -> (u32, [u32; 2]) {
        let (out, s0, s1) = if self.pbuf.is_empty() { (0, 0, 0) } else { self.pbuf.remove(0) };
        (out, [s0, s1])
    }
    /// 12A608, logged as the generator's stub
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        let rec = self.real.unwrap_or(0);
        self.log(m, "spick", &[x, y, rec]);
        rec
    }
    fn ahead(&mut self, m: &mut Machine, h1: u32, h3: u32, len: u32) -> [u32; 3] {
        self.log(m, "A", &[h1, h3, len]);
        [h1.wrapping_mul(7).wrapping_add(len), h3.wrapping_sub(len), h1 ^ h3]
    }
    fn aim(&mut self, m: &mut Machine, from: u32, to: [u32; 3], out: u32) {
        self.log(m, "aim", &[from, to[0], to[1], to[2], out]);
        for (i, v) in [to[0] ^ to[1], to[1] ^ to[2], to[2] ^ to[0]].into_iter().enumerate() {
            m.w32(out + 4 * i as u32, v);
        }
    }
    fn stale(&mut self, _: &mut Machine) -> i32 {
        pop(&mut self.stale) as i32
    }
    // mark_place: 287BD for real (AttackHooks' default)
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        if self.dstale.is_empty() { m.r16(daggerfall::text::DIR_SIZE) } else { self.dstale.remove(0) as u16 }
    }
}

fn list(s: &str) -> Vec<u32> {
    s.split(',').filter(|x| !x.is_empty()).map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let low = pw.m.mem[..0x1_0000].to_vec();
    let mut cases = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors("attack.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let op = head[1];
        let args: Vec<u32> = head[2..].iter().filter(|s| !s.is_empty()).map(|s| hex(s)).collect();
        let ans: std::collections::HashMap<&str, &str> =
            p[2].split(' ').filter_map(|kv| kv.split_once(':')).collect();
        pw.restore();
        pw.m.mem[..0x1_0000].copy_from_slice(&low);
        let player = pw.player_sized(0x300);
        let world = pw.m.r32(common::WORLD);
        let _cam = pw.child(world, 0x80);
        let crs: Vec<u32> = (0..3).map(|_| pw.child(world, 0x300)).collect();
        let ppl: Vec<u32> = (0..2).map(|_| pw.child(world, 0x100)).collect();
        let _door = pw.child(world, 0x80);
        pw.item(&mut NoItemHooks, player, 3, hex(ans["wk"]));
        pw.item(&mut NoItemHooks, player, 0x1B, 3);
        pw.child(player, 0x6B);
        let mut bodies = vec![player];
        bodies.extend(&crs);
        bodies.extend(&ppl);
        for (k, &o) in bodies.iter().enumerate() {
            let size = if ppl.contains(&o) { 0x100 } else { 0x300 };
            let b = fill(n * 8 + k as u64, size);
            pw.m.mem[o as usize + 0x47..o as usize + 0x47 + size].copy_from_slice(&b);
        }
        pw.m.mem[SCR as usize..SCR as usize + 0x200].fill(0);
        let recs = fill(n * 8 + 7, 0xD0);
        pw.m.mem[SCR as usize + 0x100..SCR as usize + 0x1D0].copy_from_slice(&recs);
        let m = &mut pw.m;
        for t in p[1].split(' ') {
            let f: Vec<&str> = t.split(':').collect();
            let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
            m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        // a notes file planted for 287BD (gen_attack's note block: "note:NAME:HEX")
        if let Some(v) = p.iter().skip(5).find_map(|f| f.strip_prefix("note:")) {
            let (name, data) = v.split_once(':').unwrap();
            let b: Vec<u8> = (0..data.len()).step_by(2).map(|i| u8::from_str_radix(&data[i..i + 2], 16).unwrap()).collect();
            let fd = m.dos.create(&format!("\\DAGGER\\{}", name.to_uppercase())).unwrap();
            m.dos.write(fd, &b).unwrap();
            m.dos.close(fd).unwrap();
        }
        // TEXT.RSC opened for a TEXT.RSC-named house (gen_attack's " | rsc")
        if p.iter().skip(5).any(|f| *f == "rsc") {
            let name = SCR + 0x380;
            for (i, &b) in b"ARENA2\\TEXT.RSC\0".iter().enumerate() {
                m.w8(name + i as u32, b);
            }
            let fd = daggerfall::clib::open(m, name, 0x200, 0);
            m.w32(daggerfall::text::RSC_HANDLE, fd);
        }
        let (pf, po) = ans["pick"].split_once('.').unwrap();
        let (g, inf) = ans["dmg"].split_once('.').unwrap();
        let mut h = Rec {
            dmg: common::DmgAnswers { guards: hex(g), infected: hex(inf) },
            seen: list(ans["seen"]),
            sight: list(ans["sight"]),
            hear: list(ans["hear"]),
            has: list(ans["has"]),
            key: list(ans["key"]),
            at: list(ans["at"]),
            pick: (hex(pf), hex(po)),
            stale: list(ans["stale"]),
            real: ans.get("real").map(|v| hex(v)),
            dstale: p.iter().skip(5).find_map(|f| f.strip_prefix("dstale:")).map(list).unwrap_or_default(),
            pbuf: ans
                .get("pbuf")
                .filter(|v| **v != "-")
                .map(|v| {
                    v.split(',')
                        .map(|t| {
                            let f: Vec<u32> = t.split('.').map(hex).collect();
                            (f[0], f[1], f[2])
                        })
                        .collect()
                })
                .unwrap_or_default(),
            ..Default::default()
        };
        let got: Option<u32> = common::run(m, |m| match op {
            "swing" => swing(m, &mut h, args[0]).map(|_| 0),
            "door" => use_door(m, &mut h, args[0], args[1]).map(|_| 0),
            "steal" => steal(m, &mut h, args[0]).map(|_| 0),
            "arrow" => m.guard(|m| use_arrow(m, args[0])).flatten(),
            "loose" => loose_arrow(m, &mut h).map(|_| 0),
            "carrow" => creature_arrow(m, &mut h, args[0], args[1]).map(|_| 0),
            "near" => m.guard(|m| nearest(m, args[0], args[1], args[2])),
            "move" => m.guard(|m| set_moving(m, &mut h, args[0], args[1])),
            "key" => m.guard(|m| find_key(m, args[0], args[1], args[2])),
            "judge" => m.guard(|m| judge_lock(m, &mut h, args[0])).map(|_| 0),
            "about" => Some(creatures_about(m)),
            "shut" => in_shut_building(m),
            "turn" => {
                // the generator plants 5555h there first
                m.w32(args[2], 0x5555);
                let mut side = 0x5555;
                let v = turn(args[0], args[1], &mut side);
                m.w32(args[2], side);
                Some(v)
            }
            "frame" => weapon_frame(m, &mut h).map(|_| 0),
            "bow" => m.guard(|m| bow_frame(m, &mut h)).flatten().map(|_| 0),
            "start" => m.guard(|m| start_swing(m, &mut h, args[0])),
            "alert" => m.guard(|m| alert(m, &mut h, args[0])).map(|_| 0),
            _ => panic!("{op}"),
        });
        let o: Vec<&str> = p[3].splitn(2, ' ').collect();
        let res = o[0];
        // the files after 287BD ran (gen_attack.tail)
        let files_want = p.iter().skip(5).find_map(|f| f.strip_prefix("files:"));
        if res == "exit" {
            // a load in 287BD ended the game: the box, then the state
            assert!(got.is_none(), "{line}");
            assert_eq!(pw.m.exit_code, Some(10), "{line}");
        }
        if res == "hang" {
            // out of budget anywhere in the original: result only
            assert!(got.is_none(), "{line}");
            assert_eq!(pw.m.exit_code, None, "{line}");
        } else {
            if res == "fault" {
                // compared like an ok line: the port must reach the
                // original's faulting access with the same writes and calls
                assert!(got.is_none(), "{line}");
                assert!(pw.m.latched(), "a None that isn't a latched fault: {line}");
                assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
            } else if res != "exit" {
                assert!(got.is_some(), "{line}");
            }
            if res != "fault" && ["arrow", "near", "move", "key", "about", "shut", "turn"].contains(&op) {
                assert_eq!(got, Some(hex(res)), "{line}");
            }
            let want = p[4].rsplitn(2, ' ').collect::<Vec<_>>();
            let digest = format!("{} {:08x}", pw.digests(), fnv(&pw.m.mem[SCR as usize..SCR as usize + 0x100]));
            assert_eq!(digest, want[1], "{line}");
            assert_eq!(pw.m.r32(SEED), want[0].parse::<u32>().unwrap(), "{line}");
            assert_eq!(h.calls.join(" ; "), if o[1] == "-" { "" } else { o[1] }, "{line}");
            if let Some(want) = files_want {
                let files: Vec<String> = pw
                    .m
                    .dos
                    .written_files()
                    .iter()
                    .map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v)))
                    .collect();
                assert_eq!(format!("{:08x}", fnv(files.join("\n").as_bytes())), want, "files: {line}");
            }
        }
        *kinds.entry(op.to_string()).or_insert(0) += 1;
        cases += 1;
    }
    assert!(cases >= 1800, "{cases} {kinds:?}");
}
