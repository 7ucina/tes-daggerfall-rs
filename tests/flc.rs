//! The FLC player pflc.c against the original (harness/gen_flc.py): the
//! game's 16 movies and made-up ones opened (5209D), stepped frame by
//! frame (523C1: the frame 5247B with every chunk kind it knows) and
//! closed (522B7); the decoders on their own (527D6, 528FB, 529FA,
//! 52B50) on random chunks; the movie played (51DCF) and the
//! questionnaire's film (51B3E); the screen, the frame buffer, the palette,
//! the record, DGROUP and the heap compared.
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::pflc::{self, FlcHooks};
use daggerfall::screen;
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const REC: u32 = 0x1E3_0000;
const CHUNK: u32 = 0x1E4_0000;
const PAL: u32 = 0x1E6_0000;
const FRAME: u32 = 0x1E7_0000;
const NAME: u32 = 0x1E8_1000;
const DATA: u32 = 0x1E9_0000;
const FONTBASE: u32 = 0x1E1_0000;

struct Rec {
    calls: Vec<String>,
    handle: u32,
    script: std::collections::VecDeque<u8>,
    text: Vec<u8>,
}

/// The generator's mouse read: the case's script of button states, then
/// the button up and down with escape held; a tick each read.
const MOUSE: u32 = 0x12_AC00;

impl FlcHooks for Rec {
    fn open(&mut self, m: &mut Machine, name: u32) -> u32 {
        common::log(m, &mut self.calls, format!("o {name:x} {:x}", self.handle));
        self.handle
    }
    fn close(&mut self, m: &mut Machine, h: u32) {
        common::log(m, &mut self.calls, format!("c {h:x}"));
    }
    fn dac_read(&mut self, m: &mut Machine, buf: u32) {
        common::log(m, &mut self.calls, format!("d {buf:x}"));
    }
    fn palette(&mut self, m: &mut Machine, pal: u32, from: u32, n: u32) {
        common::log(m, &mut self.calls, format!("p {pal:x} {from:x} {n:x}"));
    }
    fn present(&mut self, m: &mut Machine, line: u32) {
        common::log(m, &mut self.calls, format!("v {line:x}"));
    }
    fn mouse(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "m".into());
        let v = match self.script.pop_front() {
            Some(v) => v,
            None => {
                m.w8(0x14_231D, 1);
                1 - (m.r8(MOUSE) & 1)
            }
        };
        m.w8(MOUSE, v);
        m.w32(0x46C, m.r32(0x46C).wrapping_add(1));
    }
    fn text_record(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("t {id:x}"));
        let t = self.text.clone();
        put(m, pflc::LINES, &t);
    }
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) {
        common::log(m, &mut self.calls, format!("q {quest:x} {msg:x}"));
        let t = self.text.clone();
        put(m, pflc::LINES, &t);
    }
    fn fatal(&mut self, m: &mut Machine, _: u32) {
        common::log(m, &mut self.calls, "F".into());
    }
    fn keys_up(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "k".into());
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn sx(v: u32) -> i32 {
    v as u16 as i16 as i32
}

fn rec_digest(m: &Machine) -> String {
    let ws = sx(m.r16(REC + 0x12) as u32) * sx(m.r16(REC + 0x14) as u32);
    let fbuf = m.r32(REC + 0x1E);
    let pal = m.r32(REC + 0x1A);
    let fd = if ws > 0 && ws <= 0x2_0000 && fbuf >= 0x1000 && fbuf as u64 + ws as u64 <= MEM_TOP as u64 {
        fnv(&m.mem[fbuf as usize..fbuf as usize + ws as usize])
    } else {
        0
    };
    let pd = if pal >= 0x1000 && pal as u64 + 0x802 <= MEM_TOP as u64 { fnv(&m.mem[pal as usize..pal as usize + 0x802]) } else { 0 };
    format!("{:08x} {fd:08x} {pd:08x} {:08x}", fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]), fnv(&m.mem[REC as usize..REC as usize + 0x2C]))
}

fn tail(m: &Machine) -> String {
    format!("{:08x} {:08x}", fnv(&m.mem[0x17_0000..0x1B_0000]), fnv(&m.mem[0x100_0000..m.dpmi_top as usize]))
}

fn result<T>(m: &Machine, got: &Option<T>) -> &'static str {
    match got {
        Some(_) if !m.latched() => "ok",
        _ if m.latched() => "fault",
        _ if m.bounded() => "hang",
        _ => "stop",
    }
}

fn setup_screen(m: &mut Machine, seed: u64) {
    put(m, SCREEN, &fill(seed ^ 1, 64000));
    for i in 0..200 {
        m.w32(screen::ROWS + 4 * i, 320 * i);
    }
    m.w32(screen::PITCH, 320);
    for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
        m.w32(screen::CLIP + 4 * i as u32, *v);
    }
    m.w32(screen::SCREEN, SCREEN);
}

