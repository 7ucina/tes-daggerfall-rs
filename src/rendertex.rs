//! XnGine's textured span drawers: the routines the span loop (12A870,
//! render.rs) calls through a surface's +3Ch for textured surfaces.
//!
//! A surface's first span goes to a set-up drawer chosen when the
//! polygon pass made it (the table at 12A009, indexed by the texture
//! record's +10h): 12A700 (an untextured lit surface), 15BB8C (a textured
//! one) or 12A740. Set-up works out the surface's lighting - none, a
//! constant shade table, or a light routine generated into the buffer at
//! [136909] - and switches +3Ch to the drawer that draws its spans from
//! then on (15BB8C: the table's entries from 12A029, the second three
//! when the surface's depth slope +5Ch is under 40000h in size):
//!
//! | drawer | runs | light | ported |
//! |---|---|---|---|
//! | 155D20 | 8 pixels | none (full bright) | yes |
//! | 155F60 (then 155F70) | 16 | none | yes |
//! | 156460 | 8 | a constant shade table (+14h) | yes |
//! | 1566B4 (then 1566C4) | 16 | a constant shade table | yes |
//! | 156A80 (then 156A94) | 16 | generated light routine (+14h) and pixel routine (+44h) | yes |
//! | 155920 | 16 (pairs) | an untextured surface, generated light (+14h) | yes |
//! | 156E60 | 16 | 12A740's 64 x 64 surfaces, none | yes |
//! | 157240 | 16 | 12A740's, a constant shade table (+14h) | yes |
//!
//! Every drawer is called as the span loop calls it: EAX the surface,
//! ESI the span, EDI the destination less one (the row's address less one
//! plus the span's start x), EBP the pixel count, EBX the span's start x
//! less [12A931]. The texture coordinates are exact (u and v divided by
//! the depth, through the reciprocal table) at the start of each run and
//! stepped linearly across it; a remainder under a run is drawn by an
//! unrolled one-pixel tail entered at its start with a `ret` patched in
//! after the remainder's last pixel.
//!
//! The drawers patch their own code as they run - the per-run steps into
//! their loop's immediates, the end address into the loop's compare, the
//! `ret` into the tail - and keep running sums in dwords inside the code
//! segment. The port does the same writes and reads the patched values
//! back from memory, so the code bytes are state like any other. The
//! reciprocal table's address is an immediate XnGine's init patches (to
//! its table of 1000000h / i); the port reads it from the instruction.
//! The 16-pixel drawers double the surface's per-run steps on their first
//! span and move +3Ch past that prologue.
//!
//! Surface: +14h shade table (shaded drawers), +18h coordinate offset,
//! +24h/+28h/+2Ch u's x/row/constant terms, +30h/+34h/+38h v's, +40h the
//! texture (256 x 256 bytes), +4Ch the coordinate mask, +50h/+54h u/v
//! per run, +58h depth per run; span +8 the depth at its start; [CEA6C]
//! the row (relative to the centre).

use crate::machine::Machine;

/// The row counter the span loop keeps (relative to the centre row).
pub const ROW: u32 = 0xC_EA6C;

/// One perspective drawer's layout: the code addresses it patches and
/// reads back, and the shape of its runs and tail.
struct Persp {
    /// Pixels per run (8 or 16), and the steps' shifts (dv << shl, du sar).
    run: u32,
    shl: u32,
    sar: u32,
    /// The instructions whose displacement is the reciprocal table: the
    /// start, the loop, the remainder.
    recip: [u32; 3],
    /// The loop's patched immediates: the depth step (+58h), v's (+54h),
    /// u's (+50h), the coordinate offset (+18h), the end address.
    depth_imm: u32,
    v_imm: u32,
    u_imm: u32,
    off_imm: u32,
    end_imm: u32,
    /// The running sums: u, v (before the reciprocal), u, v projected.
    sums: [u32; 4],
    /// Shaded drawers: where the shade table (+14h) is kept.
    shade: Option<u32>,
    /// The unrolled tail and its per-pixel offsets (words).
    tail: u32,
    tail_offsets: u32,
}

const D20: Persp = Persp {
    run: 8,
    shl: 13,
    sar: 3,
    recip: [0x15_5D34, 0x15_5DEC, 0x15_5EDD],
    depth_imm: 0x15_5DC7,
    v_imm: 0x15_5DD1,
    u_imm: 0x15_5DDB,
    off_imm: 0x15_5E2B,
    end_imm: 0x15_5EBD,
    sums: [0x15_5B00, 0x15_5B04, 0x15_5B08, 0x15_5B0C],
    shade: None,
    tail: 0x15_5C00,
    tail_offsets: 0x15_6D20,
};

const F70: Persp = Persp {
    run: 16,
    shl: 12,
    sar: 4,
    recip: [0x15_5F84, 0x15_603C, 0x15_61AD],
    depth_imm: 0x15_6017,
    v_imm: 0x15_6021,
    u_imm: 0x15_602B,
    off_imm: 0x15_607B,
    end_imm: 0x15_618D,
    sums: [0x15_5B00, 0x15_5B04, 0x15_5B08, 0x15_5B0C],
    shade: None,
    tail: 0x15_5C00,
    tail_offsets: 0x15_6D20,
};

const S8: Persp = Persp {
    run: 8,
    shl: 13,
    sar: 3,
    recip: [0x15_647D, 0x15_6535, 0x15_6645],
    depth_imm: 0x15_6510,
    v_imm: 0x15_651A,
    u_imm: 0x15_6524,
    off_imm: 0x15_6577,
    end_imm: 0x15_6625,
    sums: [0x15_6300, 0x15_6304, 0x15_6308, 0x15_630C],
    shade: Some(0x15_6310),
    tail: 0x15_6320,
    tail_offsets: 0x15_7600,
};

const S16: Persp = Persp {
    run: 16,
    shl: 12,
    sar: 4,
    recip: [0x15_66E1, 0x15_6799, 0x15_6941],
    depth_imm: 0x15_6774,
    v_imm: 0x15_677E,
    u_imm: 0x15_6788,
    off_imm: 0x15_67DB,
    end_imm: 0x15_6921,
    sums: [0x15_6300, 0x15_6304, 0x15_6308, 0x15_630C],
    shade: Some(0x15_6310),
    tail: 0x15_6320,
    tail_offsets: 0x15_7600,
};

/// A word store as two bytes (the reference splits a store straddling
/// the top of memory: its low byte lands first).
fn store16(m: &mut Machine, a: u32, v: u16) {
    let [lo, hi] = v.to_le_bytes();
    m.w8(a, lo);
    if m.faulted() {
        return;
    }
    m.w8(a.wrapping_add(1), hi);
}

/// The high dword of a signed 32 x 32 multiply.
fn imul_hi(a: u32, b: u32) -> u32 {
    ((a as i32 as i64).wrapping_mul(b as i32 as i64) >> 32) as u32
}

/// The reciprocal of a depth: the table entry at (depth >> 13) & FFFFh,
/// shifted left 9. `site` is the instruction displacement XnGine's init
/// patched to the table.
fn recip(m: &Machine, site: u32, depth: u32) -> u32 {
    let i = (depth >> 13) & 0xFFFF;
    m.r32(i.wrapping_mul(4).wrapping_add(m.r32(site))) << 9
}

/// One texel: the coordinate's high word with its low byte replaced by
/// bits 8..15 (v's whole part in the high byte, u's in the low), then the
/// coordinate stepped and masked.
fn texel(m: &Machine, tex: u32, c: &mut u32, step: u32, mask: u32) -> u8 {
    let e = (*c >> 16 & 0xFFFF_FF00) | (*c >> 8 & 0xFF);
    *c = c.wrapping_add(step);
    let t = m.r8(tex.wrapping_add(e));
    *c &= mask;
    t
}

