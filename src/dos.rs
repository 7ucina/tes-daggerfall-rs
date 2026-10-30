//! DOS as the port runs on it: the same machine harness/dos.py gives the
//! original. C:\ (and the CD's D:\) is the directory holding the install
//! (ESdagger), the current directory \DAGGER; names resolve without regard
//! to case. Nothing is written to disk: created or written files live in
//! memory for the run. Handles 0-4 are the standard devices; files get the
//! lowest free handle from 5.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const CWD: &str = "DAGGER";

/// DOS error codes the model returns.
pub const ERR_FUNCTION: u16 = 1;
pub const ERR_NOT_FOUND: u16 = 2;
pub const ERR_HANDLE: u16 = 6;

#[derive(Clone)]
struct DosFile {
    /// Key into `written` (None for the standard devices).
    name: Option<String>,
    data: Data,
    pos: usize,
    device: bool,
}

/// An open file's bytes: in memory, or a host file only read so far, read
/// where asked (the archives the game keeps open - BLOCKS.BSA, ARCH3D.BSA,
/// WOODS.WLD, MAPS.BSA - are ~110 MB the game reads a little of). The first
/// write takes a host file into memory.
#[derive(Clone)]
enum Data {
    Mem(Vec<u8>),
    Host(Arc<Mutex<std::fs::File>>, usize),
}

impl Data {
    fn len(&self) -> usize {
        match self {
            Data::Mem(v) => v.len(),
            Data::Host(_, n) => *n,
        }
    }

    /// The bytes start..end (within the length).
    fn get(&self, start: usize, end: usize) -> Vec<u8> {
        match self {
            Data::Mem(v) => v[start..end].to_vec(),
            Data::Host(f, _) => {
                let mut b = vec![0; end - start];
                let mut f = f.lock().unwrap();
                f.seek(SeekFrom::Start(start as u64)).and_then(|_| f.read_exact(&mut b)).expect("read an open host file");
                b
            }
        }
    }

    /// The bytes in memory, read in whole first if they are the host's.
    fn mem(&mut self) -> &mut Vec<u8> {
        if let Data::Host(..) = self {
            *self = Data::Mem(self.get(0, self.len()));
        }
        match self {
            Data::Mem(v) => v,
            Data::Host(..) => unreachable!(),
        }
    }
}

/// A directory entry as find first/next report it.
#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub attr: u8,
    pub size: u32,
}

impl Found {
    /// The DTA's 2Bh bytes: reserved (zero), attribute, a fixed time and
    /// date, size, name (at most 12 characters).
    pub fn dta(&self) -> [u8; 0x2B] {
        let mut d = [0u8; 0x2B];
        d[0x15] = self.attr;
        d[0x16..0x18].copy_from_slice(&(12u16 << 11).to_le_bytes());
        d[0x18..0x1A].copy_from_slice(&((16u16 << 9) | (9 << 5) | 1).to_le_bytes());
        d[0x1A..0x1E].copy_from_slice(&self.size.to_le_bytes());
        let n = self.name.len().min(12);
        d[0x1E..0x1E + n].copy_from_slice(&self.name.as_bytes()[..n]);
        d
    }
}

pub const ERR_PATH: u16 = 3;
pub const ERR_NO_MORE: u16 = 0x12;

#[derive(Default, Clone)]
pub struct Dos {
    root: Option<PathBuf>,
    handles: BTreeMap<u16, DosFile>,
    written: HashMap<String, Vec<u8>>,
    /// Keys of host files removed this run (gone for the run).
    deleted: HashSet<String>,
    /// Searches in progress, by DTA address: entries still to report.
    searches: HashMap<u32, Vec<Found>>,
    /// The clock int 21h AH=2Ah/2Ch read: year, month, day, day of the
    /// week (0 Sunday), hour, minute, second, hundredths. It stands still
    /// (harness dos.py's `clock`, the same default).
    pub clock: [u16; 8],
}

