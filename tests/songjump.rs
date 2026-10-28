//! SOS's song-level jump (src/sos.rs's song_jump, B1437 with B1521)
//! against the original (harness/gen_songjump.py): a song set up as
//! tests/audioseq.rs does, `k` timer interrupts, some tracks ended (FFh
//! 2Fh), tracks and labels changed as the generator did, the jump to a
//! label, then 500 more interrupts. The 40 aimed cases past the first 60
//! also set the tracks' +47h and the song's volume, fill their controller
//! caches and, after the jump, hand tracks hand-built event streams or
//! pause the song.
use daggerfall::exe::Image;
use daggerfall::sos;
use std::cell::RefCell;
mod common;
mod sosrun;
use common::fnv;
use sosrun::hex;

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn digest(msgs: &[[u8; 3]]) -> String {
    format!("{:x}:{:08x}", msgs.len(), fnv(&msgs.concat()))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let bsa = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("MIDI.BSA")).unwrap();
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let fresh = m.mem.clone();
    let mut n = 0;
    for line in common::vectors("songjump.txt").lines() {
        m.mem.copy_from_slice(&fresh);
        let p: Vec<&str> = line.split(" | ").collect();
        let case = p[1];
        let msgs = RefCell::new(Vec::new());
        let mut h = sosrun::Hooks::new(|msg| msgs.borrow_mut().push(msg));
        let (song, size, _) = sosrun::start(&mut m, &mut h, line, &bsa);
        let chan = hex(sosrun::state(line)["chan"]);
        let state_bytes = |m: &daggerfall::machine::Machine| {
            let rd = |a: u32, k: u32| m.mem[a as usize..(a + k) as usize].to_vec();
            let mut b = rd(song, size);
            b.extend(rd(m.r32(song + 0xDE), m.r16(song + 0xE2) as u32 * 0x12));
            b.extend(rd(m.r32(song + 0xF8), m.r16(song + 0xE6) as u32 * 5 + 1));
            b.extend(rd(chan, m.r8(chan) as u32 * 0x24 + 1));
            b.extend(rd(sos::TIMER_FLAGS, 0x18C));
            b
        };
        let state = |m: &daggerfall::machine::Machine| format!("{:08x}", fnv(&state_bytes(m)));
        let k: u32 = case.split(' ').nth(1).unwrap().parse().unwrap();
        for _ in 0..k {
            sos::irq(&mut m, &mut h);
        }
        msgs.borrow_mut().clear();
        let ends = hex(p[2]);
        let tracks: Vec<u32> = (0..m.r16(song + 0xE4) as u32).map(|i| m.r32(m.r32(song + 0xE8) + 4 * i)).collect();
        for (i, &t) in tracks.iter().enumerate() {
            if ends >> i & 1 != 0 {
                sos::event(&mut m, &mut h, song, t, 0xFF, 0x2F, 0, 0, 0);
            }
        }
        // the generator's changes: c the channel record's bit cleared, z
        // no label table (and the byte at 0 set to 2), nN the table's
        // count (the entries past the first copies of it), lJ:X label J
        // set to X, 0:f every channel record taken at priority 0, pV a
        // track's priority, qV its queue link
        for md in p[10].split(' ').filter(|x| *x != "-") {
            let (i, what) = md.split_once(':').unwrap();
            let t = tracks[hex(i) as usize];
            match what {
                "c" => m.w8(t + 0x21, m.r8(t + 0x21) & 0xEF),
                "f" => {
                    let base = m.r32(0x18_C03C);
                    m.w8(0x30_0100, 0);
                    for j in 0..m.r8(base) as u32 {
                        let rec = base + 1 + 0x24 * j;
                        if m.r8(rec + 1) & 0x80 == 0 {
                            m.w32(rec + 0x20, 0x30_0100);
                        }
                        m.w8(rec + 1, m.r8(rec + 1) | 0x80);
                        m.w32(rec + 0x10, 0);
                    }
                }
                "z" => {
                    m.w32(t + 0x63, 0);
                    m.w8(0, 2);
                }
                p if p.starts_with('p') => m.w16(t + 0x77, hex(&p[1..]) as u16),
                e if e.starts_with('e') => m.w16(t + 0x47, hex(&e[1..]) as u16),
                v if v.starts_with('v') => m.w16(song + 0x106, hex(&v[1..]) as u16),
                k if k.starts_with('k') => {
                    let cache = m.r32(t + 0x7D);
                    for (j, b) in bytes(&k[1..]).into_iter().enumerate() {
                        m.w8(cache + j as u32, b);
                    }
                }
                q if q.starts_with('q') => m.w32(t + 0x95, hex(&q[1..])),
                n if n.starts_with('n') => {
                    let q = m.r32(t + 0x63);
                    m.w8(q, hex(&n[1..]) as u8);
                    for j in 1..hex(&n[1..]) {
                        for b in 0..6 {
                            m.w8(q + 1 + 6 * j + b, m.r8(q + 1 + b));
                        }
                    }
                }
                l => {
                    let (j, x) = l[1..].split_once(':').unwrap();
                    m.w16(m.r32(t + 0x63) + 1 + 6 * hex(j), hex(x) as u16);
                }
            }
        }
        let ret = sos::song_jump(&mut m, &mut h, song, hex(p[3]));
        assert_eq!(format!("{ret:x}"), p[5], "case {case}: the result");
        assert_eq!(digest(&msgs.borrow()), p[6], "case {case}: the messages of the ends and the jump");
        let mut b = state_bytes(&m);
        b.extend_from_slice(&m.mem[0x18_BA98..0x18_BA9C]);
        assert_eq!(format!("{:08x}", fnv(&b)), p[7], "case {case}: the state after the jump");
        msgs.borrow_mut().clear();
        // the aimed cases' changes after the jump: xS the event stream S
        // at 300200h + 80h * track (its delta run out), s the song paused
        for md in p[11].split(' ').filter(|x| *x != "-") {
            let (i, what) = md.split_once(':').unwrap();
            if what == "s" {
                m.w8(song + 0x20, m.r8(song + 0x20) | 0x20);
                continue;
            }
            let i = hex(i);
            let (t, a) = (tracks[i as usize], 0x30_0200 + 0x80 * i);
            for (j, b) in bytes(&what[1..]).into_iter().enumerate() {
                m.w8(a + j as u32, b);
            }
            m.w32(t + 0x5B, a);
            m.w32(t + 0x53, 0);
        }
        for _ in 0..500 {
            sos::irq(&mut m, &mut h);
        }
        assert_eq!(digest(&msgs.borrow()), p[8], "case {case}: the messages after");
        assert_eq!(state(&m), p[9], "case {case}: the state after");
        assert!(h.calls.is_empty(), "case {case}: unported calls {:x?}", h.calls);
        n += 1;
    }
    assert_eq!(n, 100);
}
