//! The Watcom runtime's floating-point formatter, which printf reaches
//! through the pointer at 18D8C0 (B3913) for e E f g G and F without h.
//!
//! B3913 picks the style and precision and calls B8625 (`_cvt`), which
//! writes the text right-justified into a 27h-byte field: B9F1E makes the
//! digits (an exponent estimate from frexp, scaling by powers of ten with
//! B9E37, rounding to a 64-bit integer with round-half-even in BAB0C, a
//! digit-count correction against the power table at BABE6), B8557 lays
//! them out around the point, B84B0 writes the exponent (at least three
//! digits: Watcom's "1.000000e+000"), B85BA right-justifies and puts a 0
//! before a bare point. A field the text overflows is filled with '*'
//! (printf then pads with '*'). B39F0 trims %g's trailing zeros.
//!
//! The runtime runs the x87 at 53-bit precision (control word 127Fh), so
//! f64 arithmetic gives the same results; %g's choice of style takes
//! log10 with fyl2x, taken here as f64::log10.

/// The field B8625 writes into (B3913 passes 27h).
const FIELD: usize = 0x27;

const POWERS: [(i32, f64); 8] =
    [(216, 1e216), (108, 1e108), (54, 1e54), (27, 1e27), (14, 1e14), (8, 1e8), (4, 1e4), (1, 10.0)];

/// B9E37: `x` times 10^p (divided when p < 0), in the original's steps.
fn scale(x: f64, p: i32) -> f64 {
    let mut x = x;
    if x == f64::INFINITY {
        x = f64::MAX;
    } else if x == f64::NEG_INFINITY {
        x = -f64::MAX;
    }
    let mut rem = p.unsigned_abs() as i32;
    if rem > 0x134 {
        x = if p < 0 { x / 1e216 } else { x * 1e216 };
        rem -= 0xD8;
    }
    let mut acc = 1.0f64;
    let mut i = 0;
    loop {
        let (n, v) = POWERS[i];
        if rem >= n {
            acc *= v;
            rem -= n;
        }
        if rem == 0 {
            break;
        }
        if n != 1 {
            i += 1;
        }
    }
    if p < 0 { x / acc } else { x * acc }
}

/// BAB0C: a non-negative double rounded to a 64-bit integer (half to even,
/// the shifted-out bits kept 32 at a time as the original does).
fn round_u64(x: f64) -> u64 {
    let bits = x.to_bits();
    let (mut lo, mut hi) = (bits as u32, (bits >> 32) as u32);
    let top = hi & 0xFFF0_0000;
    hi ^= top;
    hi ^= 0x10_0000;
    let mut e = (top >> 20) as i32 - 0x433;
    if e > 0 {
        while e > 0 {
            let c = lo >> 31;
            lo <<= 1;
            hi = (hi << 1) | c;
            e -= 1;
        }
    } else if e < 0 {
        let (mut g, mut s) = (0u32, 0u32);
        while e < 0 {
            let c1 = hi & 1;
            hi >>= 1;
            let c2 = lo & 1;
            lo = (lo >> 1) | (c1 << 31);
            let c3 = g & 1;
            g = (g >> 1) | (c2 << 31);
            s = s.wrapping_add(s).wrapping_add(c3);
            e += 1;
        }
        if g >= 0x8000_0000 && (g != 0x8000_0000 || s != 0 || lo & 1 != 0) {
            let (l, c) = lo.overflowing_add(1);
            lo = l;
            hi = hi.wrapping_add(c as u32);
        }
    }
    (hi as u64) << 32 | lo as u64
}

/// BAAD2's table: 0, then 10^0 .. 10^19, then the largest value.
fn power(k: usize) -> u64 {
    match k {
        0 => 0,
        1..=20 => 10u64.pow(k as u32 - 1),
        _ => u64::MAX,
    }
}

/// BAAD2: how many digits `u` has beyond `n`.
fn digit_excess(u: u64, n: i32) -> i32 {
    let mut k = (n + 1) as usize;
    let mut d = 0;
    while u >= power(k) {
        k += 1;
        d += 1;
    }
    k -= 1;
    while u < power(k) {
        k -= 1;
        d -= 1;
    }
    d
}

/// B9DF6: `x` scaled to `n` digits before the point given decimal exponent
/// `dec`, rounded; with the digit excess.
fn scaled(x: f64, dec: i32, n: i32) -> (u64, i32) {
    let xs = if dec != n { scale(x, n.wrapping_sub(dec)) } else { x };
    let u = round_u64(xs);
    (u, digit_excess(u, n))
}