/// The step across a run: dv's high part over du's.
fn step(p: &Persp, dv: u32, du: u32) -> u32 {
    ((dv << p.shl) & 0xFFFF_0000) | (((du as i32) >> p.sar) as u32 & 0xFFFF)
}

/// A shaded pixel: the texel through the shade table (its low byte
/// replaced by the texel).
fn shaded(m: &Machine, table: u32, t: u8) -> u8 {
    m.r8((table & 0xFFFF_FF00) | t as u32)
}

fn persp(m: &mut Machine, p: &Persp, surf: u32, span: u32, dst: u32, count: u32, x: u32) {
    let at = |o: u32| surf.wrapping_add(o);
    let mut depth = m.r32(span.wrapping_add(8));
    if let Some(slot) = p.shade {
        m.w32(slot, m.r32(at(0x14)));
    }
    let [u_sum, v_sum, u_proj, v_proj] = p.sums;
    let mut edi = dst;
    let rz = recip(m, p.recip[0], depth);
    let row = m.r32(ROW);
    let v0 = x
        .wrapping_mul(m.r32(at(0x30)))
        .wrapping_add(row.wrapping_mul(m.r32(at(0x34))))
        .wrapping_add(m.r32(at(0x38)));
    m.w32(v_sum, v0);
    m.w32(v_proj, imul_hi(v0, rz));
    let u0 = row
        .wrapping_mul(m.r32(at(0x28)))
        .wrapping_add(m.r32(at(0x2C)))
        .wrapping_add(x.wrapping_mul(m.r32(at(0x24))));
    m.w32(u_sum, u0);
    m.w32(u_proj, imul_hi(u0, rz));
    if m.faulted() {
        return;
    }
    let mut rem = count;
    if (count as i32) >= p.run as i32 {
        m.w32(p.depth_imm, m.r32(at(0x58)));
        m.w32(p.u_imm, m.r32(at(0x50)));
        m.w32(p.v_imm, m.r32(at(0x54)));
        m.w32(p.off_imm, m.r32(at(0x18)));
        m.w32(p.end_imm, (count & !(p.run - 1)).wrapping_add(edi));
        let mask = m.r32(at(0x4C));
        let tex = m.r32(at(0x40));
        if m.faulted() {
            return;
        }
        loop {
            depth = depth.wrapping_add(m.r32(p.depth_imm));
            m.w32(v_sum, m.r32(v_sum).wrapping_add(m.r32(p.v_imm)));
            m.w32(u_sum, m.r32(u_sum).wrapping_add(m.r32(p.u_imm)));
            let rz = recip(m, p.recip[1], depth);
            let hv = imul_hi(rz, m.r32(v_sum));
            let old_v = m.r32(v_proj);
            m.w32(v_proj, hv);
            let hu = imul_hi(rz, m.r32(u_sum));
            let old_u = m.r32(u_proj);
            m.w32(u_proj, hu);
            let s = step(p, hv.wrapping_sub(old_v), hu.wrapping_sub(old_u));
            let mut c = ((old_v << 16) | (old_u & 0xFFFF)).wrapping_add(m.r32(p.off_imm)) & mask;
            if m.faulted() {
                return;
            }
            match p.shade {
                None => {
                    for k in 0..p.run / 2 {
                        let a = texel(m, tex, &mut c, s, mask);
                        let b = texel(m, tex, &mut c, s, mask);
                        if m.faulted() {
                            return;
                        }
                        store16(m, edi.wrapping_add(1 + 2 * k), u16::from_le_bytes([a, b]));
                        if m.faulted() {
                            return;
                        }
                    }
                }
                Some(slot) => {
                    let table = m.r32(slot);
                    for k in 0..p.run {
                        let t = texel(m, tex, &mut c, s, mask);
                        let v = shaded(m, table, t);
                        if m.faulted() {
                            return;
                        }
                        m.w8(edi.wrapping_add(1 + k), v);
                        if m.faulted() {
                            return;
                        }
                    }
                }
            }
            edi = edi.wrapping_add(p.run);
            if edi == m.r32(p.end_imm) {
                break;
            }
        }
        rem = count & (p.run - 1);
        if rem == 0 {
            return;
        }
    }
    // the remainder, from one more exact step: the tail entered at its
    // start with a `ret` after pixel `rem`
    depth = depth.wrapping_add(m.r32(at(0x58)));
    let rz = recip(m, p.recip[2], depth);
    let hv = imul_hi(rz, m.r32(at(0x54)).wrapping_add(m.r32(v_sum)));
    let hu = imul_hi(rz, m.r32(at(0x50)).wrapping_add(m.r32(u_sum)));
    let old_v = m.r32(v_proj);
    let old_u = m.r32(u_proj);
    let s = step(p, hv.wrapping_sub(old_v), hu.wrapping_sub(old_u));
    let off = m.r16(rem.wrapping_mul(2).wrapping_add(p.tail_offsets)) as u32;
    let mut c = ((old_v << 16) | (old_u & 0xFFFF)).wrapping_add(m.r32(at(0x18)));
    let mask = m.r32(at(0x4C));
    m.w8(off.wrapping_add(p.tail), 0xC3);
    let tex = m.r32(at(0x40));
    let table = p.shade.map(|slot| m.r32(slot));
    c &= mask;
    if m.faulted() {
        return;
    }
    let stride = if p.shade.is_some() { 0x13 } else { 0x11 };
    let mut k = 0u32;
    while k * stride < off {
        let t = texel(m, tex, &mut c, s, mask);
        let v = match table {
            Some(table) => shaded(m, table, t),
            None => t,
        };
        if m.faulted() {
            return;
        }
        m.w8(edi.wrapping_add(1 + k), v);
        if m.faulted() {
            return;
        }
        k += 1;
    }
    m.w8(off.wrapping_add(p.tail), 0x8B);
}