fn pokes(m: &mut Machine, f: &str) {
    if f == "-" || f.is_empty() {
        return;
    }
    for p in f.split(' ') {
        let v: Vec<u32> = p.split(':').map(hex).collect();
        match v[0] {
            1 => m.w8(v[1], v[2] as u8),
            2 => m.w16(v[1], v[2] as u16),
            _ => m.w32(v[1], v[2]),
        }
    }
}

#[test]
fn flc_matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut lines = common::vectors("flc.txt").lines();
    let handles: Vec<u32> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
    let mut made: Vec<Vec<u8>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let exe = daggerfall::exe::Image::path();
    let arena2 = exe.parent().unwrap().join("ARENA2");
    let mut real: Vec<String> = std::fs::read_dir(&arena2)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.to_uppercase().ends_with(".FLC"))
        .collect();
    real.sort();
    let real: Vec<String> = real.into_iter().step_by(4).take(4).collect();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(arena2.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let mut rest: Vec<&str> = Vec::new();
    for line in lines.by_ref() {
        if let Some(h) = line.strip_prefix("made ") {
            let hexs = h.split(' ').nth(1).unwrap();
            made.push((0..hexs.len() / 2).map(|i| u8::from_str_radix(&hexs[2 * i..2 * i + 2], 16).unwrap()).collect());
        } else {
            rest.push(line);
            break;
        }
    }
    for n in &real {
        names.push(n.clone());
        put(&mut m, NAME, format!("ARENA2\\{n}\0").as_bytes());
        let want = handles[names.len() - 1];
        assert_eq!(daggerfall::clib::open(&mut m, NAME, 0x200, 0), want, "{n}'s handle");
    }
    for (i, data) in made.iter().enumerate() {
        let n = format!("MADE{i:02}.FLC");
        let h = m.dos.create(&n).unwrap();
        m.dos.write(h, data).unwrap();
        m.dos.close(h).unwrap();
        names.push(n.clone());
        put(&mut m, NAME, format!("{n}\0").as_bytes());
        let want = handles[names.len() - 1];
        assert_eq!(daggerfall::clib::open(&mut m, NAME, 0x200, 0), want, "{n}'s handle");
    }
    let mut cases = 0;
    for line in rest.into_iter().chain(lines) {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let seed = hex(a[2]) as u64;
        let mut h = Rec { calls: Vec::new(), handle: 0, script: Default::default(), text: Vec::new() };
        if a[3] == "film" {
            let fi: usize = a[4].parse().unwrap();
            if a[6] != "-" {
                h.script = a[6].bytes().map(|b| b - b'0').collect();
            }
            daggerfall::clib::lseek(&mut m, handles[fi], 0, 0);
            setup_screen(&mut m, seed);
            m.mem[REC as usize..REC as usize + 0x2C].fill(0);
            pokes(&mut m, f[1]);
            h.handle = hex(a[5]);
            put(&mut m, NAME, format!("{}\0", names[fi]).as_bytes());
            let got = common::run(&mut m, |m| pflc::film(m, &mut h, NAME, REC));
            let res = result(&m, &got);
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, f[2], "calls: {}", f[0]);
            assert_eq!(format!("{res} {}", got.map_or("-".into(), |v| format!("{v:x}"))), f[3], "result: {}", f[0]);
            let digs = format!(
                "{:08x} {:08x} ; {}",
                fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
                fnv(&m.mem[REC as usize..REC as usize + 0x2C]),
                tail(&m)
            );
            assert_eq!(digs, f[4], "digests: {}", f[0]);
        } else if a[3] == "play" {
            let fi: usize = a[4].parse().unwrap();
            let (textid, skip) = (hex(a[5]), hex(a[6]));
            h.text = (0..a[7].len() / 2).map(|i| u8::from_str_radix(&a[7][2 * i..2 * i + 2], 16).unwrap()).collect();
            if a[8] != "-" {
                h.script = a[8].bytes().map(|b| b - b'0').collect();
            }
            let hd = handles[fi];
            daggerfall::clib::lseek(&mut m, hd, 0, 0);
            setup_screen(&mut m, seed);
            screen::font_reset(&mut m);
            for (i, font) in fonts.iter().enumerate() {
                let fa = FONTBASE + i as u32 * 0x4000;
                put(&mut m, fa, font);
                m.w32(screen::FONTS + 4 * i as u32, fa);
            }
            screen::font_select(&mut m, 4);
            pokes(&mut m, f[1]);
            h.handle = hd;
            put(&mut m, NAME, format!("{}\0", names[fi]).as_bytes());
            let got = common::run(&mut m, |m| pflc::play(m, &mut h, NAME, REC, textid, skip));
            let res = result(&m, &got);
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, f[2], "calls: {}", f[0]);
            assert_eq!(format!("{res} {}", got.map_or("-".into(), |v| format!("{v:x}"))), f[3], "result: {}", f[0]);
            let digs = format!(
                "{:08x} {:08x} ; {}",
                fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
                fnv(&m.mem[REC as usize..REC as usize + 0x2C]),
                tail(&m)
            );
            assert_eq!(digs, f[4], "digests: {}", f[0]);
        } else if a[3] == "frames" {
            let fi: usize = a[4].parse().unwrap();
            let steps: usize = a[5].parse().unwrap();
            let hd = handles[fi];
            daggerfall::clib::lseek(&mut m, hd, 0, 0);
            setup_screen(&mut m, seed);
            put(&mut m, CHUNK, &fill(seed ^ 2, 0x1_0000));
            put(&mut m, PAL, &fill(seed ^ 3, 0x1000));
            put(&mut m, FRAME, &fill(seed ^ 4, 0x1_0000));
            put(&mut m, REC, &fill(seed ^ 5, 0x2C));
            pokes(&mut m, f[1]);
            h.handle = hd;
            put(&mut m, NAME, format!("{}\0", names[fi]).as_bytes());
            let got = common::run(&mut m, |m| pflc::open(m, &mut h, NAME, REC));
            let res = result(&m, &got);
            let mut outs = vec![format!("{res} {}", got.map_or("-".into(), |v| format!("{v:x}")))];
            let mut digs = vec![rec_digest(&m)];
            if res == "ok" && got != Some(0) {
                let mut res = res;
                for _ in 0..steps {
                    let got = common::run(&mut m, |m| pflc::step(m, &mut h, REC));
                    res = result(&m, &got);
                    outs.push(format!("{res} {}", got.map_or("-".into(), |v| format!("{v:x}"))));
                    digs.push(rec_digest(&m));
                    if res != "ok" {
                        break;
                    }
                }
                if res == "ok" {
                    let got = common::run(&mut m, |m| pflc::close(m, &mut h, REC));
                    outs.push(result(&m, &got).into());
                }
            }
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, f[2], "calls: {}", f[0]);
            assert_eq!(outs.join(" , "), f[3], "results: {}", f[0]);
            assert_eq!(format!("{} ; {}", digs.join(" , "), tail(&m)), f[4], "digests: {}", f[0]);
        } else {
            let kind = a[4];
            let (w, hh, fbuf, data) = (hex(a[5]), hex(a[6]), hex(a[7]), hex(a[8]));
            m.mem[PAL as usize..(MEM_TOP - 0x4000) as usize].fill(0);
            put(&mut m, REC, &fill(seed ^ 5, 0x2C));
            m.w16(REC + 0x12, w as u16);
            m.w16(REC + 0x14, hh as u16);
            m.w32(REC + 0x1E, fbuf);
            put(&mut m, FRAME, &fill(seed ^ 4, 0x1_0000));
            put(&mut m, MEM_TOP - 0x4000, &fill(seed ^ 6, 0x4000));
            put(&mut m, PAL, &fill(seed ^ 3, 0x1000));
            let mut raw = fill(seed ^ 7, 0x4000);
            let sel = fill(seed ^ 8, 0x4000);
            match kind {
                "c" => {
                    for i in (4..raw.len()).step_by(3) {
                        if sel[i] < 179 {
                            raw[i] &= 0x87;
                        }
                    }
                }
                "f" => {
                    for i in 0..raw.len() {
                        if sel[i] < 153 {
                            raw[i] &= 0x87;
                        }
                    }
                }
                _ => {}
            }
            if kind == "x" {
                pokes(&mut m, f[1]);
            } else if f[1] != "-" {
                for o in f[1].split(' ') {
                    let v: Vec<u32> = o.split(':').map(hex).collect();
                    raw[v[0] as usize..v[0] as usize + 2].copy_from_slice(&(v[1] as u16).to_le_bytes());
                }
            }
            put(&mut m, DATA, &raw);
            if data != DATA {
                put(&mut m, data, &raw[..(MEM_TOP - data) as usize]);
            }
            let pal_at = hex(a[9]);
            let got = common::run(&mut m, |m| {
                if kind == "x" {
                    return pflc::close(m, &mut h, REC);
                }
                m.guard(|m| match kind {
                    "c0" => pflc::colours(m, pal_at, data, false),
                    "c1" => pflc::colours(m, pal_at, data, true),
                    "f" => pflc::byte_run(m, data, REC),
                    "c" => pflc::line_delta(m, data, REC),
                    _ => pflc::word_delta(m, data, REC),
                })
            });
            let res = result(&m, &got);
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, f[2], "calls: {}", f[0]);
            assert_eq!(res, f[3], "result: {}", f[0]);
            let digs = format!(
                "{:08x} {:08x} {:08x} ; {}",
                fnv(&m.mem[FRAME as usize..FRAME as usize + 0x1_0000]),
                fnv(&m.mem[(MEM_TOP - 0x4000) as usize..MEM_TOP as usize]),
                fnv(&m.mem[PAL as usize..PAL as usize + 0x1000]),
                tail(&m)
            );
            assert_eq!(digs, f[4], "digests: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1050, "{cases} cases");
}

