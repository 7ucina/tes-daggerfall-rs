//! talk.c against the original (harness/gen_talk.py).
use daggerfall::converse;
use daggerfall::dos::{root_for, Dos};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::talk::*;
use daggerfall::text::{self, TextHooks};
use daggerfall::time::TimeHooks;
mod common;
use common::hex;

const BUFS: [(u32, usize); 20] = [
    (0x30_0000, 0x400),
    (0x30_1000, 0x400),
    (0x30_2000, 0x400),
    (0x30_3000, 0x60),
    (0x30_4000, 0x2000),
    (0x30_6000, 0x100),
    (0x30_7000, 0x10),
    (0x30_8000, 0x100),
    (0x30_9000, 0x60),
    (0x30_A000, 0x60),
    (0x30_B000, 0x40),
    (0x30_C000, 0x100),
    (0x30_D000, 0x400),
    (0x31_0000, 0x40),
    (0x31_1000, 0x400),
    (0x31_2000, 0x800),
    (0x31_3000, 0x400),
    (0x31_3800, 0x400),
    (0x31_4000, 0x100),
    (0x31_4400, 0x100),
];
const OBJ: u32 = 0x30_1000;
const RUMS: u32 = 0x31_4400;
const DIRBUF: u32 = 0x32_0000;
const SCR: u32 = 0x34_0000;
const FONT: u32 = 0x36_0000;
const NAME: u32 = 0x3F_0000;
/// Digested only (gen_talk.SEEN).
const SEEN: [(u32, usize); 4] = [(DIRBUF, 0x1_4000), (SCR + 90000, 0x800), (SCR + 95000, 0x800), (0, 0x1_0000)];

/// Replays the original's call log: each call must be the next one logged,
/// and gets the answer the log recorded.
struct Replay {
    want: Vec<Vec<u32>>,
    tags: Vec<String>,
    at: usize,
    case: String,
    /// time passing's callees (timestubs)
    tlog: Vec<String>,
    /// 3D412's stale directory-size words, in order (a line's "stale:")
    stale: std::collections::VecDeque<u16>,
}

impl Replay {
    fn call(&mut self, m: &Machine, tag: &str, args: &[u32], returns: bool) -> u32 {
        if m.stopped() {
            // the original made no calls after its faulting instruction
            return 0;
        }
        let i = self.at;
        assert!(i < self.want.len(), "extra call {tag} {args:x?} in {}", self.case);
        assert_eq!(self.tags[i], tag, "call {i} in {}", self.case);
        let w = &self.want[i];
        assert_eq!(&w[..args.len()], args, "call {i} {tag} in {}", self.case);
        self.at += 1;
        if returns { w[args.len()] } else { 0 }
    }
}

impl TextHooks for Replay {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.call(m, "Q", &[name, kind, other], true))
    }
    /// 342E3 for real (gen_talk logs "B building" and lets it run).
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        self.call(m, "B", &[building], false);
        if m.stopped() {
            return 0;
        }
        daggerfall::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.call(m, "E", &[msg], false);
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        daggerfall::talk::hint(m, self, alt)
    }
    /// 3D412's stale size: the original's word where the line has one,
    /// else the port's stand-in slot (the trait's default)
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        self.stale.pop_front().unwrap_or_else(|| m.r16(0x3E_8C00))
    }
}

/// The fee's journey passes time for real (time.rs); its callees are
/// logged as gen_talk's timestubs log them, but the notice line and the
/// rumour text's callees, which are gen_talk's own.
impl TimeHooks for Replay {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x7_CBA1 => {
                Replay::call(self, m, "N", &args[..1], false);
                0
            }
            0x3_42E3 => self.building_npc(m, args[0]),
            0x2_CE9E => self.quest_symbol(m, args[0], args[1], args[2]).unwrap_or(0),
            0x5_0069 => {
                Replay::call(self, m, "E", &args[..1], false);
                0
            }
            // no time passing logged past a fault (every stub answers 0)
            _ if m.stopped() => 0,
            _ => common::time_call(&mut self.tlog, addr, args),
        }
    }
    // the rumours of the world's update are stubs (timestubs' default)
    fn real_rumours(&self) -> bool {
        false
    }
}