/// The light routines XnGine generates for a lit surface (15BCF6,
/// 15BD78, 15BE4D: one per light count, from the templates 136C30,
/// 136C84, 136D10) are code the drawers call through the surface's +14h.
/// Each takes the row's term (EAX), the x term (EBP) and the depth's
/// reciprocal (ECX), sums per light the squared distances from three
/// tables (125EC0-based, one per axis, offset by the light's position),
/// scales the sum by the light's falloff (the dword at the surface's
/// +8/+0Ch/+10h), and - when that's under 8000h - adds the falloff
/// table's word times the light's strength >> 12 to the base light;
/// the result is clamped to the last shade table. The light is a shade
/// table's address: the drawers read the pixel's colour from it.
///
/// The port reads the generated routine's immediates from the buffer, as
/// the original executes them; which template it is follows from where
/// its `ret` is (+53h, +8Bh, +C7h).
fn light(m: &Machine, f: u32, row: u32, xt: u32, q: u32) -> u32 {
    let at = |o: u32| m.r32(f.wrapping_add(o));
    let a = imul_hi(row, q);
    let b = imul_hi(xt, q);
    let c = q >> 14;
    // a distance table's entry. A light far away can pass 15BF75's test (it
    // looks along the surface's normal only, in 32 bits that wrap), and its
    // offsets then name an entry past the memory: junk on the original's
    // machine, in a game played here no light (a recorded run: the fault)
    let tab = |i: u32, d: u32| -> Option<u32> {
        let a = i.wrapping_mul(4).wrapping_add(d);
        (!m.playing || a as usize + 4 <= m.mem.len()).then(|| m.r32(a))
    };
    let sum = |a: Option<u32>, b: Option<u32>, c: Option<u32>| Some(a?.wrapping_add(b?).wrapping_add(c?));
    // the falloff word for a scaled sum, or nothing when it's 8000h or more
    let falloff = |h: Option<u32>, sq: u32, k: u32| -> Option<u32> {
        let h = h?;
        if h & 0xFFFF_8000 != 0 {
            return None;
        }
        Some((m.r16(h.wrapping_mul(2).wrapping_add(sq)) as u32).wrapping_mul(k) >> 12)
    };
    let scale = |s: Option<u32>, at_m: u32| s.map(|s| ((s as u64 * m.r32(at_m) as u64) >> 32) as u32);
    let clamp = |l: u32, cap: u32, top: u32| if (l as i32) > (cap as i32) { top } else { l };
    if m.r8(f.wrapping_add(0x53)) == 0xC3 {
        // one light (136C30)
        let s = sum(tab(a, at(0xB)), tab(b, at(0x15)), tab(c, at(0x21)));
        let l = at(0x1A);
        match falloff(scale(s, at(0x27)), at(0x37), at(0x3D)) {
            None => l,
            Some(t) => clamp(l.wrapping_add(t), at(0x48), at(0x4F)),
        }
    } else if m.r8(f.wrapping_add(0x8B)) == 0xC3 {
        // two lights (136C84)
        let s1 = sum(tab(a, at(0xE)), tab(b, at(0x15)), tab(c, at(0x1C)));
        let s2 = sum(tab(c, at(0x23)), tab(a, at(0x2A)), tab(b, at(0x31)));
        let mut l = at(0x3C);
        if let Some(t) = falloff(scale(s1, at(0x37)), at(0x4E), at(0x54)) {
            l = l.wrapping_add(t);
        }
        if let Some(t) = falloff(scale(s2, at(0x5F)), at(0x6F), at(0x75)) {
            l = l.wrapping_add(t);
        }
        clamp(l, at(0x80), at(0x87))
    } else {
        // three lights (136D10)
        let s1 = sum(tab(a, at(0xE)), tab(b, at(0x15)), tab(c, at(0x1C)));
        let s2 = sum(tab(c, at(0x23)), tab(a, at(0x2A)), tab(b, at(0x31)));
        let s3 = sum(tab(c, at(0x38)), tab(a, at(0x3F)), tab(b, at(0x46)));
        let (h1, h2, h3) = (scale(s1, at(0x4C)), scale(s2, at(0x56)), scale(s3, at(0x60)));
        let mut l = at(0x65);
        for (h, sq, k) in [(h1, 0x75, 0x7B), (h2, 0x90, 0x96), (h3, 0xAB, 0xB1)] {
            if let Some(t) = falloff(h, at(sq), at(k)) {
                l = l.wrapping_add(t);
            }
        }
        clamp(l, at(0xBC), at(0xC3))
    }
}

/// One light of a light routine's template: its three distance-table
/// sites (x, y, z), its strength site, the site that names its falloff
/// dword, and the surface field that dword goes to.
type LightSites = ([u32; 3], u32, u32, u32);

/// 15BCF6 / 15BD78 / 15BE4D (158C18's routines for 1..3 lights): make a
/// surface's light routine. The template's immediates are patched - each
/// light's three distance tables (125EC0 + 4 x its offsets [158C40..]),
/// its strength [158C28..], its falloff dword (copied to the surface's
/// +8, +0Ch, +10h, and the template pointed at it), the base light
/// [158C64] - and the template copied to the buffer at [136909], which
/// the surface's +14h then names and [136909] moves past. EAX 8.
pub fn make_light(m: &mut Machine, lights: u32, surf: u32) -> u32 {
    let tab = |v: u32| v.wrapping_mul(4).wrapping_add(0x12_5EC0);
    const ONE: [LightSites; 1] = [([0x13_6C45, 0x13_6C3B, 0x13_6C51], 0x13_6C6D, 0x13_6C57, 8)];
    const TWO: [LightSites; 2] = [
        ([0x13_6C99, 0x13_6C92, 0x13_6CA0], 0x13_6CD8, 0x13_6CBB, 8),
        ([0x13_6CB5, 0x13_6CAE, 0x13_6CA7], 0x13_6CF9, 0x13_6CE3, 0xC),
    ];
    const THREE: [LightSites; 3] = [
        ([0x13_6D25, 0x13_6D1E, 0x13_6D2C], 0x13_6D8B, 0x13_6D5C, 8),
        ([0x13_6D41, 0x13_6D3A, 0x13_6D33], 0x13_6DA6, 0x13_6D66, 0xC),
        ([0x13_6D56, 0x13_6D4F, 0x13_6D48], 0x13_6DC1, 0x13_6D70, 0x10),
    ];
    let (template, size, per, base): (u32, u32, &[LightSites], u32) = match lights {
        1 => (0x13_6C30, 0x15, &ONE, 0x13_6C4A),
        2 => (0x13_6C84, 0x23, &TWO, 0x13_6CC0),
        _ => (0x13_6D10, 0x33, &THREE, 0x13_6D75),
    };
    for (k, (sites, strength, falloff, field)) in per.iter().enumerate() {
        let k = k as u32 * 4;
        // the light's offsets: x [158C40+k], y [158C4C+k], z [158C58+k]
        let (x, y, z) = (tab(m.r32(0x15_8C40 + k)), tab(m.r32(0x15_8C4C + k)), tab(m.r32(0x15_8C58 + k)));
        m.w32(sites[0], x);
        m.w32(sites[1], y);
        m.w32(sites[2], z);
        let (st, fo) = (m.r32(0x15_8C28 + k), m.r32(0x15_8C34 + k));
        m.w32(*strength, st);
        m.w32(surf.wrapping_add(*field), fo);
        m.w32(*falloff, surf.wrapping_add(*field));
    }
    m.w32(base, m.r32(0x15_8C64));
    let dst = m.r32(0x13_6909);
    m.w32(surf.wrapping_add(0x14), dst);
    for i in 0..size {
        let v = m.r32(template + 4 * i);
        m.w32(dst.wrapping_add(4 * i), v);
        if m.faulted() {
            return 8;
        }
    }
    m.w32(0x13_6909, dst.wrapping_add(4 * size));
    8
}

/// A depth's reciprocal for the lit drawer: 4000h:0 / depth, or 0 where
/// the division overflows (depth 4000h or less) - the game's divide-error
/// handler steps over the `div` with EAX = 0.
fn qdiv(d: u32) -> u32 {
    if d > 0x4000 {
        ((0x4000u64 << 32) / d as u64) as u32
    } else {
        0
    }
}

