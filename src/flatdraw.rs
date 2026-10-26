//! XnGine's flat (billboard) drawers: the set-up 155610 and the four span
//! drawers 157620, 157800, 157B20, 157E20.
//!
//! These are not the span loop's drawers. The flats queue (12A814 ->
//! 154E20) puts 155610 in a flat's surface (+3Ch) and inserts its polygon
//! through 158360; each of the flat's spans then goes through 155200's
//! `call [esi+3Ch]` (15527B) with ESI the surface (a patched immediate),
//! EDI the destination less one, EBP the count, EBX the start x and ECX
//! the depth. The first span reaches 155610, which only picks the drawer
//! into +3Ch and returns: that span draws nothing (kept).
//!
//! - **155610** (`setup`): +4Ch nonzero - a translucent flat - takes
//!   157E20. Otherwise the shade starts at (+44h >> 8 & FF00h) + the
//!   light level 12A4F0 patches into 155636, and grows by the scene's lights (136540.., 1Dh-byte records, at most
//!   [13690D] of them, 32 at most - a negative count is kept): a kind-8
//!   light adds its +0Ch << 8 and is tried again without advancing (kept:
//!   it repeats until the shade reaches the limit); another adds
//!   sqrt(d2) << 16 x +0Ch / d2 (15F50C's table square root; `idiv` under
//!   the divide-error handler) when the squared distance d2 (each axis
//!   `sar 8`, products truncated) is under its +14h. Reaching [13691D]
//!   picks 157620 (unlit), else +10h the shade and 157800. Past the fog
//!   start [14CC10] (+58h >> 8), the fog's [14CC0C] - over x [14CC14]
//!   gives the shaded pick 157B20 (+4Ch the fog) or, from 157620, 157800
//!   (+10h the fog).
//! - **The drawers** share a prologue (the texel position and its steps
//!   from the depth's reciprocal - the table XnGine's init patches into
//!   each drawer's `[ecx*4 + imm]`) and draw 8 pixels a run, then the
//!   remainder through a template whose pixel `n` start gets a patched
//!   `ret` (C3h, then 8Bh back) - the remainder's count indexes a table of
//!   offsets (157620: 157600, 157800: 12EF78, 157B20: 157B00, 157E20:
//!   157E00). A texel of 0 is transparent. 157620 writes the texel,
//!   157800 the shade table's entry (+10h, low byte the texel), 157B20 that
//!   entry through the fog table (+4Ch), 157E20 the blend table's entry
//!   (+4Ch + texel x 100h + the pixel under it). 157800/157B20/157E20
//!   patch their run step (and B20/E20 their pixel step) into their own
//!   code; the port writes them there and reads them back.
//!
//! A remainder offset (a count under 8, negative counts included) that
//! puts the `ret` inside the template off a pixel's start isn't modelled
//! (bound_stop); one outside the template leaves all 8 pixels to run.

use crate::machine::Machine;

/// The set-up the flats queue puts in a flat's surface.
pub const SETUP: u32 = 0x15_5610;
pub const UNLIT: u32 = 0x15_7620;
pub const SHADED: u32 = 0x15_7800;
pub const FOGGED: u32 = 0x15_7B20;
pub const BLEND: u32 = 0x15_7E20;

const LIGHTS: u32 = 0x13_6540;
const LIGHT_COUNT: u32 = 0x13_690D;
const LIMIT: u32 = 0x13_691D;
const FOG: u32 = 0x14_CC0C;
const FOG_START: u32 = 0x14_CC10;
const FOG_SCALE: u32 = 0x14_CC14;
const SQRT: u32 = 0x15_E500;
/// A kind-8 light's repeats before the port gives up (the original goes
/// on until the shade reaches the limit, wrapping: millions of repeats for
/// a step that wraps negative). Past what gen_flatdraw's budget (5M
/// instructions, ~9 a repeat) runs; a real light (+0Ch >= 100h) needs at
/// most 32K. Its aimed wraps need under 1K or over 4M. gen_flatpoly and
/// gen_poly's frames stop the original here (its next visit of 1556DB).
const REPEATS: u32 = 1 << 20;

