//! The original's flat address space: the image's objects at their bases,
//! so data addresses in the port are the original's addresses.

use std::cell::{Cell, RefCell};

use crate::dos::{Dos, root_for};
use crate::exe::Image;

/// Everything below is addressable: image, stack, and the DPMI arena at
/// 1000000h the heap grows into (as in harness/emu.py and dos.py).
pub const MEM_TOP: u32 = 0x200_0000;

#[derive(Clone)]
pub struct Machine {
    pub mem: Vec<u8>,
    /// Next free byte of the modelled extender's DPMI arena (0 = none yet).
    pub dpmi_top: u32,
    pub dos: Dos,
    /// Set by an access past MEM_TOP inside `guard` (where the original
    /// would fault): reads give 0, writes are dropped. Outside a guard
    /// such an access panics, so an unexpected one is never silent.
    fault: Cell<bool>,
    guards: Cell<u32>,
    /// Set with the first fault inside any guard and kept until the
    /// outermost guard ends (a nested guard's None doesn't let the original
    /// carry on: it stopped at its faulting instruction). From then on
    /// every write is journalled, and the outermost guard's end undoes them
    /// (and the arena top), so the memory left is the original's at its
    /// fault, while the port's own loops still run on as they were written.
    stopped: Cell<bool>,
    journal: Vec<(u32, u8)>,
    /// Whether the last outermost guard stopped at a fault (see
    /// `latched`).
    last_latched: Cell<bool>,
    stopped_top: Cell<u32>,
    /// Set by `bound_stop` (the port giving up on an endless loop of the
    /// original's) until the outermost guard ends; `bounded` reports the
    /// last outermost guard's.
    bounding: Cell<bool>,
    last_bounded: Cell<bool>,
    /// Active levels of a bounded recursion (`nest_enter`), across its
    /// chains; cleared when the outermost guard ends.
    nest: Cell<u32>,
    /// Active levels of the text expander (text.rs `expand`), bounded at
    /// text::EXPAND_DEPTH; cleared when the outermost guard ends.
    text_nest: Cell<u32>,
    /// Visits of each counted endless loop (`count_bound`) in this run,
    /// by the loop's address; cleared when the outermost guard ends.
    visits: RefCell<Vec<(u32, u32)>>,
    /// Set when the game has ended (the fatal error box 50069 exits with
    /// code 10); the routine that got there returns None.
    pub exit_code: Option<u32>,
    /// The optional fixes on (fixes.rs: a bit each); 0, the default, is
    /// the original to the byte.
    pub fixes: u64,
    /// A game being played (engine.rs), not a run held against a recorded
    /// one: where the original reads junk past the memory and draws on,
    /// so may the port (rendertex.rs `light`), rather than stop there.
    pub playing: bool,
    /// The terrain mode (relief.rs: regions' ground reshaped; a change to
    /// the game). Off, the default, is the original's ground.
    pub terrain: bool,
    /// The message of a fatal box raised where no hooks reach (the object
    /// pool's bad-pointer report): tests log it as the box's call.
    pub unhooked_fatal: Option<u32>,
    /// A speculative run (`speculate`): its pages' contents before it.
    spec: Option<Spec>,
}

/// A speculative run's undo: the kept range (start, end), and each 4 KB
/// page's contents from before its first write (copied back at the end,
/// but for the kept range).
#[derive(Clone)]
struct Spec {
    keep: (u32, u32),
    pages: Vec<Option<Box<[u8]>>>,
    touched: Vec<usize>,
}

const PAGE: usize = 0x1000;

impl Machine {
    pub fn new(image: &Image) -> Machine {
        let mut mem = vec![0u8; MEM_TOP as usize];
        for o in &image.objects {
            mem[o.base as usize..o.base as usize + o.data.len()].copy_from_slice(&o.data);
        }
        let root = image.path.as_deref().and_then(root_for);
        Machine { mem, dpmi_top: 0, dos: Dos::new(root), fault: Cell::new(false), guards: Cell::new(0), stopped: Cell::new(false), journal: Vec::new(), stopped_top: Cell::new(0), last_latched: Cell::new(false), bounding: Cell::new(false), last_bounded: Cell::new(false), nest: Cell::new(0), text_nest: Cell::new(0), visits: RefCell::new(Vec::new()), exit_code: None, fixes: 0, playing: false, terrain: false, unhooked_fatal: None, spec: None }
    }

