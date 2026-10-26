//! XnGine's preparation of a loaded 3D model (13FE15), run by the model
//! cache on every model it loads: an old model's (before "v2.6") point
//! references scaled from vertex numbers to offsets, the textured planes'
//! texture axes (13FF0E/13FF65), each plane's distance (140790), the
//! model's radius (1407DE), the planes' normals (14081C/140845), then each
//! plane's +0Ch shifted left 4, and two checks that end the game through
//! DOS (a message by int 21h AH=9, then AX=4C00h).
//!
//! The model (offsets from its start): +0 version, +4 vertex count, +8
//! plane count, +0Ch radius, +10h frame count and +14h the frame table
//! (16 bytes a frame: vertices, normals, texture axes), +18h the texture
//! axes (18h bytes a plane), +30h the vertices (12 bytes), +34h the
//! normals (12 bytes a plane), +3Ch the planes. A plane: a byte point
//! count, +2 a word texture, then its points from +8 (8 bytes: +0 the
//! vertex's offset, +4 and +6 words u and v). XnGine reuses some point
//! fields: the plane's distance goes over the second point's u/v (+14h),
//! its texture axes' address over the third's (+1Ch).
//!
//! The scratch vectors at 120288.. (13FF65's and 140845's) are memory, as
//! in the original. Divisions are the game's handler's (an overflow or a
//! zero divisor gives 0). A count of 0 runs its loop round the 32 bits, as
//! `loop` and `dec/jne` do: the walk goes on until it faults.

use crate::collide;
use crate::machine::Machine;

/// 13FF65's and 140845's scratch: D1 (x, y, z) at 120288, D2 at 120294.
pub const D1: u32 = 0x12_0288;
pub const D2: u32 = 0x12_0294;
/// |D1|^2 >> 8 and the projection D1.D2 / that (13FF65).
pub const LEN: u32 = 0x12_02AC;
pub const PROJ: u32 = 0x12_02B0;
/// The version 13FE15 compares with: "v2.6".
pub const V26: u32 = 0x362E_3276;
/// The DOS messages of the two exits.
pub const MSG_OLD: u32 = 0x13_F700;
pub const MSG_BAD: u32 = 0x13_F728;

/// What the preparation reaches outside itself: the shut-downs before an
/// exit, by address, and the DOS message (int 21h AH=9, its address).
pub trait PrepHooks {
    fn shutdown(&mut self, m: &mut Machine, addr: u32);
    fn dos_print(&mut self, m: &mut Machine, msg: u32);
}

fn sx(v: u32) -> i64 {
    v as i32 as i64
}

/// A signed 64-bit dividend over a 32-bit divisor with the game's divide
/// handler (0 on a zero divisor or an overflow).
fn idiv(n: i64, d: u32) -> u32 {
    match n.checked_div(sx(d)) {
        Some(q) if q == q as i32 as i64 => q as u32,
        _ => 0,
    }
}

/// (v sign-extended) << 25 over d (13FF65's normalisations).
fn scale25(v: u32, d: u32) -> u32 {
    idiv(sx(v).wrapping_shl(25), d)
}

/// x*x + y*y + z*z, 64-bit (wrapping).
fn sq3(x: u32, y: u32, z: u32) -> i64 {
    sx(x).wrapping_mul(sx(x)).wrapping_add(sx(y).wrapping_mul(sx(y))).wrapping_add(sx(z).wrapping_mul(sx(z)))
}

fn vec(m: &Machine, a: u32) -> [u32; 3] {
    [m.r32(a), m.r32(a.wrapping_add(4)), m.r32(a.wrapping_add(8))]
}

/// a - b component by component into `to` (each stored before the next
/// is read, as the original does).
fn diff(m: &mut Machine, to: u32, a: u32, b: u32) -> [u32; 3] {
    let mut d = [0; 3];
    for (i, k) in [0u32, 4, 8].into_iter().enumerate() {
        d[i] = m.r32(a.wrapping_add(k)).wrapping_sub(m.r32(b.wrapping_add(k)));
        m.w32(to + k, d[i]);
    }
    d
}