fn sar(v: u32, n: u32) -> u32 {
    ((v as i32) >> n) as u32
}

fn imul(a: u32, b: u32) -> u32 {
    (a as i32).wrapping_mul(b as i32) as u32
}

/// 15F50C: the table square root (0 for 0).
pub fn sqrt(m: &Machine, v: u32) -> u32 {
    if v == 0 {
        return 0;
    }
    let mut b = v;
    let mut dl: u32 = 0;
    let mut cl = 31 - b.leading_zeros();
    if cl >= 0xC {
        cl -= 0xB;
        cl = (cl + (cl & 1)) & 0xFF;
        dl = (cl & 0xFF) >> 1;
        b >>= cl & 31;
    }
    let mut cl = b.trailing_zeros();
    cl -= cl & 1;
    b >>= cl & 31;
    cl >>= 1;
    let e = m.r8(SQRT.wrapping_add(b)) as u32;
    let cl = (cl + dl) & 0xFF;
    (e << (cl & 31)) >> 2
}

/// 155610 on surface `s`: the drawer to +3Ch (and +10h / +4Ch). None where
/// the port gives up on a kind-8 light's repeats.
pub fn setup(m: &mut Machine, s: u32) -> Option<()> {
    let f = |o: u32| s.wrapping_add(o);
    if m.r32(f(0x4C)) != 0 {
        if !m.faulted() {
            m.w32(f(0x3C), BLEND);
        }
        return Some(());
    }
    if m.faulted() {
        return Some(());
    }
    // 155634's addend: 12A4F0 patches the scene's light level in
    let mut ebp = (((m.r32(f(0x44)) >> 8) & 0xFF00).wrapping_add(m.r32(0x15_5636))) as i32;
    let mut edi = LIGHTS;
    let mut ecx = m.r32(LIGHT_COUNT) as i32;
    let lim = m.r32(LIMIT) as i32;
    if m.faulted() {
        return Some(());
    }
    let unlit = 'pick: {
        if ebp >= lim {
            break 'pick true;
        }
        if ecx == 0 {
            break 'pick false;
        }
        if ecx > 0x20 {
            ecx = 0x20;
        }
        let mut repeats = 0u32;
        loop {
            let kind = m.r32(edi.wrapping_add(0x18));
            if m.faulted() {
                return Some(());
            }
            if kind == 8 {
                let a = m.r32(edi.wrapping_add(0xC)) << 8;
                if m.faulted() {
                    return Some(());
                }
                ebp = ebp.wrapping_add(a as i32);
                if ebp >= lim {
                    break 'pick true;
                }
                repeats += 1;
                if repeats >= REPEATS {
                    m.bound_stop();
                    return None;
                }
                continue;
            }
            let dx = sar(m.r32(edi).wrapping_sub(m.r32(f(0x50))), 8);
            let dy = sar(m.r32(edi.wrapping_add(4)).wrapping_sub(m.r32(f(0x54))), 8);
            let dz = sar(m.r32(edi.wrapping_add(8)).wrapping_sub(m.r32(f(0x58))), 8);
            let d2 = imul(dx, dx).wrapping_add(imul(dy, dy)).wrapping_add(imul(dz, dz));
            let reach = m.r32(edi.wrapping_add(0x14));
            if m.faulted() {
                return Some(());
            }
            if (d2 as i32) < (reach as i32) {
                let r = sqrt(m, d2) << 16;
                let st = m.r32(edi.wrapping_add(0xC));
                if m.faulted() {
                    return Some(());
                }
                let p = (r as i32 as i64) * (st as i32 as i64);
                let q = crate::poly::idiv64((p >> 32) as u32, p as u32, d2);
                ebp = ebp.wrapping_add(q as i32);
                if ebp >= lim {
                    break 'pick true;
                }
            }
            edi = edi.wrapping_add(0x1D);
            ecx = ecx.wrapping_sub(1);
            if ecx == 0 {
                break 'pick false;
            }
        }
    };
    // the fog: past its start the shade (or the drawer) changes
    let fog = |m: &mut Machine| -> Option<u32> {
        let z = (m.r32(f(0x58)) >> 8).wrapping_sub(m.r32(FOG_START));
        if (z as i32) <= 0 {
            return None;
        }
        Some(imul(z, m.r32(FOG_SCALE)).wrapping_neg().wrapping_add(m.r32(FOG)))
    };
    if unlit {
        m.w32(f(0x3C), UNLIT);
        if let Some(v) = fog(m) {
            if !m.faulted() {
                m.w32(f(0x3C), SHADED);
                m.w32(f(0x10), v);
            }
        }
    } else {
        m.w32(f(0x10), ebp as u32);
        m.w32(f(0x3C), SHADED);
        if let Some(v) = fog(m) {
            if !m.faulted() {
                m.w32(f(0x3C), FOGGED);
                m.w32(f(0x4C), v);
            }
        }
    }
    Some(())
}