/// 155920: an untextured lit span - the surface's colour (+40h, its low
/// byte) through the shade table the light gives, the light worked out
/// by the surface's light routine every 16 pixels and stepped between,
/// drawn in pixel pairs; a remainder by the unrolled tail 155880 (9 bytes
/// a pixel), its light step from the remainder's reciprocal (147980). The
/// shade table for a run stays in the 64 KB page of the run's starting
/// light; the light's bits 8..15 pick the table in it.
fn lit(m: &mut Machine, surf: u32, span: u32, dst: u32, count: u32, x: u32) {
    let at = |o: u32| surf.wrapping_add(o);
    let s58 = m.r32(at(0x58));
    let mut depth = m.r32(span.wrapping_add(8));
    m.w32(0x15_5984, s58.wrapping_add(s58));
    let q = qdiv(depth);
    let mut xt = m.r32(x.wrapping_mul(4).wrapping_add(m.r32(0x15_593F)));
    let l0 = light(m, m.r32(at(0x14)), m.r32(0x15_5944), xt, q);
    if m.faulted() {
        return;
    }
    m.w32(0x15_5911, l0);
    let mut edi = dst;
    let mut rem = count;
    if (count as i32) >= 16 {
        let colour = m.r32(at(0x40));
        m.w8(0x15_59B9, colour as u8);
        m.w32(0x15_5A21, (count & !0xF).wrapping_add(edi));
        loop {
            depth = depth.wrapping_add(m.r32(0x15_5984));
            let q = qdiv(depth);
            xt = xt.wrapping_add(m.r32(0x15_5996));
            let l1 = light(m, m.r32(at(0x14)), m.r32(0x15_599B), xt, q);
            if m.faulted() {
                return;
            }
            let lp = m.r32(0x15_5911);
            m.w32(0x15_5911, l1);
            let step = ((l1.wrapping_sub(lp) as i32) >> 3) as u32;
            let mut ptr = (lp & 0xFFFF_FF00) | m.r8(0x15_59B9) as u32;
            let mut c = lp;
            for k in 0..8u32 {
                ptr = (ptr & 0xFFFF_00FF) | (c & 0xFF00);
                c = c.wrapping_add(step);
                let p = m.r8(ptr);
                if m.faulted() {
                    return;
                }
                store16(m, edi.wrapping_add(1 + 2 * k), u16::from_le_bytes([p, p]));
                if m.faulted() {
                    return;
                }
            }
            edi = edi.wrapping_add(16);
            if edi == m.r32(0x15_5A21) {
                break;
            }
        }
        rem = count & 0xF;
        if rem == 0 {
            return;
        }
    }
    // 155A31: the remainder
    xt = xt.wrapping_add(m.r32(rem.wrapping_mul(4).wrapping_add(m.r32(0x15_5A34))));
    let d = rem.wrapping_mul(m.r32(at(0x5C))).wrapping_add(depth);
    let le = light(m, m.r32(at(0x14)), m.r32(0x15_5A4B), xt, qdiv(d));
    if m.faulted() {
        return;
    }
    let lp = m.r32(0x15_5911);
    let mut ptr = (lp & 0xFFFF_FF00) | m.r8(at(0x40)) as u32;
    let r = m.r32(rem.wrapping_mul(4).wrapping_add(m.r32(0x15_5A66)));
    let step = ((le.wrapping_sub(lp).wrapping_mul(r) as i32) >> 16) as u32;
    let off = m.r16(rem.wrapping_mul(2).wrapping_add(m.r32(0x15_5A6E))) as u32;
    m.w8(off.wrapping_add(0x15_5880), 0xC3);
    if m.faulted() {
        return;
    }
    let mut c = lp;
    let mut k = 0u32;
    while k * 9 < off {
        ptr = (ptr & 0xFFFF_00FF) | (c & 0xFF00);
        c = c.wrapping_add(step);
        let p = m.r8(ptr);
        if m.faulted() {
            return;
        }
        m.w8(edi.wrapping_add(1 + k), p);
        if m.faulted() {
            return;
        }
        k += 1;
    }
    m.w8(off.wrapping_add(0x15_5880), 0x8A);
}

/// 156A94: a textured span lit by the surface's generated light routine
/// (+14h): the light worked out at the start and end of every 16-pixel
/// run (and at the remainder's last pixel), the texture drawn by the
/// texture's own pixel routine (+44h, pixcomp.rs) with the light stepped
/// per pixel pair. Unlike the unlit drawers the coordinate has u in its
/// high word and v in its low; the run's steps are u's << 12 over v's >> 4.
/// The remainder's steps come from the exact coordinates at its last
/// pixel (depth + (n - 1) x +5Ch) times 0FFFFh / n (147980); the routine
/// is entered at its start with a `ret` patched over pixel n's first byte
/// (offsets 156A00), the byte put back to 0Fh after.
fn tex_lit(m: &mut Machine, surf: u32, span: u32, dst: u32, count: u32, x: u32) {
    let at = |o: u32| surf.wrapping_add(o);
    let code = |m: &Machine, a: u32| m.r32(a);
    let mut depth = m.r32(span.wrapping_add(8));
    let pix = m.r32(at(0x44));
    let lr = m.r32(at(0x14));
    m.w32(0x15_6A40, pix);
    m.w32(0x15_6A44, lr);
    let rz = recip(m, 0x15_6AB7, depth);
    let xt = m.r32(x.wrapping_mul(4).wrapping_add(code(m, 0x15_6AC4)));
    m.w32(0x15_6A60, xt);
    if m.faulted() {
        return;
    }
    let l0 = light(m, m.r32(0x15_6A44), m.r32(0x15_6AC9), xt, rz);
    if m.faulted() {
        return;
    }
    m.w32(0x15_6A48, l0);
    let row = m.r32(ROW);
    let u0 = x
        .wrapping_mul(m.r32(at(0x24)))
        .wrapping_add(row.wrapping_mul(m.r32(at(0x28))).wrapping_add(m.r32(at(0x2C))));
    m.w32(0x15_6A54, u0);
    m.w32(0x15_6A5C, imul_hi(u0, rz));
    let v0 = row
        .wrapping_mul(m.r32(at(0x34)))
        .wrapping_add(m.r32(at(0x38)))
        .wrapping_add(x.wrapping_mul(m.r32(at(0x30))));
    m.w32(0x15_6A50, v0);
    m.w32(0x15_6A58, imul_hi(v0, rz));
    if m.faulted() {
        return;
    }
    let mut edi = dst;
    let mut rem = count;
    if (count as i32) >= 16 {
        m.w32(0x15_6B8E, m.r32(at(0x58)));
        m.w32(0x15_6B88, m.r32(at(0x54)));
        m.w32(0x15_6B7E, m.r32(at(0x50)));
        m.w32(0x15_6BF4, m.r32(at(0x18)));
        let end = (count & !0xF).wrapping_add(edi);
        for _ in 0..3 {
            m.w32(0x15_6C10, end);
        }
        let mut esi = m.r32(0x15_6A48);
        if m.faulted() {
            return;
        }
        loop {
            m.w32(0x15_6A60, m.r32(0x15_6A60).wrapping_add(m.r32(0x15_6B74)));
            m.w32(0x15_6A54, m.r32(0x15_6A54).wrapping_add(m.r32(0x15_6B7E)));
            m.w32(0x15_6A50, m.r32(0x15_6A50).wrapping_add(m.r32(0x15_6B88)));
            depth = depth.wrapping_add(m.r32(0x15_6B8E));
            let rz = recip(m, 0x15_6B9F, depth);
            let l1 = light(m, m.r32(0x15_6A44), m.r32(0x15_6BAE), m.r32(0x15_6A60), rz);
            if m.faulted() {
                return;
            }
            let hu = imul_hi(rz, m.r32(0x15_6A54));
            let old_u = m.r32(0x15_6A5C);
            m.w32(0x15_6A5C, hu);
            let du = hu.wrapping_sub(old_u);
            let hv = imul_hi(rz, m.r32(0x15_6A50));
            let old_v = m.r32(0x15_6A58);
            m.w32(0x15_6A58, hv);
            let dv = hv.wrapping_sub(old_v);
            let coord = ((old_u << 16) | (old_v & 0xFFFF)).wrapping_add(m.r32(0x15_6BF4));
            let step = ((du << 12) & 0xFFFF_0000) | (((dv as i32) >> 4) as u32 & 0xFFFF);
            let lstep = ((l1.wrapping_sub(esi) as i32) >> 3) as u32;
            if m.faulted() {
                return;
            }
            crate::pixcomp::run(m, m.r32(0x15_6A40), coord, step, esi, lstep, edi);
            if m.faulted() {
                return;
            }
            edi = edi.wrapping_add(16);
            esi = l1;
            if edi == m.r32(0x15_6C10) {
                break;
            }
        }
        m.w32(0x15_6A48, esi);
        rem = count & 0xF;
        if rem == 0 {
            return;
        }
    }
    // 156C2B: the remainder
    let d = rem.wrapping_sub(1).wrapping_mul(m.r32(at(0x5C))).wrapping_add(depth);
    let rz = recip(m, 0x15_6C40, d);
    let xr = m.r32(rem.wrapping_mul(4).wrapping_add(code(m, 0x15_6C4C)));
    let xe = m.r32(0x15_6A60).wrapping_add(xr);
    if m.faulted() {
        return;
    }
    let le = light(m, m.r32(0x15_6A44), m.r32(0x15_6C59), xe, rz);
    if m.faulted() {
        return;
    }
    m.w32(0x15_6A4C, le);
    let hu = imul_hi(m.r32(at(0x24)).wrapping_mul(rem).wrapping_add(m.r32(0x15_6A54)), rz);
    let hv = imul_hi(m.r32(at(0x30)).wrapping_mul(rem).wrapping_add(m.r32(0x15_6A50)), rz);
    let old_u = m.r32(0x15_6A5C);
    let old_v = m.r32(0x15_6A58);
    let ru = m.r32(rem.wrapping_mul(4).wrapping_add(code(m, 0x15_6C9C)));
    let rv = m.r32(rem.wrapping_mul(4).wrapping_add(code(m, 0x15_6CA4)));
    let su = hu.wrapping_sub(old_u).wrapping_mul(ru);
    let sv = ((hv.wrapping_sub(old_v).wrapping_mul(rv) as i32) >> 16) as u32;
    let step = (su & 0xFFFF_0000) | (sv & 0xFFFF);
    let off = m.r32(rem.wrapping_mul(4).wrapping_add(code(m, 0x15_6CB7)));
    let coord = ((old_u << 16) | (old_v & 0xFFFF)).wrapping_add(m.r32(at(0x18)));
    let esi = m.r32(0x15_6A48);
    let lstep = ((m.r32(0x15_6A4C).wrapping_sub(esi) as i32) >> 3) as u32;
    let routine = m.r32(0x15_6A40);
    let patch = off.wrapping_add(routine);
    if m.faulted() {
        return;
    }
    m.w8(patch, 0xC3);
    if m.faulted() {
        return;
    }
    crate::pixcomp::run(m, routine, coord, step, esi, lstep, edi);
    if m.faulted() {
        return;
    }
    m.w8(patch, 0x0F);
}

