//! sscanf (A16F8, the scanf engine AA307 over a string, its integer
//! conversion AAC0F) against the original (harness/gen_sscanf.py).
mod common;
use common::hex;

const R: u32 = 0x30_0000;
const N: usize = 0x800;
const TEXT: u32 = R + 0x10;
const FMT: u32 = R + 0x200;
const TABLE: u32 = R + 0x700;

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    // a case touches only its region, reset per case
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut cases = 0;
    for line in common::vectors("sscanf.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let n: u64 = p[0].parse().unwrap();
        let (t, f) = (unhex(p[1]), unhex(p[2]));
        // the pointers: one per assigning conversion, as the generator counts
        let mut region = common::fill(n, N);
        let at = |a: u32| (a - R) as usize;
        region[at(TEXT)..at(TEXT) + t.len()].copy_from_slice(&t);
        region[at(TEXT) + t.len()] = 0;
        region[at(FMT)..at(FMT) + f.len()].copy_from_slice(&f);
        region[at(FMT) + f.len()] = 0;
        for (i, ptr) in pointers(&f).into_iter().enumerate() {
            region[at(TABLE) + 4 * i..at(TABLE) + 4 * i + 4].copy_from_slice(&ptr.to_le_bytes());
        }
        m.mem[R as usize..R as usize + N].copy_from_slice(&region);
        let got = daggerfall::stdio::sscanf(&mut m, TEXT, FMT, TABLE).expect("a conversion the port has");
        assert_eq!(got, hex(p[3]), "result, case {n}: {:?} / {:?}", String::from_utf8_lossy(&t), String::from_utf8_lossy(&f));
        let reg = &m.mem[R as usize..R as usize + N];
        assert_eq!(format!("{:08x}", common::fnv(reg)), p[4], "region, case {n}: {:?} / {:?}", String::from_utf8_lossy(&t), String::from_utf8_lossy(&f));
        cases += 1;
    }
    assert_eq!(cases, 3000);
}

/// The generator's pointer arguments: R+400h+8k for the k-th conversion
/// that isn't %% or starred.
fn pointers(f: &[u8]) -> Vec<u32> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < f.len() {
        if f[i] == b'%' {
            if f.get(i + 1) == Some(&b'%') {
                i += 2;
                continue;
            }
            let star = f.get(i + 1) == Some(&b'*');
            while i < f.len() && !b"diouxXpsn".contains(&f[i]) {
                i += 1;
            }
            if !star {
                v.push(R + 0x400 + 8 * v.len() as u32);
            }
        }
        i += 1;
    }
    v
}