/// B9F1E: the digits of `x` (n of them, or n after the point for 'F'),
/// with the decimal exponent and the sign.
fn digits(x: f64, n: i32, fmt: u8) -> (Vec<u8>, i32, bool) {
    let mut n = n;
    let (mut dec, mut sign) = (0i32, false);
    let mut u = 0u64;
    let bits = x.to_bits();
    if bits & 0x7FFF_FFFF_FFFF_FFFF != 0 {
        let mut x = x;
        if 0.0 > x {
            sign = true;
            x = f64::from_bits(bits ^ (1 << 63));
        }
        // BAC98 frexp's exponent, then (|e|*3 + 5)/10 decimal digits
        let e2 = ((x.to_bits() >> 52) & 0x7FF) as i32 - 0x3FE;
        let mut est = (e2.abs() * 3 + 5) / 10;
        if e2 < 0 {
            est = -est;
        }
        dec = est;
        if fmt == b'F' {
            n = n.wrapping_add(est);
        }
        if n >= 0 {
            n = n.min(16);
            let mut whole = false;
            if x - x.trunc() == 0.0 && n > est {
                n = est;
                whole = true;
            }
            let (v, delta) = scaled(x, dec, n);
            u = v;
            if delta != 0 {
                dec += delta;
                if fmt == b'F' || whole {
                    n += delta;
                }
                n = n.clamp(1, 16);
                let (v, d2) = scaled(x, dec, n);
                u = v;
                if d2 > 0 {
                    dec += 1;
                    n += 1;
                }
            }
        }
        if u == 0 {
            sign = false;
            dec = 0;
            if fmt == b'F' {
                n = n.wrapping_sub(est);
            }
        }
    }
    let n = n.clamp(1, 17) as u32;
    // BAB77: n digits of u, zero-padded, higher digits dropped
    let text = format!("{:0width$}", u % 10u64.pow(n.min(19)), width = n as usize);
    (text.into_bytes(), dec, sign)
}

/// B8557: digits around the point: `before` before it (zeros past the
/// digits), `after` after it (leading zeros while before is negative).
fn lay_out(out: &mut Vec<u8>, digits: &[u8], before: i32, after: i32) {
    let (mut b, mut a) = (before, after);
    if a == 0 && b <= 0 {
        out.extend_from_slice(b"0.");
        return;
    }
    let mut d = digits.iter().copied().take_while(|&c| c != 0).peekable();
    while b > 0 {
        match d.next() {
            Some(c) => out.push(c),
            None => break,
        }
        b -= 1;
    }
    while b > 0 {
        out.push(b'0');
        b -= 1;
    }
    out.push(b'.');
    while a > 0 && b != 0 {
        b += 1;
        out.push(b'0');
        a -= 1;
    }
    while a > 0 {
        match d.next() {
            Some(c) => out.push(c),
            None => break,
        }
        a -= 1;
    }
    while a > 0 {
        out.push(b'0');
        a -= 1;
    }
}

/// B84B0: the exponent's sign and at least `width` digits, if `room`
/// allows; returns the length either way.
fn exponent(out: &mut Vec<u8>, exp: i32, width: i32, room: i32) -> i32 {
    let (sign, mut e) = if exp < 0 { (b'-', exp.wrapping_neg()) } else { (b'+', exp) };
    let (mut div, nd) = if e >= 100 {
        (100, 3)
    } else if e >= 10 {
        (10, 2)
    } else {
        (1, 1)
    };
    let mut w = width;
    if w == 0 {
        w = if nd == 3 { 3 } else { 2 };
    }
    let need = w + 1;
    if need > room {
        return need;
    }
    if nd > w {
        return nd + 1;
    }
    out.push(sign);
    while w > nd {
        out.push(b'0');
        w -= 1;
    }
    loop {
        out.push(b'0'.wrapping_add((e / div) as u8));
        e %= div;
        div /= 10;
        if div == 0 {
            break;
        }
    }
    need
}