/// One 64 x 64 drawer's layout (12A740's surfaces: 156E60 unlit, 157240
/// through the shade table +14h).
struct Tile {
    /// The reciprocal sites: the start, the loop, the remainder.
    recip: [u32; 3],
    /// The loop's patched immediates: depth (+58h), u (+50h), v (+54h),
    /// the coordinate offset (+18h).
    depth_imm: u32,
    u_imm: u32,
    v_imm: u32,
    off_imm: u32,
    /// The shade table's immediate (157240), and its loop's end address.
    shade_imm: Option<u32>,
    end_imm: u32,
    /// The tail, its per-pixel stride and offsets (words), and the byte
    /// put back after it.
    tail: u32,
    tail_offsets: u32,
}

const T60: Tile = Tile {
    recip: [0x15_6E74, 0x15_6F07, 0x15_7090],
    depth_imm: 0x15_6EE9,
    u_imm: 0x15_6EEE,
    v_imm: 0x15_6EF4,
    off_imm: 0x15_6F19,
    shade_imm: None,
    end_imm: 0,
    tail: 0x15_6D40,
    tail_offsets: 0x15_6D20,
};

const T40: Tile = Tile {
    recip: [0x15_7254, 0x15_72F4, 0x15_74B1],
    depth_imm: 0x15_72D6,
    u_imm: 0x15_72DB,
    v_imm: 0x15_72E1,
    off_imm: 0x15_7306,
    shade_imm: Some(0x15_730B),
    end_imm: 0x15_7486,
    tail: 0x15_7100,
    tail_offsets: 0x15_7600,
};

/// A 64 x 64 texel's index: the coordinate's bits 8..13 (u) under its
/// bits 24..29 (v).
fn tile_index(c: u32) -> u32 {
    (((c >> 16) & 0xFF00) | ((c >> 8) & 0xFF)) & 0x3F3F
}

/// The run's step: the target less the coordinate, each half / 16 (the
/// low half's top 4 bits dropped and its bit 11 extended).
fn tile_step(target: u32, c: u32) -> u32 {
    let s = ((target.wrapping_sub(c) as i32) >> 4) as u32;
    let lo = (((s as u16) << 4) as i16 >> 4) as u16;
    (s & 0xFFFF_0000) | lo as u32
}

/// The coordinate's whole parts from u and v and a reciprocal: v's
/// product's high half over u's product >> 16 (`shr` at the start and
/// the remainder, `sar` in the loop).
fn tile_coord(u: u32, v: u32, r: u32, sar: bool) -> u32 {
    let hu = u.wrapping_mul(r);
    let lo = if sar { ((hu as i32) >> 16) as u32 } else { hu >> 16 };
    (v.wrapping_mul(r) & 0xFFFF_0000) | (lo & 0xFFFF)
}

fn tile(m: &mut Machine, t: &Tile, surf: u32, span: u32, dst: u32, count: u32, x: u32) {
    let at = |o: u32| surf.wrapping_add(o);
    let rtab = |m: &Machine, site: u32, d: u32| m.r32(((d >> 13) & 0xFFFF).wrapping_mul(4).wrapping_add(m.r32(site)));
    let mut depth = m.r32(span.wrapping_add(8));
    let rc = rtab(m, t.recip[0], depth);
    let row = m.r32(ROW);
    let mut v = x
        .wrapping_mul(m.r32(at(0x30)))
        .wrapping_add(m.r32(at(0x38)))
        .wrapping_add(row.wrapping_mul(m.r32(at(0x34))));
    let mut u = row
        .wrapping_mul(m.r32(at(0x28)))
        .wrapping_add(m.r32(at(0x2C)))
        .wrapping_add(x.wrapping_mul(m.r32(at(0x24))));
    let off = m.r32(at(0x18));
    m.w32(t.off_imm, off);
    let mut c = off.wrapping_add(tile_coord(u, v, rc, false));
    if m.faulted() {
        return;
    }
    let mut edi = dst;
    let mut rem = count;
    if (count as i32) >= 16 {
        if t.shade_imm.is_some() {
            m.w32(t.end_imm, (count & !0xF).wrapping_add(edi));
        }
        m.w32(t.u_imm, m.r32(at(0x50)));
        m.w32(t.v_imm, m.r32(at(0x54)));
        m.w32(t.depth_imm, m.r32(at(0x58)));
        if let Some(s) = t.shade_imm {
            m.w32(s, m.r32(at(0x14)));
        }
        let tex = m.r32(at(0x40));
        if m.faulted() {
            return;
        }
        let mut runs = count >> 4;
        loop {
            depth = depth.wrapping_add(m.r32(t.depth_imm));
            u = u.wrapping_add(m.r32(t.u_imm));
            v = v.wrapping_add(m.r32(t.v_imm));
            let r = rtab(m, t.recip[1], depth);
            let target = tile_coord(u, v, r, true).wrapping_add(m.r32(t.off_imm));
            let step = tile_step(target, c);
            let table = t.shade_imm.map(|s| m.r32(s));
            if m.faulted() {
                return;
            }
            for k in 0..8u32 {
                let i1 = tile_index(c);
                c = c.wrapping_add(step);
                let i2 = tile_index(c);
                c = c.wrapping_add(step);
                let (mut a, mut b) = (m.r8(tex.wrapping_add(i1)), m.r8(tex.wrapping_add(i2)));
                if let Some(tb) = table {
                    a = shaded(m, tb, a);
                    b = shaded(m, tb, b);
                }
                if m.faulted() {
                    return;
                }
                store16(m, edi.wrapping_add(1 + 2 * k), u16::from_le_bytes([a, b]));
                if m.faulted() {
                    return;
                }
            }
            edi = edi.wrapping_add(16);
            match t.shade_imm {
                None => {
                    runs = runs.wrapping_sub(1);
                    if runs == 0 {
                        break;
                    }
                }
                Some(_) => {
                    if edi == m.r32(t.end_imm) {
                        break;
                    }
                }
            }
        }
        rem = count & 0xF;
        if rem == 0 {
            return;
        }
    }
    // the remainder: the exact coordinate at pixel `rem`, the step from
    // 148980 (v's) and 147980 (u's), the tail entered with a `ret`
    let d = rem.wrapping_mul(m.r32(at(0x5C))).wrapping_add(depth);
    let r = rtab(m, t.recip[2], d);
    let ve = m.r32(at(0x30)).wrapping_mul(rem).wrapping_add(v).wrapping_mul(r);
    let ue = m.r32(at(0x24)).wrapping_mul(rem).wrapping_add(u).wrapping_mul(r) >> 16;
    let e = ((ve & 0xFFFF_0000) | (ue & 0xFFFF)).wrapping_add(m.r32(at(0x18))).wrapping_sub(c);
    let lo = (e as u16 as i16 as i32) as u32;
    let hi = ((e as i32) >> 16) as u32;
    let t1 = m.r32(rem.wrapping_mul(4).wrapping_add(0x14_8980));
    let t2 = m.r32(rem.wrapping_mul(4).wrapping_add(0x14_7980));
    let slo = imul_hi(lo, t1);
    let step = (hi.wrapping_mul(t2) & 0xFFFF_0000) | (slo & 0xFFFF);
    let off = m.r16(rem.wrapping_mul(2).wrapping_add(t.tail_offsets)) as u32;
    let patch = off.wrapping_add(t.tail);
    if m.faulted() {
        return;
    }
    m.w8(patch, 0xC3);
    let table = t.shade_imm.map(|_| m.r32(at(0x14)));
    let tex = m.r32(at(0x40));
    if m.faulted() {
        return;
    }
    let stride = if table.is_some() { 0x13 } else { 0x11 };
    let mut k = 0u32;
    while k * stride < off {
        let i = tile_index(c);
        c = c.wrapping_add(step);
        let mut p = m.r8(tex.wrapping_add(i));
        if let Some(tb) = table {
            p = shaded(m, tb, p);
        }
        if m.faulted() {
            return;
        }
        m.w8(edi.wrapping_add(1 + k), p);
        if m.faulted() {
            return;
        }
        k += 1;
    }
    m.w8(patch, 0x8B);
}