fn put(m: &mut Machine, a: u32, v: [u32; 3]) {
    m.w32(a, v[0]);
    m.w32(a.wrapping_add(4), v[1]);
    m.w32(a.wrapping_add(8), v[2]);
}

/// The next plane after the one at `p` (its points past its 8 bytes).
fn next_plane(m: &Machine, p: u32) -> u32 {
    p.wrapping_add((m.r8(p) as u32) * 8 + 8)
}

/// 13FE15: prepare the model at `data`. None when it ended the game
/// (m.exit_code set) or faulted.
pub fn prepare(m: &mut Machine, h: &mut impl PrepHooks, data: u32) -> Option<()> {
    if m.r32(data) < V26 {
        if m.r32(data.wrapping_add(4)) >= 0x400 {
            return exit(m, h, false);
        }
        let mut planes = m.r32(data.wrapping_add(8));
        let mut p = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
        loop {
            let mut n = m.r8(p) as u32;
            let mut at = p.wrapping_add(8);
            loop {
                let v = m.r32(at);
                m.w32(at, v.wrapping_mul(3));
                at = at.wrapping_add(8);
                n = n.wrapping_sub(1);
                if n == 0 || m.faulted() {
                    break;
                }
            }
            p = next_plane(m, p);
            planes = planes.wrapping_sub(1);
            if planes == 0 || m.faulted() {
                break;
            }
        }
        if m.faulted() {
            return None;
        }
    }
    axes(m, data)?;
    distances(m, data)?;
    radius(m, data)?;
    normals(m, data, 8)?;
    let mut planes = m.r32(data.wrapping_add(8));
    let mut p = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
    loop {
        let v = m.r32(p.wrapping_add(0xC));
        m.w32(p.wrapping_add(0xC), v << 4);
        let n = m.r8(p) as u32;
        if m.faulted() {
            return None;
        }
        if n > 0x18 {
            return exit(m, h, false);
        }
        p = p.wrapping_add(n * 8 + 8);
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            break;
        }
    }
    let mut planes = m.r32(data.wrapping_add(8));
    let vertices = m.r32(data.wrapping_add(4)) as i32;
    let mut at = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
    loop {
        let mut n = m.r8(at) as u32;
        at = at.wrapping_add(8);
        loop {
            let off = m.r32(at);
            if m.faulted() {
                return None;
            }
            if off % 12 != 0 || (off / 12) as i32 >= vertices {
                return exit(m, h, true);
            }
            at = at.wrapping_add(8);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            return Some(());
        }
    }
}

/// 13FEEB (an old model of 400h vertices or more, or a plane of more than
/// 18h points) and 13FEC3 (a point that isn't a vertex; 152BA8 as well):
/// the shut-downs, the message and exit 0.
fn exit(m: &mut Machine, h: &mut impl PrepHooks, bad: bool) -> Option<()> {
    h.shutdown(m, 0x14_2764);
    if bad {
        h.shutdown(m, 0x15_2BA8);
    }
    for a in [0x12_A230, 0x14_3700, 0x14_9EF8] {
        h.shutdown(m, a);
    }
    h.dos_print(m, if bad { MSG_BAD } else { MSG_OLD });
    m.exit_code = Some(0);
    None
}