/// B8625 `_cvt`: the text of `x` right-justified in the field.
fn cvt(x: f64, prec: i32, plus: u8, nexp: i32, expw: i32, echar: u8, fmt: u8) -> Vec<u8> {
    let size = FIELD as i32;
    let bits = x.to_bits();
    let mut out = Vec::new();
    let len: i32;
    'done: {
        if bits >> 52 & 0x7FF == 0x7FF {
            // B9D36: "inf" or "nan", signed
            if bits >> 63 != 0 {
                out.push(b'-');
            }
            out.extend_from_slice(if bits & 0xF_FFFF_FFFF_FFFF == 0 { b"inf" } else { b"nan" });
            len = out.len() as i32;
            out.truncate(FIELD);
            break 'done;
        }
        let (mut f, mut prec, mut nexp) = (fmt, prec, nexp);
        if fmt == b'G' {
            let ax = x.abs();
            if ax.to_bits() != 0 {
                let t = ax.log10();
                let e = t.floor() as i32;
                if e < -4 || prec <= e {
                    f = b'E';
                } else {
                    let e1 = if 0.0 > t { e } else { e + 1 };
                    nexp = 0;
                    f = b'F';
                    prec = prec.wrapping_sub(e1);
                }
            } else {
                nexp = 0;
                f = b'F';
            }
        }
        if f == b'E' && (prec.wrapping_neg() >= nexp || prec.wrapping_add(2) <= nexp) {
            return vec![b'*'; FIELD];
        }
        let mut nd = prec;
        if fmt == b'E' {
            if nexp > 0 {
                nd = prec.wrapping_add(1);
            } else if nexp < 0 {
                nd = nexp.wrapping_add(prec);
            }
        }
        let val = if bits & 0x7FFF_FFFF_FFFF_FFFF != 0 && f != b'E' && nexp != 0 { scale(x, nexp) } else { x };
        let (ds, mut dec, sign) = digits(val, nd, f);
        if sign {
            out.push(b'-');
        } else if plus != 0 {
            out.push(plus);
        }
        if f == b'E' {
            lay_out(&mut out, &ds, nexp, nd.wrapping_sub(nexp));
            let mut n = out.len() as i32;
            if echar != 0 && n < size {
                out.push(echar);
                n += 1;
            }
            if val.to_bits() & 0x7FFF_FFFF_FFFF_FFFF != 0 {
                dec = dec.wrapping_sub(nexp);
            }
            n += exponent(&mut out, dec, expw, size - n);
            len = n;
        } else {
            let need = dec.wrapping_add(1).wrapping_add(nd).wrapping_add(out.len() as i32);
            if size < need {
                len = size + 1;
            } else {
                lay_out(&mut out, &ds, dec, nd);
                len = out.len() as i32;
            }
        }
    }
    if len > size {
        return vec![b'*'; FIELD];
    }
    // B85BA: right-justified, with a 0 before a bare point
    let len = len as usize;
    if len == FIELD {
        return out;
    }
    let lead = FIELD - len;
    let mut field = vec![b' '; lead];
    field.extend_from_slice(&out[..len]);
    if out[0] == b'.' {
        field[lead - 1] = b'0';
    } else if (out[0] == b'+' || out[0] == b'-') && out.get(1) == Some(&b'.') {
        field[lead] = b'0';
        field[lead - 1] = out[0];
    }
    field
}

/// B3913: the text printf prints for conversion `conv` of `x` with
/// precision `prec` (-1: none); `alt` is the '#' flag. Returns the text
/// and whether the field overflowed into '*'s (printf then pads with '*').
pub fn format(x: f64, conv: u8, prec: i32, alt: bool) -> (Vec<u8>, bool) {
    let mut prec = prec;
    let mut c = conv;
    let mut nexp = 0;
    match conv {
        b'G' | b'g' => {
            if prec == 0 {
                prec = 1;
            }
            c -= 2;
            nexp = 1;
        }
        b'E' | b'e' => nexp = 1,
        _ => {}
    }
    if prec == -1 {
        prec = 6;
    }
    let field = cvt(x, prec, 0, nexp, 3, c, conv & 0x5F);
    let star = field[0] == b'*';
    let start = field.iter().position(|&b| b != b' ').unwrap_or(field.len());
    let mut s: Vec<u8> = field[start..].to_vec();
    // B39F0: without '#', %g loses trailing zeros, every style a bare point
    if !alt {
        let p = s.iter().position(|&b| b == b'e' || b == b'E').unwrap_or(s.len());
        let mut q = p as isize - 1;
        if conv == b'G' || conv == b'g' {
            while q >= 0 && s[q as usize] == b'0' {
                q -= 1;
            }
        }
        if q < 0 || s[q as usize] != b'.' {
            q += 1;
        }
        let tail = s[p..].to_vec();
        s.truncate(q as usize);
        s.extend(tail);
    }
    (s, star)
}