/// The 16-pixel drawers' prologue on a surface's first span: its per-run
/// steps doubled, +3Ch moved past the prologue.
fn double_steps(m: &mut Machine, surf: u32, next: u32) {
    for o in [0x50, 0x54, 0x58] {
        let a = surf.wrapping_add(o);
        m.w32(a, m.r32(a) << 1);
    }
    m.w32(surf.wrapping_add(0x3C), next);
}

/// Draw a span with `drawer` if it's one of the ported textured drawers;
/// false (nothing done) otherwise. Arguments as the span loop passes
/// them (EAX, ESI, EDI, EBP, EBX).
pub fn draw_span(m: &mut Machine, drawer: u32, surf: u32, span: u32, dst: u32, count: u32, x: u32) -> bool {
    match drawer {
        0x15_5D20 => persp(m, &D20, surf, span, dst, count, x),
        0x15_5F60 => {
            double_steps(m, surf, 0x15_5F70);
            persp(m, &F70, surf, span, dst, count, x)
        }
        0x15_5F70 => persp(m, &F70, surf, span, dst, count, x),
        0x15_6460 => persp(m, &S8, surf, span, dst, count, x),
        0x15_66B4 => {
            double_steps(m, surf, 0x15_66C4);
            persp(m, &S16, surf, span, dst, count, x)
        }
        0x15_66C4 => persp(m, &S16, surf, span, dst, count, x),
        0x15_5920 => lit(m, surf, span, dst, count, x),
        0x15_6A80 => {
            // the first span: the steps doubled, +18h's halves swapped
            double_steps(m, surf, 0x15_6A94);
            let a = surf.wrapping_add(0x18);
            m.w32(a, m.r32(a).rotate_left(16));
            tex_lit(m, surf, span, dst, count, x)
        }
        0x15_6A94 => tex_lit(m, surf, span, dst, count, x),
        0x15_6E60 => tile(m, &T60, surf, span, dst, count, x),
        0x15_7240 => tile(m, &T40, surf, span, dst, count, x),
        _ => return false,
    }
    true
}

// --- The set-up drawers (12A009's entries 0, 1, 4 and 12A7A0) ---------------
//
// A surface's first span goes through a set-up drawer: it gathers the
// surface's lights (15BC42 or 15BC9C), picks the real drawer from a table
// by the result (0: none lit, 4: a constant shade, 8: a generated light
// routine), stores it in +3Ch, adjusts +40h, and jumps to it with the
// span loop's registers (render.rs `span` re-dispatches on +3Ch).

/// The high dword of a signed 32 x 32 product (`imul` one-operand: EDX).
fn hi(a: u32, b: u32) -> u32 {
    (((a as i32 as i64) * (b as i32 as i64)) >> 32) as u32
}

/// `idiv` of EDX:EAX = 1:0 by `d` (2^32 / d, rounding toward zero), with
/// the game's divide-error handler: a zero divisor or a quotient that
/// doesn't fit (|d| <= 1) gives EAX = 0.
fn one_over(d: u32) -> u32 {
    let d = d as i32 as i64;
    if d == 0 {
        return 0;
    }
    let q = (1i64 << 32) / d;
    if q > i32::MAX as i64 || q < i32::MIN as i64 { 0 } else { q as u32 }
}

/// 13749E: a vector (EAX, EDX, EBX) through a 3 x 3 fixed-point matrix
/// at ECX: each component x 16 times a row, the high dwords summed.
pub fn transform(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let (x, y, z) = (x.wrapping_mul(16), y.wrapping_mul(16), z.wrapping_mul(16));
    let at = |i: u32| m.r32(mat.wrapping_add(4 * i));
    let r0 = hi(x, at(0)).wrapping_add(hi(y, at(1))).wrapping_add(hi(z, at(2)));
    let r1 = hi(x, at(3)).wrapping_add(hi(y, at(4))).wrapping_add(hi(z, at(5)));
    let r2 = hi(z, at(8)).wrapping_add(hi(x, at(6))).wrapping_add(hi(y, at(7)));
    (r0, r1, r2)
}

/// What a light callback leaves: carry clear (go on), carry set (stop:
/// the gathering gives 0), or the third point light made (the gathering
/// gives the 3-light maker's 8).
enum Lit {
    Go,
    Stop,
    Three,
}