/// One drawer's layout: its reciprocal-table site, the remainder's offset
/// table, template and pixel stride, and the code words it patches.
struct Drawer {
    recip: u32,
    table: u32,
    template: u32,
    stride: u32,
    /// where the run step (EDX) is patched (0: none, kept in EDX)
    run_site: u32,
    /// where the pixel step (ECX) is patched (0: none, kept in ECX)
    step_site: u32,
}

const D620: Drawer = Drawer { recip: 0x15_762E, table: 0x15_7600, template: 0x15_7760, stride: 0x13, run_site: 0,
                              step_site: 0 };
const D800: Drawer = Drawer { recip: 0x15_780E, table: 0x12_EF78, template: 0x15_7960, stride: 0x15,
                              run_site: 0x15_7918, step_site: 0 };
const DB20: Drawer = Drawer { recip: 0x15_7B2E, table: 0x15_7B00, template: 0x15_7CA0, stride: 0x17,
                              run_site: 0x15_7C58, step_site: 0x15_7B99 };
const DE20: Drawer = Drawer { recip: 0x15_7E2E, table: 0x15_7E00, template: 0x15_7FA0, stride: 0x19,
                              run_site: 0x15_7F67, step_site: 0x15_7E98 };

/// A flat span through `drawer` (the surface's +3Ch) as 15527B calls it;
/// false for a drawer that isn't one of these (nothing done). 155610 only
/// picks the drawer.
pub fn span(m: &mut Machine, drawer: u32, s: u32, dst: u32, count: u32, x: u32, depth: u32) -> bool {
    let d = match drawer {
        SETUP => {
            setup(m, s);
            return true;
        }
        UNLIT => &D620,
        SHADED => &D800,
        FOGGED => &DB20,
        BLEND => &DE20,
        _ => return false,
    };
    draw(m, drawer, d, s, dst, count, x, depth);
    true
}

