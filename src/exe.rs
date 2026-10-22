//! Loads the player's own FALL.EXE: the LE image's three objects at their
//! preferred bases with every internal fixup applied (harness/le.py does the
//! same for the emulator).

use std::path::PathBuf;

pub const CODE: u32 = 0x1_0000;
pub const DATA: u32 = 0xC_0000;
/// Object 3: Watcom DGROUP (strings, initialised data).
pub const DGROUP: u32 = 0x17_0000;
/// 16-bit selector fixups hold the flat data selector (= DS, 10h).
pub const SELECTOR: u16 = 0x10;

pub struct Object {
    pub base: u32,
    pub flags: u32,
    pub data: Vec<u8>,
}

pub struct Image {
    pub objects: Vec<Object>,
    pub entry: u32,
    /// Where it was loaded from: its install's parent is the DOS C:\\.
    pub path: Option<PathBuf>,
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(d[o..o + 2].try_into().unwrap())
}

impl Image {
    pub fn parse(d: &[u8]) -> Option<Image> {
        let h = d.windows(4).position(|w| w == b"LE\0\0")?;
        let r = |o: usize| u32_at(d, h + o) as usize;
        let (pagesize, lastpage, npages) = (r(0x28), r(0x2C), r(0x14));
        let (objtab, nobj, pagemap) = (r(0x40), r(0x44), r(0x48));
        let (fixpage, fixrec, datapages) = (r(0x68), r(0x6C), r(0x80));
        let pages: Vec<usize> = (0..npages)
            .map(|i| {
                let b = &d[h + pagemap + 4 * i..];
                (b[0] as usize) << 16 | (b[1] as usize) << 8 | b[2] as usize
            })
            .collect();
        let mut objects = Vec::new();
        let mut spans = Vec::new();
        for k in 0..nobj {
            let o = h + objtab + 24 * k;
            let (vsize, base, flags) = (u32_at(d, o), u32_at(d, o + 4), u32_at(d, o + 8));
            let (first, count) = (u32_at(d, o + 12) as usize, u32_at(d, o + 16) as usize);
            let mut data = vec![0u8; (vsize as usize + 0xFFF) & !0xFFF];
            for j in 0..count {
                let lp = first + j;
                let size = if lp == npages { lastpage } else { pagesize };
                let src = datapages + (pages[lp - 1] - 1) * pagesize;
                data[j * pagesize..j * pagesize + size].copy_from_slice(d.get(src..src + size)?);
            }
            objects.push(Object { base, flags, data });
            spans.push((first, count));
        }
        let bases: Vec<u32> = objects.iter().map(|o| o.base).collect();
        let fp: Vec<usize> = (0..=npages).map(|i| u32_at(d, h + fixpage + 4 * i) as usize).collect();
        for (k, &(first, count)) in spans.iter().enumerate() {
            for j in 0..count {
                let lp = first + j;
                let (mut p, end) = (h + fixrec + fp[lp - 1], h + fixrec + fp[lp]);
                while p < end {
                    p = apply_fixup(d, p, &mut objects[k], (j * pagesize) as i64, &bases)?;
                }
            }
        }
        let entry = objects[r(0x18) - 1].base + r(0x1C) as u32;
        Some(Image { objects, entry, path: None })
    }

    pub fn load(path: &std::path::Path) -> std::io::Result<Image> {
        let d = std::fs::read(path)?;
        let mut img = Image::parse(&d).ok_or_else(|| std::io::Error::other("not FALL.EXE's LE image"))?;
        img.path = Some(path.to_path_buf());
        Ok(img)
    }

    /// The player's FALL.EXE: `DAGGER_EXE`, else the game next to this
    /// directory (../ESdagger/DAGGER/FALL.EXE).
    pub fn path() -> PathBuf {
        std::env::var_os("DAGGER_EXE").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ESdagger/DAGGER/FALL.EXE")
        })
    }
}

fn apply_fixup(d: &[u8], mut p: usize, o: &mut Object, pagebase: i64, bases: &[u32]) -> Option<usize> {
    let (src, flags) = (d[p], d[p + 1]);
    p += 2;
    let mut offs = Vec::new();
    let mut cnt = 0;
    if src & 0x20 != 0 {
        cnt = d[p] as usize;
        p += 1;
    } else {
        offs.push(u16_at(d, p) as i16);
        p += 2;
    }
    if flags & 3 != 0 {
        return None; // imports: FALL.EXE has none
    }
    let tobj = if flags & 0x40 != 0 {
        p += 2;
        u16_at(d, p - 2) as usize
    } else {
        p += 1;
        d[p - 1] as usize
    };
    let kind = src & 0xF;
    let toff = if kind == 2 {
        0
    } else if flags & 0x10 != 0 {
        p += 4;
        u32_at(d, p - 4)
    } else {
        p += 2;
        u16_at(d, p - 2) as u32
    };
    for _ in 0..cnt {
        offs.push(u16_at(d, p) as i16);
        p += 2;
    }
    let target = bases.get(tobj.wrapping_sub(1))?.wrapping_add(toff);
    for so in offs {
        let at = pagebase + so as i64;
        if at < 0 || at as usize >= o.data.len() {
            continue; // straddles into the neighbouring page, which applies it
        }
        let at = at as usize;
        let mut put = |b: &[u8]| {
            let n = b.len().min(o.data.len() - at);
            o.data[at..at + n].copy_from_slice(&b[..n]);
        };
        match kind {
            7 => put(&target.to_le_bytes()),
            8 => put(&(target.wrapping_sub(o.base + at as u32 + 4)).to_le_bytes()),
            5 => put(&(toff as u16).to_le_bytes()),
            2 => put(&SELECTOR.to_le_bytes()),
            3 => put(&[(target as u16).to_le_bytes(), SELECTOR.to_le_bytes()].concat()),
            6 => put(&[&target.to_le_bytes()[..], &SELECTOR.to_le_bytes()[..]].concat()),
            _ => return None,
        }
    }
    Some(p)
}