/// The model's clock unless a case sets it: Sunday 1 September 1996, noon.
pub const CLOCK: [u16; 8] = [1996, 9, 1, 0, 12, 0, 0, 0];

impl Dos {
    /// `root`: the directory standing for C:\ (None: no files at all).
    pub fn new(root: Option<PathBuf>) -> Dos {
        let mut d = Dos { root, clock: CLOCK, ..Default::default() };
        for h in 0..5 {
            d.handles.insert(h, DosFile { name: None, data: Data::Mem(Vec::new()), pos: 0, device: true });
        }
        d
    }

    /// Absolute upper-case path from C:\ without the drive.
    pub fn key(path: &str) -> String {
        let p = path.replace('/', "\\").to_ascii_uppercase();
        let p = if p.len() > 1 && p.as_bytes()[1] == b':' {
            p[2..].to_string()
        } else if !p.starts_with('\\') {
            format!("{CWD}\\{p}")
        } else {
            p
        };
        let mut out: Vec<&str> = Vec::new();
        for part in p.split('\\') {
            match part {
                ".." => {
                    out.pop();
                }
                "" | "." => {}
                _ => out.push(part),
            }
        }
        out.join("\\")
    }

    /// Host path for a DOS path, matching each component without case.
    pub fn resolve(&self, path: &str) -> Option<PathBuf> {
        let mut cur = self.root.clone()?;
        for part in Self::key(path).split('\\').filter(|p| !p.is_empty()) {
            let name = host_dir(&cur)?.get(&part.to_uppercase())?.name.clone();
            cur = cur.join(name);
        }
        Some(cur)
    }

    fn free_handle(&self) -> u16 {
        let mut h = 5;
        while self.handles.contains_key(&h) {
            h += 1;
        }
        h
    }

    /// int 21h AH=3Dh.
    pub fn open(&mut self, path: &str) -> Result<u16, u16> {
        let k = Self::key(path);
        let data = if let Some(w) = self.written.get(&k) {
            Data::Mem(w.clone())
        } else if self.deleted.contains(&k) {
            return Err(ERR_NOT_FOUND);
        } else {
            let host = self.resolve(path).ok_or(ERR_NOT_FOUND)?;
            if host.is_dir() {
                return Err(ERR_NOT_FOUND);
            }
            let f = std::fs::File::open(&host).map_err(|_| ERR_NOT_FOUND)?;
            let n = f.metadata().map_err(|_| ERR_NOT_FOUND)?.len() as usize;
            Data::Host(Arc::new(Mutex::new(f)), n)
        };
        let h = self.free_handle();
        self.handles.insert(h, DosFile { name: Some(k), data, pos: 0, device: false });
        Ok(h)
    }

    /// int 21h AH=3Ch: create (or truncate) a file.
    pub fn create(&mut self, path: &str) -> Result<u16, u16> {
        let k = Self::key(path);
        self.written.insert(k.clone(), Vec::new());
        let h = self.free_handle();
        self.handles.insert(h, DosFile { name: Some(k), data: Data::Mem(Vec::new()), pos: 0, device: false });
        Ok(h)
    }

    /// Every file written this run, by key, sorted.
    pub fn written_files(&self) -> Vec<(&str, &[u8])> {
        let mut v: Vec<(&str, &[u8])> = self.written.iter().map(|(k, d)| (k.as_str(), d.as_slice())).collect();
        v.sort();
        v
    }

    /// int 21h AH=41h: delete. A file written this run is dropped; one on
    /// disk is gone for the run (the model never touches the disk, as
    /// harness/dos.py).
    pub fn remove(&mut self, path: &str) -> Result<(), u16> {
        let k = Self::key(path);
        let on_host = !self.deleted.contains(&k) && self.resolve(path).is_some();
        if on_host {
            self.deleted.insert(k.clone());
        }
        if self.written.remove(&k).is_some() || on_host {
            Ok(())
        } else {
            Err(ERR_NOT_FOUND)
        }
    }