impl TalkHooks for Replay {
    fn draw_text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) {
        self.call(m, "T", &[text, x, y, colour.unwrap_or(0), width], false);
    }
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.call(m, "M", &[id], false);
    }
    fn notice(&mut self, m: &mut Machine, text: u32) {
        self.call(m, "N", &[text], false);
    }
    fn person_block(&mut self, m: &mut Machine, obj: u32) -> u32 {
        self.call(m, "P", &[obj], true)
    }
    fn place_known(&mut self, m: &mut Machine, place: u32) -> u32 {
        self.call(m, "K", &[place], true)
    }
    // reveal: 287BD for real (the trait's default, keep::mark_place)
    fn distance(&mut self, m: &mut Machine, x1: u32, z1: u32, x2: u32, z2: u32) -> u32 {
        self.call(m, "D", &[x1, z1, x2, z2], true)
    }
    /// gen_talk stubs 41347 ("G") but in block 6, where it runs for real
    /// with each line of sight logged ("V"): the log's next call says which
    fn crime_seen(&mut self, m: &mut Machine) -> Option<u32> {
        if self.tags.get(self.at).is_some_and(|t| t == "G") {
            return Some(self.call(m, "G", &[], true));
        }
        daggerfall::talk::crime_seen(m, self)
    }
    fn line_of_sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32 {
        self.call(m, "V", &[a, b], true)
    }
    fn send_guards(&mut self, m: &mut Machine, reason: u32) {
        self.call(m, "S", &[reason], false);
    }
    fn mode(&mut self, m: &mut Machine, n: u32) {
        self.call(m, "X", &[n], false);
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.call(m, "I", &[name, 0], true)
    }
    fn person_face(&mut self, m: &mut Machine, obj: u32, face: u32) -> Option<()> {
        self.call(m, "A", &[obj, face], false);
        Some(())
    }
    fn list_item(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) {
        match colour {
            Some(c) => self.call(m, "L", &[text, x, y, c, width], false),
            None => self.call(m, "L4", &[text, x, y, width], false),
        };
    }
    fn drain(&mut self, m: &mut Machine) {
        self.call(m, "Z", &[], false);
    }
    fn pressed(&mut self, m: &mut Machine, code: u32) -> u32 {
        self.call(m, "J", &[code], true)
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

/// None as the generator writes it: the game ended at the fatal box, or a
/// fault.
fn ended(m: &Machine) -> String {
    if m.exit_code == Some(10) {
        "exit"
    } else if m.bounded() {
        // stopped where the port gives up an endless scan (bound.text)
        "bound"
    } else {
        "fault"
    }
    .to_string()
}

fn hx(m: &Machine, r: Option<u32>) -> String {
    r.map_or_else(|| ended(m), |v| format!("{v:x}"))
}

/// gen_talk.session: low memory and the directory buffer cleared, the
/// synthetic font, TEXT.RSC opened, the scratch pointer, three heap
/// blocks for the pictures.
fn session(m: &mut Machine) {
    m.mem[0..0x1_0000].fill(0);
    m.mem[DIRBUF as usize..FONT as usize + 0x400].fill(0);
    m.w32(0x12_DA74, FONT + 0x100);
    for i in -0x21i32..0xDF {
        m.w16((FONT + 0x100 + 6) as i32 as u32 + (4 * i) as u32, ((i * 7).rem_euclid(11) + 1) as u16);
    }
    put(m, NAME, b"ARENA2\\TEXT.RSC\0");
    let fd = daggerfall::clib::open(m, NAME, 0x200, 0);
    m.w32(text::TEXT_RSC, fd);
    m.w32(text::DIRECTORY, DIRBUF);
    m.w32(0x14_7954, SCR);
    for _ in 0..3 {
        daggerfall::heap::alloc(m, 0x100, 0x17_03F0, 0);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let root = img.path.as_deref().and_then(root_for);
    let (mut cases, mut unported) = (0, 0);
    let mut faults = 0;
    let mut seen = std::collections::BTreeMap::new();
    let mut high = 0usize;
    let mut wild = false;
    for line in common::vectors("talk.txt").lines() {
        common::leak_case(&mut m);
        high = high.max(m.dpmi_top as usize);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        // restore the booted machine (as harness dos.Snapshot)
        for (a, n) in [(0x1_0000usize, 0x1B_6000 - 0x1_0000), (0x3E_0000, 0x2_0000)] {
            m.mem[a..a + n].copy_from_slice(&base.mem[a..a + n]);
        }
        let top = m.dpmi_top.max(base.dpmi_top) as usize;
        m.mem[0x100_0000..top].copy_from_slice(&base.mem[0x100_0000..top]);
        // the heap's growth writes past the arena's top; the harness's
        // arena comes back zeroed there
        let hi = (high.max(top) + 0x2_0000).min(m.mem.len());
        m.mem[base.dpmi_top as usize..hi].fill(0);
        m.dpmi_top = base.dpmi_top;
        // after a case that faulted or ended the game, memory the restore
        // leaves is wiped (gen_talk.restore): the two runaways differ
        if wild {
            m.mem[0x1B_6000..0x3E_0000].fill(0);
            m.mem[0x40_0000..0x100_0000].fill(0);
            m.mem[base.dpmi_top as usize..].fill(0);
        }
        m.dos = Dos::new(root.clone());
        m.exit_code = None;
        session(&mut m);
        // RUMOR.DAT, read for real by 1D46A
        if p[6] != "-" {
            let b: Vec<u8> = (0..if p[6] == "e" { 0 } else { p[6].len() }).step_by(2).map(|i| u8::from_str_radix(&p[6][i..i + 2], 16).unwrap()).collect();
            let f = m.dos.create("\\DAGGER\\RUMOR.DAT").unwrap();
            m.dos.write(f, &b).unwrap();
            m.dos.close(f).unwrap();
        }
        for f in p[1].split(',') {
            let v: Vec<&str> = f.split(':').collect();
            let (a, n, s) = (hex(v[0]) as usize, hex(v[1]) as usize, v[2].parse::<u64>().unwrap());
            m.mem[a..a + n].copy_from_slice(&common::fill(s, n));
        }
        for w in p[2].split(',') {
            let (a, b) = w.split_once(':').unwrap();
            put(&mut m, hex(a), &unhex(b));
        }
        let (res, log) = p[4].split_once(' ').unwrap();
        wild = res.contains("fault") || res.contains("hang") || res.contains("exit") || res.contains("bound");
        let mut h = Replay {
            want: vec![],
            tags: vec![],
            at: 0,
            case: format!("{} {}", head[0], head[1]),
            tlog: vec![],
            stale: Default::default(),
        };
        // the line's optional tail (gen_talk.extra): a notes file planted
        // ("note:NAME:HEX"), 3D412's stale words, the files after 287BD
        let mut files_want = None;
        for f in p.iter().skip(8) {
            if let Some(v) = f.strip_prefix("note:") {
                let (name, data) = v.split_once(':').unwrap();
                let b = unhex(data);
                let fd = m.dos.create(&format!("\\DAGGER\\{}", name.to_uppercase())).unwrap();
                m.dos.write(fd, &b).unwrap();
                m.dos.close(fd).unwrap();
            } else if let Some(v) = f.strip_prefix("stale:") {
                h.stale = v.split(',').map(|w| hex(w) as u16).collect();
            } else if let Some(v) = f.strip_prefix("files:") {
                files_want = Some(v.to_string());
            } else {
                panic!("tail field {f}");
            }
        }
        if log != "-" {
            for c in log.split(" ; ") {
                let mut it = c.split(' ');
                h.tags.push(it.next().unwrap().to_string());
                h.want.push(it.map(hex).collect());
            }
        }
        let args: Vec<&str> = p[3].split(' ').collect();
        let got = match head[0] {
            "start" => start(&mut m, &mut h, OBJ).map_or_else(|| ended(&m), |()| "-".to_string()),
            "fee" => {
                let mut out = vec![];
                for a in &args {
                    m.w8(ANSWER, hex(a) as u8);
                    let r = fee_step(&mut m, &mut h);
                    out.push(hx(&m, r));
                    if r.is_none() {
                        break;
                    }
                }
                out.join(",")
            }
            "garble" => {
                let r = garble(&mut m, &mut h, 0x31337);
                hx(&m, r)
            }
            "answer" => {
                let r = answer(&mut m, &mut h, hex(p[3]));
                hx(&m, r)
            }
            "dist" => format!("{:x}", distance_to(&mut m, &mut h, 0x30_B020)),
            "event" | "endevent" => {
                let a: Vec<u32> = args.iter().map(|s| hex(s)).collect();
                if head[0] == "event" {
                    match start_event(&mut m, a[0], a[1]) {
                        Some(()) => "ok".to_string(),
                        None => ended(&m),
                    }
                } else {
                    end_event(&mut m, a[0], a[1]);
                    "ok".to_string()
                }
            }
            "rumour" | "rumclear" => {
                let block = match args[0] {
                    "alloc" => daggerfall::heap::alloc(&mut m, hex(args[1]), 0x17_02CC, 0x10),
                    "freed" => 0x9797_9797,
                    _ => 0,
                };
                m.w32(RUMOUR_BLOCK, block);
                if head[0] == "rumour" {
                    set_rumour(&mut m, 0x31337);
                } else {
                    clear_rumour(&mut m);
                }
                "ok".to_string()
            }
            "layout" => {
                converse::reset_log(&mut m);
                for t in &args {
                    let f: Vec<&str> = t.split(',').collect();
                    let mut text = if f[0] == "-" { vec![] } else { unhex(f[0]) };
                    text.push(0);
                    put(&mut m, RUMS, &text);
                    m.w8(0x19_0D0F, hex(f[3]) as u8);
                    converse::layout(&mut m, RUMS, hex(f[1]), hex(f[2]));
                }
                format!("{:x}:{:x}", m.r32(converse::LINES), m.r32(converse::HEAD_LINES))
            }
            "face" | "line" | "qrc" | "rsc" => {
                let a: Vec<u32> = args.iter().map(|s| hex(s)).collect();
                let r = match head[0] {
                    "face" => person_face(&mut m, a[0], a[1]),
                    "qrc" => m.guard(|m| text::quest_message(m, &mut h, a[0], a[1], a[2])).flatten(),
                    "rsc" => m.guard(|m| text::text_record(m, &mut h, a[0], 0, 0)).flatten(),
                    _ => list_line(&mut m, &mut h, a[0], a[1], a[2], Some(a[3]), a[4]),
                };
                match r {
                    Some(()) => "ok".to_string(),
                    None => ended(&m),
                }
            }
            "news" => match m.guard(|m| converse::any_news(m, &mut h)).flatten() {
                Some(()) => {
                    let (list, n) = (m.r32(0x19_657C) as usize, m.r16(0x19_66A2) as usize);
                    format!("ok:{n:x}:{:08x}", common::fnv(&m.mem[list..list + (6 * n).min(0x1000)]))
                }
                None => ended(&m),
            },
            "lines" => match m.guard(|m| converse::topic_lines(m, &mut h)).flatten() {
                Some(()) => format!("ok:{:x}:{:x}", m.r32(0x19_65B8), m.r16(0x14_2948)),
                None => ended(&m),
            },
            "cats" => {
                converse::answer_lines(&mut m, &mut h);
                format!("ok:{:x}", m.r32(0x19_65B8))
            }
            "click" => match converse::click_list(&mut m, &mut h, hex(args[0])) {
                Some(()) => format!("ok:{:x}", m.r32(0x19_65E8)),
                None => ended(&m),
            },
            "knows" => {
                let r = converse::knows(&mut m);
                hx(&m, r)
            }
            "person" => {
                let r = m.guard(converse::random_person).flatten();
                hx(&m, r)
            }
            "ask" => {
                converse::reset_log(&mut m);
                m.w8(0x19_0D0F, 1);
                for k in 0..hex(args[0]) {
                    put(&mut m, RUMS, format!("Heading {k}\0").as_bytes());
                    converse::add_line(&mut m, RUMS);
                }
                m.w8(0x19_0D0F, 0);
                match m.guard(|m| converse::ask(m, &mut h)).flatten() {
                    Some(()) => format!("ok:{:x}", m.r32(converse::LINES)),
                    None => ended(&m),
                }
            }
            op => {
                for (at, k) in [0x19_65EC, 0x19_5BE8, 0x19_65E4, 0x19_658C, 0x19_65F8].into_iter().zip(&args) {
                    let v = match *k {
                        "none" => 0,
                        "freed" => 0x9797_9797,
                        _ => daggerfall::heap::alloc(&mut m, 0x40, 0x17_03F0, 1),
                    };
                    m.w32(at, v);
                }
                m.w32(converse::TOPICS, DIRBUF + 0xFD00);
                put(&mut m, DIRBUF + 0xFD00, &common::fill(n * 16 + 15, 0x800));
                let r = match op {
                    "converse" => converse::converse(&mut m, &mut h, hex(args[5])),
                    "reaction" => Some(converse::reaction(&mut m)),
                    "greet" => Some(converse::greeting(&mut m, hex(args[5]))),
                    "end" => converse::end(&mut m, &mut h).map(|()| 0),
                    "qtopics" => {
                        m.w32(converse::TOPIC_COUNT, hex(args[6]));
                        m.guard(|m| converse::quest_topics(m, &mut h, hex(args[5]))).flatten().map(|()| 0)
                    }
                    "places" => m.guard(|m| converse::place_topics(m, &mut h)).flatten().map(|()| 0),
                    o => panic!("{o}"),
                };
                match (op, r) {
                    ("end" | "qtopics" | "places", Some(_)) => format!("ok:{:x}", m.r32(converse::TOPIC_COUNT)),
                    _ => hx(&m, r),
                }
            }
        };
        *seen.entry(format!("{} {}", head[0], if res == "fault" || res == "exit" { res } else { "ok" })).or_insert(0) += 1;
        if res.contains("hang") {
            // the original ran out the generator's budget anywhere: the
            // result only (the port stops at its own fault)
            assert_eq!(got, res.replace("hang", "fault"), "{}", h.case);
            cases += 1;
            continue;
        }
        if head[3] == "U" && (got.ends_with("fault") || got.ends_with("exit")) && got != res {
            unported += 1;
            continue;
        }
        if res == "fault" && !m.latched() {
            // a modelled stop: the result only
            assert_eq!(got, "fault", "{}", h.case);
            cases += 1;
            continue;
        }
        if res == "fault" {
            // the calls and state up to the fault are compared below
            faults += 1;
        }
        assert_eq!(got, res, "result: {}", h.case);
        assert_eq!(h.at, h.want.len(), "calls missing in {}", h.case);
        let mut ds = vec![
            // DGROUP below the start-up stack (boot's residue there is not modelled)
            format!("{:08x}", common::fnv(&m.mem[0x17_0000..0x1B_4000])),
            format!("{:08x}", common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize])),
        ];
        for (a, n) in BUFS.iter().chain(SEEN.iter()) {
            ds.push(format!("{:08x}", common::fnv(&m.mem[*a as usize..*a as usize + n])));
        }
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[5], "digests: {}", h.case);
        assert_eq!(common::time_digest(&h.tlog), p[7], "time passing: {}", h.case);
        if let Some(want) = files_want {
            let files: Vec<String> =
                m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), common::fnv(v))).collect();
            assert_eq!(format!("{:08x}", common::fnv(files.join("\n").as_bytes())), want, "files: {}", h.case);
        }
        cases += 1;
    }
    eprintln!("{seen:?}");
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
    assert!(cases > 0);
    assert!(unported * 10 < cases, "{unported} of {cases} unported");
}
