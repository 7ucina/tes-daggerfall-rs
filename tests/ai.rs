//! The creatures' minds (61E9B, 61CBC, 615E0, 63512, 63846, 63FCF, 63ED8,
//! 6379A, 62700/62855, 62229, 6310D, 6328F, 631DD, 629F8/62B0A/62C15,
//! 62D57, 2F824, 80CF9, 63B47, 2682B, 8EA20) against the original
//! (harness/gen_ai.py).
use daggerfall::ai::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::{PoolWorld, fill, hex};

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    sight: Vec<u32>,
    block: Vec<u32>,
    col: Vec<[u32; 5]>,
    stale: Vec<u32>,
}

fn pop(v: &mut Vec<u32>) -> u32 {
    if v.is_empty() { 0 } else { v.remove(0) }
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }
}

impl AiHooks for Rec {
    fn heading(&mut self, _: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        let v = (x0 ^ z0 ^ x1 ^ z1) & 0x7FF;
        self.log("H", &[x0, z0, x1, z1, v]);
        v
    }
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move, flag: u32) {
        let mut a = vec![obj];
        a.extend(to.to);
        a.extend(to.turn);
        a.push(to.table);
        a.push(flag);
        self.log("C", &a);
        let [bits, fall, floor, surf, stuck] =
            if self.col.is_empty() { [0x10, 0, 0, 0, 0] } else { self.col.remove(0) };
        m.w16(0x19_6D64, (m.r16(0x19_6D64) & !0x13) | bits as u16);
        m.w32(0x19_5AB8, fall);
        m.w32(0x19_5C74, floor);
        m.w8(0x19_6277, surf as u8);
        if stuck == 0 {
            for (i, v) in to.to.into_iter().enumerate() {
                m.w32(obj + 7 + 4 * i as u32, v);
            }
        }
    }
    fn sight(&mut self, _: &mut Machine, a: u32, b: u32) -> u32 {
        let v = pop(&mut self.sight);
        self.log("V", &[a, b, v]);
        v
    }
    fn sound(&mut self, _: &mut Machine, id: u32, obj: u32, volume: u32) {
        self.log("S", &[id, obj, volume]);
    }
    fn block_at(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        let v = pop(&mut self.block);
        self.log("B", &[x, z, v]);
        v
    }
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut a = args.to_vec();
        if addr == 0x5_B107 || addr == 0x2_E914 {
            a.push(0);
        }
        self.log(&format!("{addr:x}"), &a);
        0
    }
    fn stale(&mut self, _: &mut Machine) -> u32 {
        pop(&mut self.stale)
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
    for line in common::vectors("ai.txt").lines() {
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
        let crs: Vec<u32> = (0..4).map(|_| pw.child(world, 0x300)).collect();
        let nb = list(ans["nb"]);
        let mut spells = Vec::new();
        for (&c, &k) in crs.iter().zip(&nb) {
            let bk = pw.child(c, 0x50);
            for _ in 0..k {
                spells.push(pw.child(bk, 0x59));
            }
        }
        for _ in 0..hex(ans["np"]) {
            spells.push(pw.child(player, 0x59));
        }
        for (k, &o) in [player].iter().chain(&crs).enumerate() {
            let b = fill(n * 8 + k as u64, 0x300);
            pw.m.mem[o as usize + 0x47..o as usize + 0x347].copy_from_slice(&b);
        }
        for (j, &s) in spells.iter().enumerate() {
            let b = fill(n * 64 + 8 + j as u64, 0x59);
            pw.m.mem[s as usize + 0x47..s as usize + 0x47 + 0x59].copy_from_slice(&b);
        }
        let m = &mut pw.m;
        for t in p[1].split(' ') {
            let f: Vec<&str> = t.split(':').collect();
            let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
            m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        let col = ans["col"]
            .split(',')
            .filter(|x| !x.is_empty())
            .map(|t| {
                let v: Vec<u32> = t.split('.').map(hex).collect();
                [v[0], v[1], v[2], v[3], v[4]]
            })
            .collect();
        let mut h = Rec {
            sight: list(ans["sight"]),
            block: list(ans["block"]),
            col,
            stale: list(ans["stale"]),
            ..Default::default()
        };
        let a = |i: usize| args[i];
        let got: Option<u32> = match op {
            "frame" => m.guard(|m| frame(m, &mut h)).flatten().map(|_| 0),
            "decide" => m.guard(|m| decide(m, &mut h, a(0), a(1), a(2), a(3))).flatten().map(|_| 0),
            "foe" => m.guard(|m| choose_foe(m, &mut h, a(0), a(1), a(2)) as u32),
            "chase" => {
                let r = m.guard(|m| chase(m, &mut h, a(0), a(1), a(2), a(3), args[4]));
                r.flatten().map(|_| 0)
            }
            "step" => m.guard(|m| step(m, &mut h, a(0), a(1), a(2))).flatten(),
            "slide" => m.guard(|m| slide(m, &mut h, a(0), a(1), a(2))).flatten(),
            "square" => m.guard(|m| square_up(m, &mut h, a(0), a(1))).flatten(),
            "octant" => m.guard(|m| octant(m, a(0), a(1))),
            "act" => m.guard(|m| act(m, &mut h, a(0), a(2))),
            "face" => m.guard(|m| face(m, a(0), a(1))),
            "noise" => m.guard(|m| noise(m, &mut h, a(0), a(1))).map(|_| 0),
            "hears" => m.guard(|m| hears(m, a(0), a(1), a(2), a(3))).flatten(),
            "takes" => m.guard(|m| takes_on(m, a(0))).flatten(),
            "aimed" => m.guard(|m| pick_spell(m, a(0), true)).flatten(),
            "touch" => m.guard(|m| pick_spell(m, a(0), false)).flatten(),
            "any" => m.guard(|m| any_spell(m, a(0))),
            "cast" => m.guard(|m| cast(m, &mut h, a(0), a(1))).flatten(),
            "knock" => m.guard(|m| knock_back(m, &mut h, a(0), a(1))).map(|_| 0),
            "gravity" => m.guard(|m| gravity(m, &mut h, a(0), a(1))).map(|_| 0),
            "fall" => m.guard(|m| fall_all(m, &mut h)).flatten().map(|_| 0),
            "settle" => m.guard(|m| settle(m, &mut h, a(0))).map(|_| 0),
            "child" => m.guard(|m| random_child(m, a(0), a(1) as u8)),
            _ => panic!("{op}"),
        };
        let o: Vec<&str> = p[3].splitn(2, ' ').collect();
        let res = o[0];
        if res == "fault" || res == "hang" {
            assert!(got.is_none(), "{line}");
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            assert!(got.is_some(), "{line}");
            let valued = ["foe", "step", "slide", "square", "octant", "act", "face", "hears", "takes", "aimed",
                          "touch", "any", "cast", "child"];
            if valued.contains(&op) {
                assert_eq!(got, Some(hex(res)), "{line}");
            }
            assert_eq!(h.calls.join(" ; "), if o[1] == "-" { "" } else { o[1] }, "{line}");
            let want = p[4].rsplitn(2, ' ').collect::<Vec<_>>();
            assert_eq!(pw.digests(), want[1], "{line}");
            assert_eq!(pw.m.r32(SEED), want[0].parse::<u32>().unwrap(), "{line}");
        }
        *kinds.entry(op.to_string()).or_insert(0) += 1;
        cases += 1;
    }
    assert!(cases >= 2500, "{cases} {kinds:?}");
}