/// 15BF75, a point light (list entry `e`: position +4..+0Ch, strength
/// +10h, reach +14h): the surface's distance from it along its normal
/// (+48h) past the face's plane (+14h) gives the falloff [158C28 + k] and
/// 40000000h / d [158C34 + k]; the light's offset from the object, through
/// the object's matrix (13749E), >> 8 to [158C40/4C/58 + k]. k (EBP) goes
/// up by 4; the third light goes straight to the 3-light maker.
fn point(m: &mut Machine, surf: u32, e: u32, k: &mut u32) -> Lit {
    let nrm = m.r32(surf.wrapping_add(0x48));
    let (n0, n1, n2) = (m.r32(nrm), m.r32(nrm.wrapping_add(4)), m.r32(nrm.wrapping_add(8)));
    let a = n0.wrapping_mul(m.r32(e.wrapping_add(4)));
    let b = n1.wrapping_mul(m.r32(e.wrapping_add(8)));
    let c = n2.wrapping_mul(m.r32(e.wrapping_add(0xC)));
    let face = m.r32(surf);
    let t = a.wrapping_add(c).wrapping_add(b);
    let p = m.r32(face.wrapping_add(0x14));
    // sub; jle: t <= p, signed
    if (t as i32) <= (p as i32) {
        return Lit::Go;
    }
    let dist = t.wrapping_sub(p);
    let sq = hi(dist, dist);
    let reach = m.r32(e.wrapping_add(0x14));
    if (sq as i32) >= (reach as i32) {
        return Lit::Go;
    }
    // div ecx (EDX 0); the handler's EAX 0 on a zero divisor
    let q = if sq == 0 { 0 } else { reach / sq };
    let v = q.wrapping_mul(m.r32(e.wrapping_add(0x10)));
    if (v as i32) <= 0x100 {
        return Lit::Go;
    }
    m.w32(0x15_8C28u32.wrapping_add(*k), v);
    let f = if sq == 0 { 0 } else { 0x4000_0000 / sq };
    if (f as i32) <= 0x80 {
        return Lit::Go;
    }
    m.w32(0x15_8C34u32.wrapping_add(*k), f);
    let nrm = m.r32(surf.wrapping_add(0x48));
    let s = dist.wrapping_neg() << 16;
    let x = hi(m.r32(nrm), s).wrapping_sub(m.r32(e.wrapping_add(4)));
    let y = hi(m.r32(nrm.wrapping_add(4)), s).wrapping_sub(m.r32(e.wrapping_add(8)));
    let z = hi(m.r32(nrm.wrapping_add(8)), s).wrapping_sub(m.r32(e.wrapping_add(0xC)));
    let obj = m.r32(surf.wrapping_add(4));
    let x = x.wrapping_sub(m.r32(obj.wrapping_add(0x14)));
    let y = y.wrapping_sub(m.r32(obj.wrapping_add(0x18)));
    let z = z.wrapping_sub(m.r32(obj.wrapping_add(0x1C)));
    let mat = m.r32(obj.wrapping_add(8)).wrapping_add(0x1C20);
    let (x, y, z) = transform(m, x, y, z, mat);
    m.w32(0x15_8C40u32.wrapping_add(*k), ((x as i32) >> 8) as u32);
    m.w32(0x15_8C4Cu32.wrapping_add(*k), ((y as i32) >> 8) as u32);
    m.w32(0x15_8C58u32.wrapping_add(*k), ((z as i32) >> 8) as u32);
    *k = k.wrapping_add(4);
    if *k == 0xC { Lit::Three } else { Lit::Go }
}

/// 15C046 (15BC42's directional light: the normal through +48h) and
/// 15C08C (15BC9C's: the surface's own +50h/+54h/+58h): a light facing
/// the surface (the dot product negative) adds to the shade [158C64]; a
/// shade reaching [13691D] stops the gathering (EBP 0, carry set).
fn directional(m: &mut Machine, surf: u32, e: u32, k: &mut u32, own: bool) -> Lit {
    let (a, b, c) = if own {
        (m.r32(e.wrapping_add(4)).wrapping_mul(m.r32(surf.wrapping_add(0x50))),
         m.r32(e.wrapping_add(8)).wrapping_mul(m.r32(surf.wrapping_add(0x54))),
         m.r32(e.wrapping_add(0xC)).wrapping_mul(m.r32(surf.wrapping_add(0x58))))
    } else {
        let n = m.r32(surf.wrapping_add(0x48));
        (m.r32(e.wrapping_add(4)).wrapping_mul(m.r32(n)),
         m.r32(e.wrapping_add(8)).wrapping_mul(m.r32(n.wrapping_add(4))),
         m.r32(e.wrapping_add(0xC)).wrapping_mul(m.r32(n.wrapping_add(8))))
    };
    let t = a.wrapping_add(b);
    // add eax, ebx; jge: the true sum's sign
    if (t as i32 as i64) + (c as i32 as i64) >= 0 {
        return Lit::Go;
    }
    let s = t.wrapping_add(c);
    let add = if own {
        // 15C0A7: imul, sar 15
        ((s.wrapping_mul(m.r32(e.wrapping_add(0x10))) as i32) >> 15) as u32 & 0xFFFF_FF00
    } else {
        // 15C063: neg, imul, shr 15
        (s.wrapping_neg().wrapping_mul(m.r32(e.wrapping_add(0x10))) >> 15) & 0xFFFF_FF00
    };
    let shade = m.r32(0x15_8C64).wrapping_add(add);
    m.w32(0x15_8C64, shade);
    // sub; jg: [13691D] > shade, signed
    if (m.r32(0x13_691D) as i32) > (shade as i32) {
        return Lit::Go;
    }
    *k = 0;
    Lit::Stop
}

/// The light list's walk shared by 15BC42 and 15BC9C: each entry (18h
/// bytes, its light object first, -1 ending the list) through the
/// callback table `table` by the light's kind (+18h). The carry a bare
/// `ret` callback leaves is the previous `add esi, 18h`'s. The end:
/// 158C18[k] - 15BCE8 (no point light: the shade to +14h, 4) or the
/// maker for k / 4 lights (8). None where the walk meets a callback that
/// isn't one of the game's (a kind outside the tables: not modelled).
fn gather_walk(m: &mut Machine, surf: u32, mut e: u32, table: u32) -> Option<u32> {
    let mut k = 0u32;
    let mut carry = false;
    loop {
        let light = m.r32(e);
        if m.faulted() {
            return Some(0);
        }
        if light == 0xFFFF_FFFF {
            break;
        }
        // `inc eax` (the -1 test) then [eax + 17h]: the kind is at +18h
        let kind = m.r32(light.wrapping_add(0x18));
        let target = m.r32(kind.wrapping_add(table));
        if m.faulted() {
            return Some(0);
        }
        let r = match target {
            0x15_C045 | 0x15_C08A | 0x15_C08B => {
                if carry { Lit::Stop } else { Lit::Go }
            }
            0x15_BF75 => point(m, surf, e, &mut k),
            0x15_C046 => directional(m, surf, e, &mut k, false),
            0x15_C08C => directional(m, surf, e, &mut k, true),
            _ => return None,
        };
        if m.faulted() {
            return Some(0);
        }
        match r {
            Lit::Stop => return Some(0),
            Lit::Three => return Some(make_light(m, 3, surf)),
            Lit::Go => {}
        }
        let (n, c) = e.overflowing_add(0x18);
        e = n;
        carry = c;
    }
    Some(match k {
        0 => {
            let shade = m.r32(0x15_8C64);
            m.w32(surf.wrapping_add(0x14), shade);
            4
        }
        4 => make_light(m, 1, surf),
        8 => make_light(m, 2, surf),
        _ => make_light(m, 3, surf),
    })
}

/// 15BC42: the object's +39h bit 1 set, +60h = 2^32 / +5Ch, the shade
/// from the face's +1 byte (x 100h plus the immediate at 15BC61, which
/// 12A4F0 patches each frame - 186A0h unpatched; 0 if it reaches
/// [13691D]),
/// then the object's light list (its +4) through 158C0C's callbacks.
fn gather_face(m: &mut Machine, surf: u32) -> Option<u32> {
    let obj = m.r32(surf.wrapping_add(4));
    let d = m.r32(surf.wrapping_add(0x5C));
    let f = obj.wrapping_add(0x39);
    m.w8(f, m.r8(f) | 2);
    m.w32(surf.wrapping_add(0x60), one_over(d));
    let face = m.r32(surf);
    let shade = ((m.r8(face.wrapping_add(1)) as u32) << 8).wrapping_add(m.r32(0x15_BC61));
    if m.faulted() || shade >= m.r32(0x13_691D) {
        return Some(0);
    }
    m.w32(0x15_8C64, shade);
    let list = m.r32(m.r32(surf.wrapping_add(4)).wrapping_add(4));
    gather_walk(m, surf, list, 0x15_8C0C)
}

