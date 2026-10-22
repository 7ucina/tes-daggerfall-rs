//! DOS as the port runs on it: the same machine harness/dos.py gives the
//! original. C:\ (and the CD's D:\) is the directory holding the install
//! (ESdagger), the current directory \DAGGER; names resolve without regard
//! to case. Nothing is written to disk: created or written files live in
//! memory for the run. Handles 0-4 are the standard devices; files get the
//! lowest free handle from 5.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const CWD: &str = "DAGGER";

/// DOS error codes the model returns.
pub const ERR_FUNCTION: u16 = 1;
pub const ERR_NOT_FOUND: u16 = 2;
pub const ERR_HANDLE: u16 = 6;

struct DosFile {
    /// Key into `written` (None for the standard devices).
    name: Option<String>,
    data: Vec<u8>,
    pos: usize,
    device: bool,
}

#[derive(Default)]
pub struct Dos {
    root: Option<PathBuf>,
    handles: BTreeMap<u16, DosFile>,
    written: HashMap<String, Vec<u8>>,
}

impl Dos {
    /// `root`: the directory standing for C:\ (None: no files at all).
    pub fn new(root: Option<PathBuf>) -> Dos {
        let mut d = Dos { root, ..Default::default() };
        for h in 0..5 {
            d.handles.insert(h, DosFile { name: None, data: Vec::new(), pos: 0, device: true });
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
            let hit = std::fs::read_dir(&cur)
                .ok()?
                .filter_map(|e| e.ok())
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?;
            cur = hit.path();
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
            w.clone()
        } else {
            let host = self.resolve(path).ok_or(ERR_NOT_FOUND)?;
            if host.is_dir() {
                return Err(ERR_NOT_FOUND);
            }
            std::fs::read(&host).map_err(|_| ERR_NOT_FOUND)?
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
        self.handles.insert(h, DosFile { name: Some(k), data: Vec::new(), pos: 0, device: false });
        Ok(h)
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
        let got = f.data[start..end.max(start)].to_vec();
        f.pos += got.len();
        Ok(got)
    }

    /// int 21h AH=40h. A zero count truncates at the position.
    pub fn write(&mut self, h: u16, bytes: &[u8]) -> Result<u32, u16> {
        let f = self.handles.get_mut(&h).ok_or(ERR_HANDLE)?;
        if !f.device {
            // as the harness's Python slice assignment: past the end appends
            if bytes.is_empty() {
                f.data.truncate(f.pos);
            } else {
                let start = f.pos.min(f.data.len());
                let end = (f.pos + bytes.len()).min(f.data.len());
                f.data.splice(start..end, bytes.iter().copied());
                f.pos += bytes.len();
            }
            if let Some(k) = &f.name {
                self.written.insert(k.clone(), f.data.clone());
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
            _ => f.data.len() as i64,
        };
        f.pos = (base + off as i64).max(0) as usize;
        Ok(f.pos as u32)
    }

    /// int 21h AX=4400h: device information word.
    pub fn ioctl_info(&self, h: u16) -> Result<u16, u16> {
        let f = self.handles.get(&h).ok_or(ERR_FUNCTION)?;
        Ok(if f.device { 0x80D3 } else { 0x0002 })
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
