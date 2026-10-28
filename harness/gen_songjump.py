"""SOS's song-level jump B1437 (A77EB's FEh 15h/16h; B1521 each track to
its label) under the original, for src/sos.rs's song_jump
(tests/songjump.rs), in cases the game's songs don't reach: there every
track is still playing at the jump (+20h bit 15) and the labels asked
for are the songs' own, so B1437 never puts a track back into the active
list. Here some tracks are ended first and the label is drawn from the
tracks' tables or at random.

Per case: gen_audioseq's set-up (a fresh boot, sosez's init with the
OPL3 device A009h, MIDI.BSA, the song loaded by 11870 and started by
A27A0), `k` timer interrupts, then each track in the `ends` mask
(never every playing one) ended through A77EB's FFh 2Fh
(A77EB(song, track, FFh, 2Fh, 0, 0, 0)), then B1437(song, to), then 500 more interrupts. Before the jump some tracks
lose their channel record's bit (+21h bit 10h) or label table (+63h),
and one table's labels may be rewritten so that `to` is found past its
first entry, or has bit 15 set.

Line: song | case k | ends (hex mask over the song's tracks) | to (hex) |
the start state as gen_audioseq records it | B1437's result | the
messages from the ends and the jump (count:fnv) | the state after the
jump (fnv: the song, its note list, channel table, the channel records,
the timer's arrays, then [18BA98]) | the messages of the 500
interrupts | the state after them | the changes before the jump (track
index: c the bit cleared, z no table (and the byte at 0 set to 2), nN the count byte set to N and
the entries past the first copies of it, lJ:X
label J set to X; 0:f every channel record taken at priority 0, a free
one's held group pointed at an empty one at 300100h; then pV a track's
priority +77h set to V, qV its link +95h to V; in the aimed cases eV its
+47h set to V, kB its controller cache set to the bytes B, 0:vV the
song's volume +106h set to V) | the aimed
cases' changes after the jump (xB the event stream B at 300200h + 80h *
track, its delta run out; 0:s the song paused).

The AIM aimed cases after the N random ones reach what audio-4's
mutation check found the songs never do (stream() and the loop say
which)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_ESP  # noqa: E402

N = int(sys.argv[4]) if len(sys.argv) > 4 else 60
# the aimed cases after the N random ones (audio-4's survivors): equal
# track priorities, a paused song, a cache that holds values, and event
# streams the songs don't have (67h/68h masks, a status byte of 80h)
AIM = 40
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI', 'FGOOD.HMI', 'FM_SQR_2.HMI', 'TAVERN.HMI',
         'DUNGEON.HMI']
NAME = 0x300000
SEND = 0x1001000 + 0x68B


def digest(msgs):
    return '%x:%08x' % (len(msgs), fnv(b''.join(bytes(m) for m in msgs)))


def stream():
    """A hand-built event stream: controllers 67h/68h (mask values, 73h
    among them), 07h/0Ah, 69h 0/1 (the record let go and locked again:
    ABC2C replays the cache), a program, running status, deltas between;
    then a note off with status byte 80h, which A77EB answers 0 (the
    track stalls there), or a delta too long to end in 500 interrupts."""
    b = []
    last = 0
    for _ in range(r.randrange(1, 9)):
        x = r.random()
        st = 0xB0 | r.randrange(16)
        if x >= 0.8 and last != 0xB0:
            # running status only after a controller (two data bytes)
            x = 0.4
        if x < 0.8:
            last = 0xC0 if 0.7 <= x else 0xB0
        if x < 0.35:
            b += [st, r.choice([0x67, 0x68]), r.choice([0x73, 0, 0x1f, 0x20, 0x45, 0x60, 0x7f, r.randrange(0x80)])]
        elif x < 0.5:
            b += [st, r.choice([7, 0xa, 0x5b]), r.randrange(0x80)]
        elif x < 0.7:
            b += [st, 0x69, 0, r.randrange(4), st, 0x69, 1]
        elif x < 0.8:
            b += [0xc0 | r.randrange(16), r.randrange(0x80)]
        else:
            # running status: the last status byte (+42h) again
            b += [r.choice([7, 0x67, 0x68, 0xa]), r.choice([0x73, r.randrange(0x80)])]
        b.append(r.randrange(4))
    if r.random() < 0.6:
        b += [0x80, r.randrange(0x80), r.randrange(0x80)]
    else:
        b += [0xc0, r.randrange(0x80), 0xff, 0xff, 0xff, 0x7f]
    return bytes(b)


for case in range(N + AIM):
    song = SONGS[case % len(SONGS)]
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    msgs = []

    def onsend(uc, addr, size, u):
        esp = uc.reg_read(UC_X86_REG_ESP)
        off, sel = struct.unpack('<II', e.read(esp + 8, 8))
        raw = e.read(emu.GDT + (sel & ~7), 8)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        msgs.append(tuple(e.read(base + off, 3)))

    e.uc.hook_add(UC_HOOK_CODE, onsend, None, SEND, SEND)
    e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.write(NAME + 0x20, song.encode() + b'\0')
    handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
    hdr = e.u32(0x18baa0 + 4 * handle)
    size = e.u32(0x1a3f4c) - 0x20
    slots = []
    for i in range(16):
        if e.u32(0x18b5bc + 4 * i):
            slots.append('%x:%x:%x:%x:%x:%x' % (i, e.u32(0x18b5bc + 4 * i), e.u32(0x18b5fc + 4 * i),
                                                e.u32(0x18b63c + 4 * i), e.u32(0x18b67c + 4 * i),
                                                e.u32(0x18b6bc + 4 * i)))
    state = 'dev=%x chan=%x song=%x size=%x notes=%x table=%x pit=%x slots=%s' % (
        e.u32(0x18c038), e.u32(0x18c03c), hdr, size, e.u32(hdr + 0xde), e.u32(hdr + 0xf8),
        e.u32(0x18b5b8), ','.join(slots) or '-')
    e.call(0xa27a0, eax=handle)
    nchan = e.read(e.u32(0x18c03c), 1)[0]

    def state_now():
        return (e.read(hdr, size) + e.read(e.u32(hdr + 0xde), e.u16(hdr + 0xe2) * 0x12)
                + e.read(e.u32(hdr + 0xf8), e.u16(hdr + 0xe6) * 5 + 1)
                + e.read(e.u32(0x18c03c), nchan * 0x24 + 1) + e.read(0x18b5b4, 0x18c))
    k = r.choice([0, 1, r.randrange(2, 400)])
    for i in range(k):
        audiodpmi.raise_irq(e, st, 8)
    del msgs[:]
    ntracks = e.u16(hdr + 0xe4)
    tracks = [e.u32(e.u32(hdr + 0xe8) + 4 * i) for i in range(ntracks)]
    # not every playing track: the last one's end stops the song (A2857,
    # by address in the port)
    playing = [i for i, t in enumerate(tracks) if e.u8(t + 0x21) & 0x80]
    keep = r.choice(playing) if playing else -1
    ends = 0
    for i, t in enumerate(tracks):
        if r.random() < 0.5 and e.u8(t + 0x21) & 0x80 and i != keep:
            ends |= 1 << i
            e.call(0xa77eb, eax=hdr, edx=t, ebx=0xFF, ecx=0x2F, stack=(0, 0, 0), budget=5_000_000)
    # a label one of the tracks has (+63h: a count byte, then 6-byte
    # entries opening with the word label), or any
    labels = []
    for t in tracks:
        q = e.u32(t + 0x63)
        if q:
            labels += [e.u16(q + 1 + 6 * j) for j in range(e.u8(q))]
    to = r.choice(labels) if labels and r.random() < 0.8 else r.choice([0, 1, 2, 0x7FFF, 0xFFFF, r.randrange(0x10000)])
    # what the songs never have: tracks without a channel record (+21h
    # bit 10h clear) or a label table (+63h 0), and a label found past a
    # table's first entry or with bit 15 set (the labels rewritten)
    mods = []
    for i, t in enumerate(tracks):
        x = r.random()
        if x < 0.15:
            e.w8(t + 0x21, e.u8(t + 0x21) & 0xEF)
            mods.append('%x:c' % i)
        elif x < 0.25:
            # no table: B1521 must not read one at 0 (made non-zero here
            # to show it)
            e.w32(t + 0x63, 0)
            e.w8(0, 2)
            mods.append('%x:z' % i)
    withtab = [i for i, t in enumerate(tracks) if e.u32(t + 0x63) and e.u8(e.u32(t + 0x63))]
    if withtab and r.random() < 0.6:
        i = r.choice(withtab)
        q = e.u32(tracks[i] + 0x63)
        if r.random() < 0.5:
            # the game's tables hold one entry: a second or third, copies
            # of the first (written over the bytes after the table)
            e.w8(q, r.choice([2, 3]))
            for jj in range(1, e.u8(q)):
                e.write(q + 1 + 6 * jj, e.read(q + 1, 6))
            mods.append('%x:n%x' % (i, e.u8(q)))
        j = r.randrange(e.u8(q))
        for jj in range(j + 1):
            v = r.randrange(0x10000) if jj < j else r.choice([to & 0xFFFF, 0x8000 | r.randrange(0x8000)])
            if jj < j and v == to & 0xFFFF:
                v ^= 1
            e.w16(q + 1 + 6 * jj, v)
            mods.append('%x:l%x:%x' % (i, jj, v))
        to = v
    if r.random() < 0.3:
        # every channel record taken at priority 0: a track the jump
        # puts back finds none to steal and is queued (A7416); a free
        # one's group of held tracks made an empty one (at 300100h)
        base = e.u32(0x18c03c)
        e.w8(0x300100, 0)
        for j in range(nchan):
            rec = base + 1 + 0x24 * j
            if not e.u8(rec + 1) & 0x80:
                e.w32(rec + 0x20, 0x300100)
            e.w8(rec + 1, e.u8(rec + 1) | 0x80)
            e.w32(rec + 0x10, 0)
        mods.append('0:f')
        # the queue's order: the tracks' priorities (+77h, signed) drawn
        # and their links (+95h) left stale
        for i, t in enumerate(tracks):
            if r.random() < 0.6:
                v = r.choice([0, 1, 5, 0x7f, 0x7fff, 0x8000, 0xfffb, 0xffff, r.randrange(0x10000)])
                e.w16(t + 0x77, v)
                mods.append('%x:p%x' % (i, v))
            if r.random() < 0.5:
                v = r.getrandbits(32)
                e.w32(t + 0x95, v)
                mods.append('%x:q%x' % (i, v))
    post = []
    if case >= N:
        # the tracks' +47h all one value (A7593's order among equals) or
        # a few equal
        if r.random() < 0.6:
            v = r.choice([0, 1, 0x40, 0xffff, r.randrange(0x10000)])
            for i, t in enumerate(tracks):
                if r.random() < 0.8:
                    e.w16(t + 0x47, v)
                    mods.append('%x:e%x' % (i, v))
        # the song's volume (+106h, 7Fh from the start): ABC2C's and
        # ABE82's 07h scale by it
        if r.random() < 0.6:
            v = r.choice([0, 1, 0x40, 0x7e, 0x80, 0xff, r.randrange(0x10000)])
            e.w16(hdr + 0x106, v)
            mods.append('0:v%x' % v)
        # the controller caches (+7Dh, one byte per controller the song
        # maps at +26h) filled: ABC2C sends what isn't FFh
        nmap = sum(1 for c in range(0x7f) if e.u8(hdr + 0x26 + c) != 0xff)
        for i, t in enumerate(tracks):
            if r.random() < 0.7:
                c = bytes(r.choice([0xff, r.randrange(0x80), r.randrange(0x100)]) for _ in range(nmap))
                e.write(e.u32(t + 0x7d), c)
                mods.append('%x:k%s' % (i, c.hex()))
    to = to - 0x10000 if to & 0x8000 else to
    ret = e.call(0xb1437, eax=hdr, edx=to & 0xFFFFFFFF, budget=50_000_000)
    jump = digest(msgs)
    after_jump = fnv(state_now() + e.read(0x18ba98, 4))
    del msgs[:]
    if case >= N:
        # after the jump: streams for some of the active tracks (at
        # 300200h + 80h * track, the delta run out), and the song paused
        # (+20h bit 20h)
        for i, t in enumerate(tracks):
            if e.u8(t + 0x21) & 0x80 and r.random() < 0.6:
                b = stream()
                a = 0x300200 + 0x80 * i
                e.write(a, b)
                e.w32(t + 0x5b, a)
                e.w32(t + 0x53, 0)
                post.append('%x:x%s' % (i, b.hex()))
        if r.random() < 0.25:
            e.w8(hdr + 0x20, e.u8(hdr + 0x20) | 0x20)
            post.append('0:s')
    for i in range(500):
        audiodpmi.raise_irq(e, st, 8)
    print('%s | %d %d | %x | %x | %s | %x | %s | %08x | %s | %08x | %s | %s' % (
        song, case, k, ends, to & 0xFFFFFFFF, state, ret, jump, after_jump, digest(msgs), fnv(state_now()),
        ' '.join(mods) or '-', ' '.join(post) or '-'),
        flush=True)
    e.close()