    /// int 21h AH=3Eh.
    pub fn close(&mut self, h: u16) -> Result<(), u16> {
        self.handles.remove(&h).map(|_| ()).ok_or(ERR_HANDLE)
    }

    /// int 21h AH=3Fh: up to `n` bytes from the handle's position.
    pub fn read(&mut self, h: u16, n: u32) -> Result<Vec<u8>, u16> {
        let f = self.handles.get_mut(&h).ok_or(ERR_HANDLE)?;
        let start = f.pos.min(f.data.len());
        let end = f.pos.saturating_add(n as usize).min(f.data.len());
        let got = f.data.get(start, end.max(start));
        f.pos += got.len();
        Ok(got)
    }

    /// int 21h AH=40h. A zero count truncates at the position.
    pub fn write(&mut self, h: u16, bytes: &[u8]) -> Result<u32, u16> {
        let f = self.handles.get_mut(&h).ok_or(ERR_HANDLE)?;
        if !f.device {
            // as the harness's Python slice assignment: past the end appends
            let data = f.data.mem();
            if bytes.is_empty() {
                data.truncate(f.pos);
            } else {
                let start = f.pos.min(data.len());
                let end = (f.pos + bytes.len()).min(data.len());
                data.splice(start..end, bytes.iter().copied());
                f.pos += bytes.len();
            }
            if let Some(k) = &f.name {
                self.written.insert(k.clone(), data.clone());
            }
        }
        Ok(bytes.len() as u32)
    }

    /// int 21h AH=42h: `off` is CX:DX taken as signed; never below 0.
    pub fn seek(&mut self, h: u16, off: i32, whence: u8) -> Result<u32, u16> {
        let f = self.handles.get_mut(&h).ok_or(ERR_HANDLE)?;
        let base = match whence {
            0 => 0,
            1 => f.pos as i64,
            2 => f.data.len() as i64,
            // as harness/dos.py: an unknown origin is DOS error 1
            _ => return Err(ERR_FUNCTION),
        };
        f.pos = (base + off as i64).max(0) as usize;
        Ok(f.pos as u32)
    }

    /// int 21h AX=4400h: device information word.
    pub fn ioctl_info(&self, h: u16) -> Result<u16, u16> {
        let f = self.handles.get(&h).ok_or(ERR_FUNCTION)?;
        Ok(if f.device { 0x80D3 } else { 0x0002 })
    }

    /// A directory's entries in the model's order: '.' and '..' below the
    /// root, then by upper-case name; names upper case.
    pub fn listing(&self, dir: &str) -> Option<Vec<Found>> {
        let host = self.resolve(dir)?;
        if !host.is_dir() {
            return None;
        }
        let k = Self::key(dir);
        let mut out = Vec::new();
        if !k.is_empty() {
            for n in [".", ".."] {
                out.push(Found { name: n.into(), attr: 0x10, size: 0 });
            }
        }
        // files written this run show in their directory; host files
        // removed this run don't
        let mut found: BTreeMap<String, (u8, u32)> = BTreeMap::new();
        for (n, e) in host_dir(&host)?.iter() {
            let key = if k.is_empty() { n.clone() } else { format!("{k}\\{n}") };
            if !self.deleted.contains(&key) {
                found.insert(n.clone(), (if e.dir { 0x10 } else { 0x20 }, e.size));
            }
        }
        for (fk, data) in &self.written {
            let (parent, base) = fk.rsplit_once('\\').unwrap_or(("", fk.as_str()));
            if parent == k {
                found.insert(base.to_string(), (0x20, data.len() as u32));
            }
        }
        for (name, (attr, size)) in found {
            out.push(Found { name, attr, size });
        }
        Some(out)
    }