#[allow(clippy::too_many_arguments)]
fn draw(m: &mut Machine, kind: u32, d: &Drawer, s: u32, dst: u32, count: u32, x: u32, depth: u32) {
    let f = |o: u32| s.wrapping_add(o);
    // the prologue; the drawer's first `sub ebx, imm`: the init patches the view's width - 1 in
    let x = x.wrapping_sub(m.r32(kind.wrapping_add(2)));
    let r = m.r32(d.recip);
    let c = m.r32((depth >> 13).wrapping_mul(4).wrapping_add(r));
    if m.faulted() {
        return;
    }
    let a = imul(x, m.r32(f(0x24))).wrapping_add(m.r32(f(0x2C)));
    let a = imul(sar(a, 1), c).wrapping_sub(m.r32(f(0x18)));
    let b = imul(x, m.r32(f(0x30)));
    let a = sar(a, 15);
    let b = imul(b.wrapping_add(m.r32(f(0x38))), c).wrapping_sub(m.r32(f(0x1C)));
    let mut ebx = (b & 0xFFFF_0000) | (a & 0xFFFF);
    let a = sar(imul(m.r32(f(0x8)), c), 16);
    let cc = imul(c, m.r32(f(0xC)));
    if m.faulted() {
        return;
    }
    let cc = (cc & 0xFFFF_0000) | (a & 0xFFFF);
    let a = sar(a, 3);
    let edx = cc & 0x0007_0007;
    let step = (sar(cc, 3) & 0xFFFF_0000) | (a & 0xFFFF);
    // the drawer's own words, in the original's order
    let mut shade = 0u32;
    let mut table2 = 0u32;
    match kind {
        SHADED => {
            shade = m.r32(f(0x10));
            m.w32(d.run_site, edx);
        }
        FOGGED => {
            m.w32(d.step_site, step);
            shade = m.r32(f(0x10));
            m.w32(d.run_site, edx);
            table2 = m.r32(f(0x4C));
        }
        BLEND => {
            m.w32(d.step_site, step);
            table2 = m.r32(f(0x4C));
            m.w32(d.run_site, edx);
        }
        _ => {}
    }
    let tex = m.r32(f(0x40));
    if m.faulted() {
        return;
    }
    let pixel = |m: &mut Machine, ebx: &mut u32, step: u32, out: u32| -> bool {
        let idx = ((*ebx >> 16) & 0xFF00) | ((*ebx >> 8) & 0xFF);
        *ebx = ebx.wrapping_add(step);
        let t = m.r8(tex.wrapping_add(idx)) as u32;
        if m.faulted() {
            return false;
        }
        if t == 0 {
            return true;
        }
        let v = match kind {
            UNLIT => t as u8,
            SHADED => m.r8((shade & 0xFFFF_FF00) | t),
            // ECX's low byte, left from the previous pixel, is replaced
            // before it is read
            FOGGED => {
                let c1 = m.r8((shade & 0xFFFF_FF00) | t) as u32;
                m.r8((table2 & 0xFFFF_FF00) | c1)
            }
            _ => {
                let under = m.r8(out) as u32;
                m.r8(table2.wrapping_add((t << 8) | under))
            }
        };
        if m.faulted() {
            return false;
        }
        m.w8(out, v);
        !m.faulted()
    };
    let mut edi = dst;
    let mut ebp = count;
    if (count as i32) >= 8 {
        let runs = count >> 3;
        for _ in 0..runs {
            // 157B20/157E20 reload their pixel step from their code
            let st = if d.step_site != 0 { m.r32(d.step_site) } else { step };
            for k in 1..=8u32 {
                if !pixel(m, &mut ebx, st, edi.wrapping_add(k)) {
                    return;
                }
            }
            let run = if d.run_site != 0 { m.r32(d.run_site) } else { edx };
            ebx = ebx.wrapping_add(run);
            edi = edi.wrapping_add(8);
        }
        ebp = count & 7;
        if ebp == 0 {
            return;
        }
    }
    // the remainder: a `ret` patched at the template's pixel `off / stride`
    let off = (ebp & 0xFFFF_0000) | m.r16(d.table.wrapping_add(ebp.wrapping_mul(2))) as u32;
    if m.faulted() {
        return;
    }
    let at = d.template.wrapping_add(off);
    m.w8(at, 0xC3);
    if m.faulted() {
        return;
    }
    let n = if off < 8 * d.stride {
        if off % d.stride != 0 {
            // the `ret` lands inside a pixel's code: not modelled
            m.bound_stop();
            return;
        }
        off / d.stride
    } else {
        8
    };
    let st = if d.step_site != 0 { m.r32(d.step_site) } else { step };
    for k in 1..=n {
        if !pixel(m, &mut ebx, st, edi.wrapping_add(k)) {
            return;
        }
    }
    m.w8(at, 0x8B);
}
