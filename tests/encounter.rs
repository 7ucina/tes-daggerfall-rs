//! The random encounter's creature 25BDD against the original
//! (harness/gen_encounter.py).
use daggerfall::encounter::{creature, AREA, CAMERA, CLIMATE, DUNGEON, LOCATION, NIGHT, PLAYER, SETTINGS, TOWN_LIMIT};
use daggerfall::random::SEED;
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut cases, mut faults, mut bounds, mut night) = (0, 0, 0, 0);
    for line in common::vectors("encounter.txt").lines() {
        let parts: Vec<&str> = line.split(" | ").collect();
        let any = hex(parts[0].strip_prefix("enc ").unwrap());
        let s: Vec<u32> = parts[1].split(' ').map(hex).collect();
        let kinds: Vec<u32> = parts[3].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        m.mem[BUF as usize..BUF as usize + 0x800].fill(0);
        let [area, dtype, dungeon, btab, loc, w4, w8, camera, cx, cz, first, player, level, climate, nt, settings, setw, town, seed] =
            s[..] else { panic!("{line}") };
        m.w32(SEED, seed);
        m.w8(AREA, area as u8);
        m.w32(DUNGEON, dungeon);
        m.w8(BUF + 0x22, dtype as u8);
        m.w32(BUF + 0x2B, btab);
        m.w32(LOCATION, loc);
        m.w32(BUF + 0x104, w4);
        m.w32(BUF + 0x108, w8);
        m.w32(CAMERA, camera);
        m.w32(BUF + 0x207, cx);
        m.w32(BUF + 0x20F, cz);
        m.w32(BUF + 0x243, first);
        if parts[2] != "-" {
            for (i, c) in parts[2].split(' ').enumerate() {
                let f: Vec<u32> = c.split(':').map(hex).collect();
                let o = BUF + 0x400 + 0x50 * i as u32;
                m.w8(o, f[0] as u8);
                m.w16(o + 0x15, f[1] as u16);
                m.w16(o + 0x1B, f[2] as u16);
                m.w32(o + 0x43, f[3]);
            }
        }
        if btab == BUF + 0x700 {
            for (i, &k) in kinds.iter().enumerate() {
                m.w8(btab + 0x1A * i as u32 + 0x18, k as u8);
            }
        }
        m.w32(PLAYER, player);
        m.w8(BUF + 0x381, level as u8);
        m.w8(CLIMATE, climate as u8);
        m.w32(NIGHT, nt);
        m.w32(SETTINGS, settings);
        m.w16(BUF + 0x3C0, setw as u16);
        m.w8(TOWN_LIMIT, town as u8);
        let r = creature(&mut m, any);
        let got = match r {
            Some(v) => {
                if v == 0xFFFF_FFFF {
                    night += 1;
                }
                format!("{v:x}")
            }
            None if m.bounded() => {
                bounds += 1;
                "bound".into()
            }
            None => {
                faults += 1;
                "fault".into()
            }
        };
        assert_eq!(format!("{got} {:x}", m.r32(SEED)), parts[4], "{line}");
        cases += 1;
    }
    assert!(cases >= 1500 && faults > 50 && night > 10, "{cases} cases, {faults} faults, {bounds} bounds, {night} nights");
}