    /// DOS wildcards over the 8.3 halves: '*' fills the rest, '?' any one.
    pub fn matches(pattern: &str, name: &str) -> bool {
        fn halves(s: &str) -> (String, String) {
            if s == "." || s == ".." {
                return (s.into(), String::new());
            }
            let (b, x) = s.split_once('.').unwrap_or((s, ""));
            (b.into(), x.into())
        }
        fn fit(p: &str, s: &str, n: usize) -> bool {
            let p: Vec<char> = match p.find('*') {
                Some(i) => p[..i].chars().chain(std::iter::repeat('?')).take(n).collect(),
                None => p.chars().chain(std::iter::repeat(' ')).take(n.max(p.chars().count())).collect(),
            };
            let s: Vec<char> = s.chars().chain(std::iter::repeat(' ')).take(n.max(s.chars().count())).collect();
            p.iter().zip(s.iter()).all(|(a, b)| *a == '?' || a == b)
        }
        let (pb, px) = halves(&pattern.to_uppercase());
        let (nb, nx) = halves(name);
        fit(&pb, &nb, 8) && fit(&px, &nx, 3)
    }

    /// int 21h AH=4Eh with the DTA at `dta`.
    pub fn find_first(&mut self, dta: u32, path: &str, attr: u16) -> Result<Found, u16> {
        let p = path.replace('/', "\\");
        let (dir, pattern) = match p.rfind('\\') {
            Some(c) => (p[..c + 1].to_string(), p[c + 1..].to_string()),
            None if p.len() > 1 && p.as_bytes()[1] == b':' => (p[..2].to_string(), p[2..].to_string()),
            None => (".".into(), p.clone()),
        };
        let entries = self.listing(&dir).ok_or(ERR_PATH)?;
        let mut hits: Vec<Found> =
            entries.into_iter().filter(|f| Self::matches(&pattern, &f.name) && (f.attr != 0x10 || attr & 0x10 != 0)).collect();
        if hits.is_empty() {
            return Err(ERR_NOT_FOUND);
        }
        let first = hits.remove(0);
        self.searches.insert(dta, hits);
        Ok(first)
    }

    /// int 21h AH=4Fh with the DTA at `dta`.
    pub fn find_next(&mut self, dta: u32) -> Result<Found, u16> {
        match self.searches.get_mut(&dta) {
            Some(h) if !h.is_empty() => Ok(h.remove(0)),
            _ => Err(ERR_NO_MORE),
        }
    }

    pub fn is_open(&self, h: u16) -> bool {
        self.handles.contains_key(&h)
    }

    /// Contents of a file written this run.
    pub fn written(&self, path: &str) -> Option<&[u8]> {
        self.written.get(&Self::key(path)).map(|v| v.as_slice())
    }
}

/// C:\ for a FALL.EXE at `exe`: the parent of the install directory.
pub fn root_for(exe: &Path) -> Option<PathBuf> {
    exe.canonicalize().ok()?.parent()?.parent().map(Path::to_path_buf)
}

/// A host directory entry.
pub struct HostEntry {
    pub name: String,
    pub dir: bool,
    pub size: u32,
}

type HostDir = HashMap<String, HostEntry>;

/// A host directory's entries by upper-case name (the first of a name's
/// spellings in listing order); None when it is no directory. Read once
/// per process: the model never changes the disk, and ARENA2 holds 1400
/// files (listing it per search made the save round slow). As
/// harness/dos.py host_dir.
fn host_dir(p: &Path) -> Option<std::sync::Arc<HostDir>> {
    use std::sync::{Arc, Mutex, OnceLock};
    static DIRS: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<HostDir>>>>> = OnceLock::new();
    let mut dirs = DIRS.get_or_init(Default::default).lock().unwrap();
    dirs.entry(p.to_path_buf())
        .or_insert_with(|| {
            let rd = std::fs::read_dir(p).ok()?;
            let mut out = HostDir::new();
            for e in rd.filter_map(|e| e.ok()) {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                let dir = path.is_dir();
                let size = if dir { 0 } else { std::fs::metadata(&path).map(|m| m.len() as u32).unwrap_or(0) };
                out.entry(name.to_uppercase()).or_insert(HostEntry { name, dir, size });
            }
            Some(Arc::new(out))
        })
        .clone()
}
