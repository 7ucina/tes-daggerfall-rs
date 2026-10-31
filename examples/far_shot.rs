//! far_shot REGION,LOCATION MINUTE WEATHER TURNS OUT.ppm [KM] [KEYS]: a new
//! game at the place, the clock at that minute of the day (hex), the
//! region's weather forced (kind, or - for the climate's), TURNS turns
//! (the n-th holding KEYS[n % len], hex scancodes), the frame written; the
//! long view at KM kilometres when given (0: off).
use daggerfall::engine::{Engine, Input, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p: Vec<u32> = a[1].split(',').map(|v| u32::from_str_radix(v, 16).unwrap()).collect();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = Options { region: Some(p[0] as u8), location: Some(p[1]), dungeon: Some(false), ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).unwrap();
    let km: f32 = a.get(6).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if km > 0.0 {
        e.h.far = Some(Box::new(daggerfall::farview::FarView::new(km)));
    }
    let minute = u32::from_str_radix(&a[2], 16).unwrap();
    let clock = e.m.r32(0x19_5BF4);
    e.m.w32(0x19_5BF4, clock - clock % 0x5A0 + minute);
    if a[3] != "-" {
        let kind: u8 = a[3].parse().unwrap();
        for r in 0..62u32 {
            e.m.w8(0x18_F08C + r * 0x50, kind + 1);
        }
        // and every climate class's own weather (what the fog reads)
        for c in 0..16u32 {
            e.m.w8(0x19_5E2A + c, kind);
        }
    }
    let keys: Vec<u8> = a.get(7).map_or(vec![], |k| k.split(',').map(|k| u8::from_str_radix(k, 16).unwrap()).collect());
    let turns: usize = a[4].parse().unwrap();
    for t in 0..turns {
        let k = if keys.is_empty() { vec![] } else { vec![keys[t % keys.len()]] };
        if e.turn(&Input { keys: k, ..Input::default() }).is_none() {
            eprintln!("stopped at turn {t}: {:?}", e.h.errors);
            break;
        }
    }
    let (m, dac) = (&e.m, &e.h.dac);
    let screen = m.r32(0x14_3550) as usize;
    let mut out = b"P6\n320 200\n255\n".to_vec();
    for i in 0..320 * 200 {
        let c = m.mem[screen + i] as usize * 3;
        out.extend(dac[c..c + 3].iter().map(|&v| (v as u32 * 255 / 63) as u8));
    }
    std::fs::write(&a[5], out).unwrap();
    eprintln!("{:?}", e.state());
}