/// 13FF0E: the textured planes' (texture 100h and up) axes, for each frame
/// (the frame's vertices, normals and axes set from its table entry; once
/// with the model's own when it has no frames).
pub fn axes(m: &mut Machine, data: u32) -> Option<()> {
    let mut frame = 0u32;
    loop {
        if m.r32(data.wrapping_add(0x10)) != 0 {
            let e = (frame << 4).wrapping_add(m.r32(data.wrapping_add(0x14))).wrapping_add(data);
            for (k, field) in [(0u32, 0x30u32), (4, 0x34), (8, 0x18)] {
                let v = m.r32(e.wrapping_add(k));
                m.w32(data.wrapping_add(field), v);
            }
        }
        let mut out = m.r32(data.wrapping_add(0x18)).wrapping_add(data);
        let mut p = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
        let mut planes = m.r32(data.wrapping_add(8));
        loop {
            if m.r16(p.wrapping_add(2)) >= 0x100 {
                plane_axes(m, data, p, out);
            }
            if m.faulted() {
                return None;
            }
            out = out.wrapping_add(0x18);
            planes = planes.wrapping_sub(1);
            p = next_plane(m, p);
            if planes == 0 {
                break;
            }
        }
        frame = frame.wrapping_add(1);
        if frame as i32 >= m.r32(data.wrapping_add(0x10)) as i32 {
            return Some(());
        }
    }
}

/// 13FF65: plane `p`'s texture axes into `out` (six dwords): D1 = V1 - V0
/// and D2 = V2 - V1, D2 made square to D1, both scaled by 2^25 over their
/// squared lengths (>> 8); the axes from the second and third points' u
/// and v. Nothing written when either length is 0.
fn plane_axes(m: &mut Machine, data: u32, p: u32, out: u32) {
    let verts = m.r32(data.wrapping_add(0x30)).wrapping_add(data);
    let pts = p.wrapping_add(8);
    let at = |m: &Machine, k: u32| m.r32(pts.wrapping_add(k * 8)).wrapping_add(verts);
    let (v0, v1, v2) = (at(m, 0), at(m, 1), at(m, 2));
    let d1 = diff(m, D1, v1, v0);
    let len = (sq3(d1[0], d1[1], d1[2]) >> 8) as u32;
    if len == 0 {
        return;
    }
    m.w32(LEN, len);
    let mut d2 = diff(m, D2, v2, v1);
    let dot = (0..3).fold(0i64, |s, i| s.wrapping_add(sx(m.r32(D1 + 4 * i)).wrapping_mul(sx(m.r32(D2 + 4 * i)))));
    let q = idiv(dot.wrapping_shl(8), m.r32(LEN));
    m.w32(PROJ, q);
    for i in 0..3 {
        let t = (sx(m.r32(D1 + 4 * i)).wrapping_mul(sx(q)) >> 16) as u32;
        d2[i as usize] = m.r32(D2 + 4 * i).wrapping_sub(t);
        m.w32(D2 + 4 * i, d2[i as usize]);
    }
    let len = m.r32(LEN);
    for i in 0..3 {
        let v = scale25(m.r32(D1 + 4 * i), len);
        m.w32(D1 + 4 * i, v);
    }
    let d2 = vec(m, D2);
    let len2 = (sq3(d2[0], d2[1], d2[2]) >> 8) as u32;
    if len2 == 0 {
        return;
    }
    for i in 0..3 {
        let v = scale25(m.r32(D2 + 4 * i), len2);
        m.w32(D2 + 4 * i, v);
    }
    let (p1, p2) = (pts.wrapping_add(8), pts.wrapping_add(0x10));
    let q = m.r32(PROJ);
    for (k, o) in [(4u32, 0u32), (6, 0xC)] {
        let a = m.r16(p1.wrapping_add(k)) as i16 as i32 as u32;
        let b = m.r16(p2.wrapping_add(k)) as i16 as i32 as u32;
        let b = b.wrapping_sub((sx(a).wrapping_mul(sx(q)) >> 16) as u32);
        for i in 0..3 {
            let v = a.wrapping_mul(m.r32(D1 + 4 * i)).wrapping_add(b.wrapping_mul(m.r32(D2 + 4 * i)));
            m.w32(out.wrapping_add(o + 4 * i), v);
        }
    }
}