    /// The bytes at `a..a+n`, or None (noting a fault) past MEM_TOP.
    #[inline]
    fn span(&self, a: u32, n: usize) -> Option<std::ops::Range<usize>> {
        let at = a as usize;
        if at.checked_add(n).is_some_and(|end| end <= self.mem.len()) {
            Some(at..at + n)
        } else if self.guards.get() > 0 {
            self.fault.set(true);
            if !self.stopped.replace(true) {
                self.stopped_top.set(self.dpmi_top);
            }
            None
        } else {
            panic!("access at {a:#x} past the address space (outside Machine::guard)")
        }
    }

    /// Inside `guard`: has memory past MEM_TOP been touched yet? (For loops
    /// that would otherwise run on with the zeros such reads give, where
    /// the original has stopped at its fault.)
    #[inline]
    pub fn faulted(&self) -> bool {
        self.fault.get()
    }

    /// Did the last outermost guard stop at a latched fault (an access
    /// past MEM_TOP - the original's own faulting access)? A None without
    /// it is a modelled stop (an overrun the port detects, an unported
    /// code) that need not be where the original faults: tests compare a
    /// fault line's state only when this is set.
    pub fn latched(&self) -> bool {
        self.last_latched.get()
    }

    /// Did the last outermost guard stop at a `bound_stop`?
    pub fn bounded(&self) -> bool {
        self.last_bounded.get()
    }

    /// The port gives up on an endless loop of the original's, at the point
    /// the generator stops the original too (harness/bound.py): from here
    /// on the run is stopped as at a fault - the guard gives None, later
    /// writes are undone and recorders drop calls (the original never gets
    /// past this point) - but it is no latched fault (`latched` is false,
    /// `bounded` true). Outside a guard it only marks nothing; the caller
    /// returns None either way.
    pub fn bound_stop(&self) {
        if self.guards.get() > 0 && !self.stopped.get() {
            self.fault.set(true);
            self.stopped.set(true);
            self.stopped_top.set(self.dpmi_top);
            self.bounding.set(true);
        }
    }

    /// The game has ended (`exit_code`) and a loop still asks for a frame:
    /// the original's exit never returns to it, so the run stops here, as
    /// `bound_stop` stops one.
    pub fn ended_stop(&self) -> bool {
        let ended = self.exit_code.is_some();
        if ended {
            self.bound_stop();
        }
        ended
    }

    /// One more level of a bounded recursion; returns the levels active
    /// before it (the depth the port's bound compares).
    pub fn nest_enter(&self) -> u32 {
        let d = self.nest.get();
        self.nest.set(d + 1);
        d
    }

