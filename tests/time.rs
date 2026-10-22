//! tamriel.c's time passing against the original (harness/gen_time.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::time::*;
mod common;
use common::{FACTREE_BASE, FACTREE_MAX, FACTREE_SIZE, hex};

const PLAYER_OBJ: u32 = 0x30_0000;
const PLAYER_REC: u32 = 0x30_1000;
const CRE: u32 = 0x30_2000;
/// The player's first child when the case gives it one.
const KID: u32 = CRE + 0x300;
const SIZE: usize = 0x400;

struct Rec {
    log: Vec<String>,
    die: i64,
    region: u32,
}

impl TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        if self.log.len() as i64 == self.die {
            m.w32(DEATH, 0xFFFF_FFFF);
        }
        self.log.push(s);
        if addr == 0x1_FFF1 { self.region } else { 0 }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = Machine::new(&img);
    let mut m = Machine::new(&img);
    let mut cases = 0;
    for line in common::vectors("time.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&base.mem[0x17_0000..0x1B_6000]);
        for (k, a) in [PLAYER_OBJ, PLAYER_REC, CRE].into_iter().enumerate() {
            m.mem[a as usize..a as usize + SIZE].copy_from_slice(&common::fill(n * 4 + k as u64, SIZE));
        }
        let o: Vec<u32> = p[1].split(' ').map(hex).collect();
        let (clock, minutes, region) = (o[0], o[1], o[5]);
        m.w32(0x19_5BF4, clock);
        m.w8(0x19_62A4, o[2] as u8);
        m.w8(0x19_62A5, o[3] as u8);
        m.w32(0x1A_A698, o[4]);
        let cres = &o[24..];
        m.w32(0x19_5B14, cres.len() as u32);
        for (i, &c) in cres.iter().enumerate() {
            m.w32(0x19_0504 + 4 * i as u32, c);
        }
        m.w32(0x19_5AA0, PLAYER_OBJ);
        m.w32(0x19_5BE0, PLAYER_REC);
        m.w8(0x19_6268, region as u8);
        m.w16(0x18_F08C + 0x50 * region + 2, o[6] as u16);
        m.w8(0x18_F08C + 0x50 * region + 1, o[7] as u8);
        m.w8(0x19_6274, o[8] as u8);
        m.w32(SEED, o[9]);
        m.w32(0x46C, o[12]);
        m.w32(0x19_5C40, o[13]);
        m.w8(0x19_40D8, o[14] as u8);
        m.w8(0x19_40D9, o[15] as u8);
        m.w8(0x18_7CA8, o[16] as u8);
        m.w16(PLAYER_REC + 0x40, o[17] as u16);
        match o[18] {
            0 => m.w32(PLAYER_OBJ + 0x3F, 0),
            1 => {
                m.w32(PLAYER_OBJ + 0x3F, KID);
                m.w8(KID, 0xB);
                m.w32(KID + 0x37, 0);
                m.w8(KID + 0x47, o[19] as u8);
            }
            _ => {}
        }
        m.w8(PLAYER_REC + 0x43, o[20] as u8);
        if o[21] != 0 {
            m.mem[PLAYER_REC as usize + 0x16F..PLAYER_REC as usize + 0x16F + 4 * 0x1B].fill(0);
        }
        m.w8(0x19_627F, o[22] as u8);
        common::faction_tree(&mut m, if p[4] == "-" { "" } else { p[4] });
        let mut h = Rec { log: Vec::new(), die: o[10] as i32 as i64, region: o[11] };
        let res = if head[0] == "pass" { pass_minutes(&mut m, &mut h, minutes) } else { real_time(&mut m, &mut h) };
        let r: Vec<&str> = p[2].split(' ').collect();
        assert_eq!(res.map(|_| "ok").unwrap_or("fault"), r[0], "{line}");
        let joined = h.log.join("\n");
        assert_eq!(
            (h.log.len().to_string(), format!("{:08x}", common::fnv(joined.as_bytes()))),
            (r[1].to_string(), r[2].to_string()),
            "calls: {line}"
        );
        let tree = (FACTREE_BASE as usize, (FACTREE_SIZE * FACTREE_MAX) as usize);
        let ds: Vec<String> = [(0x17_0000usize, 0x4_6000usize), (PLAYER_OBJ as usize, SIZE), (PLAYER_REC as usize, SIZE), (CRE as usize, SIZE), tree]
            .iter()
            .map(|&(a, z)| format!("{:08x}", common::fnv(&m.mem[a..a + z])))
            .collect();
        assert_eq!(format!("{} {:x}", ds.join(" "), m.r32(SEED)), p[3], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