/// 140790: each plane's distance (its first point's vertex dot its
/// normal, 32-bit) at +14h and its texture axes' address at +1Ch.
pub fn distances(m: &mut Machine, data: u32) -> Option<()> {
    let verts = m.r32(data.wrapping_add(0x30)).wrapping_add(data);
    let mut normal = m.r32(data.wrapping_add(0x34)).wrapping_add(data);
    let mut axes = m.r32(data.wrapping_add(0x18)).wrapping_add(data);
    let mut p = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
    let mut planes = m.r32(data.wrapping_add(8));
    loop {
        let v = vec(m, verts.wrapping_add(m.r32(p.wrapping_add(8))));
        let n = vec(m, normal);
        let d = (0..3).fold(0u32, |s, i| s.wrapping_add(v[i].wrapping_mul(n[i])));
        m.w32(p.wrapping_add(0x14), d);
        m.w32(p.wrapping_add(0x1C), axes);
        axes = axes.wrapping_add(0x18);
        normal = normal.wrapping_add(0xC);
        p = next_plane(m, p);
        if m.faulted() {
            return None;
        }
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            return Some(());
        }
    }
}

/// 1407DE: the model's radius at +0Ch, the largest vertex length (14BC34
/// of the 64-bit square, compared signed; 0 at least).
pub fn radius(m: &mut Machine, data: u32) -> Option<()> {
    let mut n = m.r32(data.wrapping_add(4));
    let mut v = m.r32(data.wrapping_add(0x30)).wrapping_add(data);
    let mut r = 0u32;
    loop {
        let [x, y, z] = vec(m, v);
        if m.faulted() {
            return None;
        }
        let len = collide::isqrt(sq3(x, y, z) as u64, n);
        if (r as i32) < len as i32 {
            r = len;
        }
        v = v.wrapping_add(0xC);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    m.w32(data.wrapping_add(0xC), r);
    Some(())
}

/// 14081C(model, shift): each plane's normal from its first three points
/// (140845), into the normals array.
pub fn normals(m: &mut Machine, data: u32, shift: u32) -> Option<()> {
    let mut out = m.r32(data.wrapping_add(0x34)).wrapping_add(data);
    let mut p = m.r32(data.wrapping_add(0x3C)).wrapping_add(data);
    let mut planes = m.r32(data.wrapping_add(8));
    loop {
        plane_normal(m, data, p, out, shift);
        if m.faulted() {
            return None;
        }
        out = out.wrapping_add(0xC);
        p = next_plane(m, p);
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            return Some(());
        }
    }
}

/// 14BD09: a x b, each term's 64-bit difference rounded (+80h) >> 8.
fn cross(a: [u32; 3], b: [u32; 3]) -> [u32; 3] {
    let t = |i: usize, j: usize, k: usize, l: usize| {
        (sx(a[i]).wrapping_mul(sx(b[j])).wrapping_sub(sx(a[k]).wrapping_mul(sx(b[l]))).wrapping_add(0x80) >> 8) as u32
    };
    [t(1, 2, 2, 1), t(2, 0, 0, 2), t(0, 1, 1, 0)]
}

/// 140845: plane `p`'s normal: D1 = V1 - V0, D2 = V2 - V1 (into the
/// scratch), their cross product made unit (14BDF7), shifted right by
/// 10h - `shift` when that's positive.
fn plane_normal(m: &mut Machine, data: u32, p: u32, out: u32, shift: u32) {
    let verts = m.r32(data.wrapping_add(0x30)).wrapping_add(data);
    let pts = p.wrapping_add(8);
    let at = |m: &Machine, k: u32| m.r32(pts.wrapping_add(k * 8)).wrapping_add(verts);
    let (v0, v1, v2) = (at(m, 0), at(m, 1), at(m, 2));
    let d1 = diff(m, D1, v1, v0);
    let d2 = diff(m, D2, v2, v1);
    let [x, y, z] = cross(d1, d2);
    let (mut x, mut y, mut z) = collide::unit(x, y, z);
    let s = 0x10i32.wrapping_sub(shift as i32);
    if s > 0 {
        let s = (s & 31) as u32;
        x = ((x as i32) >> s) as u32;
        y = ((y as i32) >> s) as u32;
        z = ((z as i32) >> s) as u32;
    }
    put(m, out, [x, y, z]);
}