/// 15BC9C: +60h = 2^32 / +5Ch, the shade [136911] (0 from 3F00h on) plus
/// [136915], then the surface's own light list (+14h) through 158C00's.
fn gather_own(m: &mut Machine, surf: u32) -> Option<u32> {
    let d = m.r32(surf.wrapping_add(0x5C));
    m.w32(surf.wrapping_add(0x60), one_over(d));
    let base = m.r32(0x13_6911);
    if m.faulted() || base >= 0x3F00 {
        return Some(0);
    }
    m.w32(0x15_8C64, base.wrapping_add(m.r32(0x13_6915)));
    let list = m.r32(surf.wrapping_add(0x14));
    gather_walk(m, surf, list, 0x15_8C00)
}

/// 15BAC0: the face's two texture vectors (EDX: +0..+8 and +0Ch..+14h)
/// through the object's matrix (ECX) to +50h/+24h (>> 3), +28h, +2Ch and
/// +54h/+30h, +34h, +38h. Each vector's first component is patched into
/// two `mov eax, imm` (15BAE8/15BB0C, 15BB4D/15BB6E) the later rows run.
fn tex_vectors(m: &mut Machine, surf: u32, v: u32, mat: u32) {
    let at = |m: &Machine, i: u32| m.r32(mat.wrapping_add(4 * i));
    let s = |o: u32| surf.wrapping_add(o);
    for (base, sites, outs) in [
        (v, [0x15_BAE8u32, 0x15_BB0C], [0x50u32, 0x24, 0x28, 0x2C]),
        (v.wrapping_add(0xC), [0x15_BB4D, 0x15_BB6E], [0x54, 0x30, 0x34, 0x38]),
    ] {
        let a0 = m.r32(base);
        let a1 = m.r32(base.wrapping_add(4));
        m.w32(sites[0], a0);
        m.w32(sites[1], a0);
        let a2 = m.r32(base.wrapping_add(8));
        let r0 = hi(a0, at(m, 0)).wrapping_add(hi(a1, at(m, 1))).wrapping_add(hi(a2, at(m, 2)));
        m.w32(s(outs[0]), r0);
        m.w32(s(outs[1]), ((r0 as i32) >> 3) as u32);
        let x = m.r32(sites[0]);
        let r1 = hi(x, at(m, 3)).wrapping_add(hi(a1, at(m, 4))).wrapping_add(hi(a2, at(m, 5)));
        m.w32(s(outs[2]), r1);
        let x = m.r32(sites[1]);
        let r2 = hi(x, at(m, 6)).wrapping_add(hi(a1, at(m, 7))).wrapping_add(hi(a2, at(m, 8)));
        m.w32(s(outs[3]), r2);
    }
}

/// Run a set-up drawer's state work on `surf` (its first span); true if
/// `drawer` is one (render.rs `span` then dispatches on the new +3Ch, as
/// its `jmp` does), false otherwise. A light kind outside the game's
/// tables stops the machine (not modelled).
pub fn setup_drawer(m: &mut Machine, drawer: u32, surf: u32) -> bool {
    let s = |o: u32| surf.wrapping_add(o);
    // the picked drawer to +3Ch; false where the gathering wasn't modelled
    let pick = |m: &mut Machine, r: Option<u32>, table: u32| -> bool {
        match r {
            Some(r) => {
                let next = m.r32(r.wrapping_add(table));
                if !m.faulted() {
                    m.w32(s(0x3C), next);
                }
                true
            }
            None => {
                m.bound_stop();
                false
            }
        }
    };
    match drawer {
        // 12A700 / 12A7A0: the light's drawer from 12A01D; +40h becomes the
        // colour 149980[+40h's +1 byte]
        0x12_A700 | 0x12_A7A0 => {
            let r = if drawer == 0x12_A700 { gather_face(m, surf) } else { gather_own(m, surf) };
            if m.faulted() || !pick(m, r, 0x12_A01D) || m.faulted() {
                return true;
            }
            let p = m.r32(s(0x40));
            let c = m.r32(0x14_9980u32.wrapping_add(4 * m.r8(p.wrapping_add(1)) as u32));
            if !m.faulted() {
                m.w32(s(0x40), c);
            }
        }
        // 12A740: +40h to the texture (its record +0Ch, +0Eh on); the
        // drawer from 12A041; the 16-pixel steps (+24h, +30h, +5Ch << 4)
        0x12_A740 => {
            let b = m.r32(s(0x40));
            let rec = m.r32(b.wrapping_add(0xC));
            let t = rec.wrapping_add(m.r32(rec.wrapping_add(0xE)));
            if m.faulted() {
                return true;
            }
            m.w32(s(0x40), t);
            let r = gather_own(m, surf);
            if m.faulted() || !pick(m, r, 0x12_A041) || m.faulted() {
                return true;
            }
            let (a, d, b) = (m.r32(s(0x24)), m.r32(s(0x30)), m.r32(s(0x5C)));
            m.w32(s(0x50), a << 4);
            m.w32(s(0x54), d << 4);
            m.w32(s(0x58), b << 4);
        }
        // 15BB8C: the texture record's pixel routine (+0Ah) to +44h, its
        // first dword to +4Ch, its texels to +40h; the drawer from 12A029
        // (0Ch further on with |+5Ch| < 2^18: the 16-pixel ones); the
        // texture vectors (15BAC0); +18h the face's +0Ch less the start
        // coordinate (the u and v sums' halves)
        0x15_BB8C => {
            let p = m.r32(s(0x40));
            let rec = m.r32(p.wrapping_add(0xC));
            let first = m.r32(rec);
            let pix = m.r32(rec.wrapping_add(0xA));
            let tex = rec.wrapping_add(m.r32(rec.wrapping_add(0xE)));
            if m.faulted() {
                return true;
            }
            m.w32(s(0x44), pix);
            m.w32(s(0x4C), first);
            m.w32(s(0x40), tex);
            let r = gather_face(m, surf);
            if m.faulted() {
                return true;
            }
            let r = r.map(|r| {
                let ad = (m.r32(s(0x5C)) as i32).wrapping_abs() as u32;
                if ad >> 18 == 0 { r.wrapping_add(0xC) } else { r }
            });
            if !pick(m, r, 0x12_A029) || m.faulted() {
                return true;
            }
            let v = m.r32(m.r32(surf).wrapping_add(0x1C));
            let mat = m.r32(m.r32(s(4)).wrapping_add(8));
            if m.faulted() {
                return true;
            }
            tex_vectors(m, surf, v, mat);
            if m.faulted() {
                return true;
            }
            let w = m.r32(s(0x20));
            // the `imul` immediates XnGine's init patches (the view's
            // centre x and y; 186A0h unpatched)
            let e18 = m.r32(s(0x18)).wrapping_mul(m.r32(0x15_BBDE));
            let e1c = m.r32(s(0x1C)).wrapping_mul(m.r32(0x15_BBE5));
            let mul = |a: u32, b: u32| (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
            let u = mul(m.r32(s(0x24)), e18).wrapping_add(mul(m.r32(s(0x28)), e1c)).wrapping_add(mul(m.r32(s(0x2C)), w));
            let t = mul(m.r32(s(0x30)), e18).wrapping_add(mul(m.r32(s(0x34)), e1c)).wrapping_add(mul(m.r32(s(0x38)), w));
            let c = ((t >> 10) as u32 & 0xFFFF_0000) | ((u >> 26) as u32 & 0xFFFF);
            let base = m.r32(m.r32(surf).wrapping_add(0xC));
            if !m.faulted() {
                m.w32(s(0x18), base.wrapping_sub(c));
            }
        }
        _ => return false,
    }
    true
}