    /// One more visit of the loop at `site` (the original's address that
    /// harness/bound.py `count` hooks) that the port bounds by count (the
    /// original draws for ever: qinit's place picker): past `limit` visits
    /// of that loop in this run it stops the run (`bound_stop`) and
    /// returns true - the caller returns None. Each loop counts on its
    /// own, as bound.py's hooks do.
    ///
    /// The limits are some ten times what one recorded run needs. A turn
    /// played can hold far more honest work than that - two weeks passing
    /// at once, a hundred creatures' pictures decoded - so a game being
    /// played has 64 times the room (an endless loop still ends).
    pub fn count_bound(&self, site: u32, limit: u32) -> bool {
        let limit = if self.playing { limit.saturating_mul(64) } else { limit };
        let mut visits = self.visits.borrow_mut();
        let v = match visits.iter_mut().find(|(a, _)| *a == site) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                visits.push((site, 1));
                1
            }
        };
        drop(visits);
        if v > limit {
            self.bound_stop();
            true
        } else {
            false
        }
    }

    /// A frame went to a front end: the loops `count_bound` watches start
    /// over. A screen that keeps its own loop (the map, the travel map) is
    /// one run however long it stays open, and its frames' honest work
    /// must not add up to the limit of an endless loop.
    pub fn frame_shown(&self) {
        self.visits.borrow_mut().clear();
    }

    /// A level of a bounded recursion returned.
    pub fn nest_exit(&self) {
        self.nest.set(self.nest.get().saturating_sub(1));
    }

    /// One more level of the text expander; returns the levels active
    /// before it.
    pub fn text_enter(&self) -> u32 {
        let d = self.text_nest.get();
        self.text_nest.set(d + 1);
        d
    }

    /// A level of the text expander returned.
    pub fn text_exit(&self) {
        self.text_nest.set(self.text_nest.get().saturating_sub(1));
    }

    /// Inside guards: has any fault happened since the outermost guard
    /// began (one a nested guard already turned into None included)?
    #[inline]
    pub fn stopped(&self) -> bool {
        self.stopped.get()
    }

    /// Before writing a..a+n directly into `mem`: past a fault, journal the
    /// bytes so the outermost guard's end puts them back (w8/w16/w32 do
    /// this themselves).
    #[inline]
    pub fn note_write(&mut self, a: u32, n: usize) {
        if let Some(sp) = self.spec.as_mut() {
            let end = (a as usize).saturating_add(n).min(self.mem.len());
            if (a as usize) < end {
                for p in a as usize / PAGE..=(end - 1) / PAGE {
                    if sp.pages[p].is_none() {
                        sp.pages[p] = Some(self.mem[p * PAGE..(p + 1) * PAGE].into());
                        sp.touched.push(p);
                    }
                }
            }
        }
        if self.stopped.get() {
            let end = (a as usize).saturating_add(n).min(self.mem.len());
            for at in (a as usize).min(end)..end {
                self.journal.push((at as u32, self.mem[at]));
            }
        }
    }

    /// This machine made a copy of `o`, its memory's allocation reused (a
    /// clone's fresh 32 MB costs its pages' first touches).
    pub fn copy_from(&mut self, o: &Machine) {
        let mem = std::mem::take(&mut self.mem);
        let mut mem = if mem.len() == o.mem.len() { mem } else { vec![0; o.mem.len()] };
        mem.copy_from_slice(&o.mem);
        *self = Machine { mem: Vec::new(), ..o.clone_without_mem() };
        self.mem = mem;
    }

    /// A copy holding only the memory's pages that are not all zero (the
    /// rest left to the system's zeroed pages, untouched): the game uses
    /// some 4 MB of its 32, so a copy is that much resident, not 32.
    pub fn sparse_copy(&self) -> Machine {
        let mut mem = vec![0u8; self.mem.len()];
        for (d, s) in mem.chunks_mut(4096).zip(self.mem.chunks(4096)) {
            if s.chunks_exact(8).any(|w| u64::from_ne_bytes(w.try_into().unwrap()) != 0) || s.len() % 8 != 0 {
                d.copy_from_slice(s);
            }
        }
        let mut m = self.clone_without_mem();
        m.mem = mem;
        m
    }

    /// A machine to `copy_from` into later: `len` bytes of memory, every
    /// page already touched (so the copy is a copy only), nothing else set.
    pub fn spare(len: usize) -> Machine {
        let mut mem = vec![0u8; len];
        for i in (0..len).step_by(4096) {
            mem[i] = 1;
        }
        let mut m = Machine { mem: Vec::new(), ..Machine::empty() };
        m.mem = mem;
        m
    }

    fn empty() -> Machine {
        Machine {
            mem: Vec::new(),
            dpmi_top: 0,
            dos: Dos::default(),
            fault: Cell::new(false),
            guards: Cell::new(0),
            stopped: Cell::new(false),
            journal: Vec::new(),
            stopped_top: Cell::new(0),
            last_latched: Cell::new(false),
            bounding: Cell::new(false),
            last_bounded: Cell::new(false),
            nest: Cell::new(0),
            text_nest: Cell::new(0),
            visits: RefCell::new(Vec::new()),
            exit_code: None,
            fixes: 0,
            playing: false,
            terrain: false,
            unhooked_fatal: None,
            spec: None,
        }
    }

    /// A clone with no memory (for `copy_from`).
    fn clone_without_mem(&self) -> Machine {
        Machine {
            mem: Vec::new(),
            dpmi_top: self.dpmi_top,
            dos: self.dos.clone(),
            fault: self.fault.clone(),
            guards: self.guards.clone(),
            stopped: self.stopped.clone(),
            journal: self.journal.clone(),
            last_latched: self.last_latched.clone(),
            stopped_top: self.stopped_top.clone(),
            bounding: self.bounding.clone(),
            last_bounded: self.last_bounded.clone(),
            nest: self.nest.clone(),
            text_nest: self.text_nest.clone(),
            visits: self.visits.clone(),
            exit_code: self.exit_code,
            fixes: self.fixes,
            playing: self.playing,
            terrain: self.terrain,
            unhooked_fatal: self.unhooked_fatal,
            spec: self.spec.clone(),
        }
    }

    /// May `n` bytes at `a` be written straight into `mem` (no journal
    /// wanting them): nothing latched, and outside a speculative run or
    /// inside its kept range.
    #[inline]
    pub fn direct(&self, a: u32, n: usize) -> bool {
        !self.stopped.get()
            && self.spec.as_ref().is_none_or(|sp| {
                let (a, e) = (a as usize, a as usize + n);
                (a >= sp.keep.0 as usize && e <= sp.keep.1 as usize)
                    || (n > 0 && sp.pages.get(a / PAGE).is_some_and(|p| p.is_some())
                        && sp.pages.get((e - 1) / PAGE).is_some_and(|p| p.is_some()))
            })
    }

    /// Run `f` speculatively: every write it makes outside `keep` (start,
    /// end) is undone after it, and the guards' latches, the arena top, the
    /// exit and DOS's files put back as they were - as if it never ran, but
    /// for what it wrote in `keep`. Its own faults stay inside it.
    pub fn speculate<T>(&mut self, keep: (u32, u32), f: impl FnOnce(&mut Machine) -> T) -> T {
        let cells = (
            self.fault.get(),
            self.guards.get(),
            self.stopped.get(),
            self.last_latched.get(),
            self.stopped_top.get(),
            self.bounding.get(),
            self.last_bounded.get(),
            self.nest.get(),
            self.text_nest.get(),
        );
        let visits = self.visits.borrow().clone();
        let (journal, top, exit, fatal) = (self.journal.len(), self.dpmi_top, self.exit_code, self.unhooked_fatal);
        let dos = self.dos.clone();
        let pages = vec![None; self.mem.len().div_ceil(PAGE)];
        let outer = self.spec.replace(Spec { keep, pages, touched: Vec::new() });
        let r = f(self);
        let sp = std::mem::replace(&mut self.spec, outer).unwrap();
        let (ks, ke) = (keep.0 as usize, keep.1 as usize);
        for p in sp.touched {
            let old = sp.pages[p].as_ref().unwrap();
            let (s0, e0) = (p * PAGE, (p + 1) * PAGE);
            // all of the page but the kept range's bytes
            for (from, to) in [(s0, ks.clamp(s0, e0)), (ke.clamp(s0, e0), e0)] {
                if from < to {
                    self.mem[from..to].copy_from_slice(&old[from - s0..to - s0]);
                }
            }
        }
        self.fault.set(cells.0);
        self.guards.set(cells.1);
        self.stopped.set(cells.2);
        self.last_latched.set(cells.3);
        self.stopped_top.set(cells.4);
        self.bounding.set(cells.5);
        self.last_bounded.set(cells.6);
        self.nest.set(cells.7);
        self.text_nest.set(cells.8);
        *self.visits.borrow_mut() = visits;
        self.journal.truncate(journal);
        self.dpmi_top = top;
        self.exit_code = exit;
        self.unhooked_fatal = fatal;
        self.dos = dos;
        r
    }

    /// Run `f`; None if it touched memory past MEM_TOP, where the original
    /// faults (a fault inside a nested guard stays with that guard).
    pub fn guard<T>(&mut self, f: impl FnOnce(&mut Machine) -> T) -> Option<T> {
        let outer = self.fault.replace(false);
        self.guards.set(self.guards.get() + 1);
        let r = f(self);
        self.guards.set(self.guards.get() - 1);
        if self.guards.get() == 0 {
            let bounded = self.bounding.replace(false);
            self.last_bounded.set(bounded);
            self.last_latched.set(self.stopped.get() && !bounded);
            self.nest.set(0);
            self.text_nest.set(0);
            self.visits.borrow_mut().clear();
        }
        if self.guards.get() == 0 && self.stopped.replace(false) {
            // back to the memory at the original's fault
            while let Some((a, b)) = self.journal.pop() {
                self.mem[a as usize] = b;
            }
            self.dpmi_top = self.stopped_top.get();
        }
        let faulted = self.fault.replace(outer);
        if faulted { None } else { Some(r) }
    }

    /// 50069, the fatal error box, around its presentation `show` (the
    /// message, recorded by the caller's hooks): it clears [187CAD], then
    /// returns only when an error is already being reported ([1962AA]
    /// set); otherwise it puts the message up, logs it and exits the game
    /// with code 10. True when the game ended - the caller then returns
    /// None, as nothing of it runs on in the original.
    /// Inside a guard whose fault latch is already set the original has
    /// stopped at that fault, before any box: nothing is shown and the
    /// game is not ended, but the caller still stops (guarded reads past
    /// MEM_TOP give 0 and let the port run on to a box the original never
    /// reaches).
    pub fn fatal_box(&mut self, show: impl FnOnce(&mut Machine)) -> bool {
        if self.fault.get() || self.stopped.get() {
            return true;
        }
        show(self);
        self.w32(0x18_7CAD, 0);
        if self.r8(0x19_62AA) != 0 {
            return false;
        }
        self.exit_code = Some(10);
        true
    }

    /// The fatal box where no hooks reach: the message is kept in
    /// `unhooked_fatal` for the tests' call logs.
    pub fn fatal_box_unhooked(&mut self, msg: u32) -> bool {
        self.fatal_box(|m| m.unhooked_fatal = Some(msg))
    }

    #[inline]
    pub fn r8(&self, a: u32) -> u8 {
        self.span(a, 1).map_or(0, |r| self.mem[r.start])
    }

    #[inline]
    pub fn r16(&self, a: u32) -> u16 {
        self.span(a, 2).map_or(0, |r| u16::from_le_bytes(self.mem[r].try_into().unwrap()))
    }

    #[inline]
    pub fn r32(&self, a: u32) -> u32 {
        self.span(a, 4).map_or(0, |r| u32::from_le_bytes(self.mem[r].try_into().unwrap()))
    }

    #[inline]
    pub fn w8(&mut self, a: u32, v: u8) {
        if let Some(r) = self.span(a, 1) {
            self.note_write(a, 1);
            self.mem[r.start] = v;
        }
    }

    #[inline]
    pub fn w16(&mut self, a: u32, v: u16) {
        self.store_n(a, v.to_le_bytes());
    }

    #[inline]
    pub fn w32(&mut self, a: u32, v: u32) {
        self.store_n(a, v.to_le_bytes());
    }

    /// A store of N bytes: wholly in memory with nothing latched (the
    /// common case) a plain write of a fixed size; otherwise `store`.
    #[inline]
    fn store_n<const N: usize>(&mut self, a: u32, bytes: [u8; N]) {
        let at = a as usize;
        if self.direct(a, N) {
            if let Some(to) = self.mem.get_mut(at..at + N) {
                to.copy_from_slice(&bytes);
                return;
            }
        }
        self.store(a, &bytes);
    }

    /// A multi-byte store as the reference emulator does it: one that
    /// straddles MEM_TOP writes its bytes below the top, then faults on the
    /// rest (unicorn, like QEMU, splits a store crossing into an unmapped
    /// page; real hardware would write neither part - the vectors come
    /// from unicorn). A store wholly in memory is one write.
    fn store(&mut self, a: u32, bytes: &[u8]) {
        let at = a as usize;
        let n = bytes.len();
        if at.checked_add(n).is_none_or(|end| end > self.mem.len()) && at < self.mem.len() && self.guards.get() > 0 {
            let k = self.mem.len() - at;
            self.note_write(a, k);
            self.mem[at..].copy_from_slice(&bytes[..k]);
        }
        if let Some(r) = self.span(a, n) {
            self.note_write(a, n);
            self.mem[r].copy_from_slice(bytes);
        }
    }
}
