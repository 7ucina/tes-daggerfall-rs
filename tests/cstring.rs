//! String and memory routines against the original (harness/gen_cstring.py).
use daggerfall::cstring::*;
mod common;
use common::hex;

const R: u32 = 0x30_0000;
const N: usize = 0x800;
const MC: (usize, usize) = (0x18_8A40, 0x90);

/// gen_cstring.region: splitmix bytes folded to letters and NULs.
fn region(n: u64) -> Vec<u8> {
    common::fill(n, N)
        .into_iter()
        .map(|x| if x % 11 == 0 { 0 } else if x % 3 != 0 { 0x41 + x % 58 } else { x })
        .collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    // the operations touch only the region and the checker's variables,
    // both reset per case
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut cases = 0;
    for line in common::vectors("cstring.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let n: u64 = p[0].parse().unwrap();
        m.mem[R as usize..R as usize + N].copy_from_slice(&region(n));
        m.mem[MC.0..MC.0 + MC.1].fill(0);
        for op in p[1].split(" ; ") {
            let (call, want) = op.rsplit_once('=').unwrap();
            let w: Vec<&str> = call.split(' ').collect();
            let a: Vec<u32> = w[1..].iter().map(|s| hex(s)).collect();
            let got = match w[0] {
                "strlen" => strlen(&m, a[0]),
                "strcpy" => strcpy(&mut m, a[0], a[1]),
                "strcat" => strcat(&mut m, a[0], a[1]),
                "memcpy" => memcpy(&mut m, a[0], a[1], a[2]),
                "memmove" => memmove(&mut m, a[0], a[1], a[2]),
                "memset" => memset(&mut m, a[0], a[1], a[2]),
                "stricmp" => stricmp(&m, a[0], a[1]),
                "strnicmp" => strnicmp(&m, a[0], a[1], a[2]),
                "strchr" => strchr(&m, a[0], a[1]),
                "toupper" => toupper(a[0]),
                "tolower" => tolower(a[0]),
                "memcpy_mc" => memcpy_mc(&mut m, a[0], a[1], a[2]),
                "memset_mc" => memset_mc(&mut m, a[0], a[1], a[2]),
                "memmove_mc" => memmove_mc(&mut m, a[0], a[1], a[2]),
                "strcat_mc" => strcat_mc(&mut m, a[0], a[1]),
                "memcpy_at" => memcpy_at(&mut m, a[0], a[1], a[2], a[3], a[4], a[5]),
                "memset_at" => memset_at(&mut m, a[0], a[1], a[2], a[3], a[4], a[5]),
                "memmove_at" => memmove_at(&mut m, a[0], a[1], a[2], a[3], a[4], a[5]),
                "strcpy_at" => strcpy_at(&mut m, a[0], a[1], a[2], a[3], a[4]),
                "strcat_at" => strcat_at(&mut m, a[0], a[1], a[2], a[3], a[4]),
                o => panic!("{o}"),
            };
            assert_eq!(got, hex(want), "{op} in case {n}");
        }
        let d: Vec<&str> = p[2].split(' ').collect();
        let reg = &m.mem[R as usize..R as usize + N];
        assert_eq!(format!("{:08x}", common::fnv(reg)), d[0], "region, case {n}: {}", p[1]);
        assert_eq!(format!("{:08x}", common::fnv(&m.mem[MC.0..MC.0 + MC.1])), d[1], "checker, case {n}: {}", p[1]);
        cases += 1;
    }
    assert_eq!(cases, 2000);
}
