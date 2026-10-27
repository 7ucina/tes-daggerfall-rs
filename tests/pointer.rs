//! The mouse pointer shown (12B3ED), hidden (12B2EB) and moved (12B2D3),
//! against the original (harness/gen_pointer.py).
use daggerfall::machine::MEM_TOP;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let low = MEM_TOP - 0x2_0000;
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("pointer.txt").lines() {
        if line.starts_with("hide ") || line.starts_with("move ") {
            hide_or_move(&mut m, line);
            *seen.entry("hide/move").or_insert(0) += 1;
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = f[0].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        for (i, b) in m.mem[low as usize..MEM_TOP as usize].iter_mut().enumerate() {
            *b = (i * 3) as u8;
        }
        m.mem[0x12_AC00..0x12_AF30].fill(0);
        for i in 0..0x100u32 {
            m.w8(0x12_AE10 + i, if i % 5 == 0 { 0 } else { (v[12].wrapping_mul(i)) as u8 });
        }
        m.w16(0x14_7964, v[0] as u16);
        m.w16(0x12_AC04, v[1] as u16);
        m.w16(0x12_AC06, v[2] as u16);
        m.w16(0x12_AF18, v[3] as u16);
        m.w16(0x12_AF1A, v[4] as u16);
        m.w32(0x14_2930, v[5]);
        m.w32(0x14_2934, v[6]);
        for i in 0..4 {
            m.w32(0x14_2940 + 4 * i, v[7 + i as usize]);
        }
        for i in 0..0x400u32 {
            m.w32(0x14_2950 + 4 * i, 0x140 * i);
        }
        m.w32(0x14_3550, v[11]);
        let r = common::run(&mut m, daggerfall::xninit::show_pointer);
        let res = if r.is_some() { "ok" } else { "fault" };
        let got = format!(
            "{res} | {:08x} | {:08x} | {:x}",
            common::fnv(&m.mem[low as usize..MEM_TOP as usize]),
            common::fnv(&m.mem[0x12_AC00..0x12_AF30]),
            m.r16(0x14_7964)
        );
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// A `hide` or `move` line: the kept screen (12AC10) and its place and
/// size set, then 12B2EB or 12B2D3(x, y).
fn hide_or_move(m: &mut daggerfall::machine::Machine, line: &str) {
    let low = MEM_TOP - 0x2_0000;
    let f: Vec<&str> = line.split(" | ").collect();
    let w: Vec<&str> = f[0].split(' ').collect();
    let v: Vec<u32> = w[1..].iter().map(|s| hex(s)).collect();
    common::fresh_case(m);
    for (i, b) in m.mem[low as usize..MEM_TOP as usize].iter_mut().enumerate() {
        *b = (i * 3) as u8;
    }
    m.mem[0x12_AC00..0x12_AF30].fill(0);
    for i in 0..0x100u32 {
        m.w8(0x12_AC10 + i, v[5].wrapping_mul(i + 1) as u8);
        m.w8(0x12_AE10 + i, if i % 5 == 0 { 0 } else { v[5].wrapping_mul(i) as u8 });
    }
    m.w16(0x14_7964, v[0] as u16);
    m.w32(0x12_AF1C, v[1]);
    m.w32(0x12_AF20, v[2]);
    m.w16(0x12_AF14, v[3] as u16);
    m.w16(0x12_AF16, v[4] as u16);
    m.w32(0x14_2930, 0x140);
    m.w32(0x14_2934, 0xC8);
    for (i, c) in [0, 0, 0x140, 0xC8].into_iter().enumerate() {
        m.w32(0x14_2940 + 4 * i as u32, c);
    }
    for i in 0..0x400u32 {
        m.w32(0x14_2950 + 4 * i, 0x140 * i);
    }
    m.w32(0x14_3550, v[6]);
    let r = if w[0] == "hide" {
        common::run(m, daggerfall::xninit::hide_pointer)
    } else {
        m.w16(0x12_AF18, v[9] as u16);
        m.w16(0x12_AF1A, v[10] as u16);
        common::run(m, |m| daggerfall::xninit::move_pointer(m, v[7], v[8]))
    };
    let res = if r.is_some() { "ok" } else { "fault" };
    let got = format!(
        "{res} | {:08x} | {:08x} | {:x}",
        common::fnv(&m.mem[low as usize..MEM_TOP as usize]),
        common::fnv(&m.mem[0x12_AC00..0x12_AF30]),
        m.r16(0x14_7964)
    );
    assert_eq!(got, f[1..].join(" | "), "{line}");
}
