"""SOS's sysex arm under the original, for src/sos.rs's event (A77EB's
F0h, A80D1: the buffer's length, A6CB3 for the data selector, A609F to
the driver; tests/sysex.rs), in cases the game's songs don't reach: none
of MIDI.BSA's songs carries a sysex event (harness/probe_sysex.py), so
one is put into a playing track's stream.

Per case: gen_audioseq's set-up (a fresh boot, sosez's init with the
OPL3 device A009h, MIDI.BSA, the song loaded by 11870 and started by
A27A0), `k` timer interrupts, then one playing track's stream pointer
(+5Bh) moved to a buffer at SCRATCH holding a sysex event (F0h, a dword
length, the bytes), sometimes a second one under running status (a
delta, then no status byte: A77EB's `has` 0), then a delta and the
track's own stream from where it was (its running status byte written
first when the next event leaves it out), copied; the track's delta
(+53h) set to `wait`; then 300 more interrupts.

Line: song | case k | track index | wait | the bytes put before the copy
(hex, a run of 64 or more of one byte as +COUNT*BYTE+; a length can pass
64K, its payload then three bytes and one repeated) | the start state as gen_audioseq records it | the messages of the
300 interrupts (count:fnv of their three bytes) | fnv of their lengths
(the driver's third argument, a byte each) | the state after (fnv: the
song, its note list, channel table, the channel records, the timer's
arrays) | how many times the original took the F0h arm (A80D1)."""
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
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI', 'FGOOD.HMI', 'FM_SQR_2.HMI', 'TAVERN.HMI',
         'DUNGEON.HMI']
NAME = 0x300000
SCRATCH = 0x320000
COPY = 0x8000
SEND = 0x1001000 + 0x68B
SYSEX = 0xA80D1     # A77EB's F0h arm


def varlen(n):
    out = [n & 0x7F]
    n >>= 7
    while n:
        out.insert(0, 0x80 | (n & 0x7F))
        n >>= 7
    return bytes(out)


def sysex(n):
    if n < 0x10000:
        return struct.pack('<I', n) + bytes(r.randrange(256) for _ in range(n))
    # past 64K (the length's high word in use): three bytes, then one byte
    # repeated
    return struct.pack('<I', n) + bytes(r.randrange(256) for _ in range(3)) + bytes([r.randrange(256)]) * (n - 3)


def packed(b):
    """Hex, a run of 64 or more of one byte written COUNT*BYTE between '+'s."""
    out, i = [], 0
    while i < len(b):
        j = i
        while j < len(b) and b[j] == b[i]:
            j += 1
        out.append('+%x*%02x+' % (j - i, b[i]) if j - i >= 64 else b[i:j].hex())
        i = j
    return ''.join(out).replace('++', '+').strip('+')


for case in range(N):
    song = SONGS[case % len(SONGS)]
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    msgs = []
    lens = []

    def onsend(uc, addr, size, u):
        esp = uc.reg_read(UC_X86_REG_ESP)
        off, sel = struct.unpack('<II', e.read(esp + 8, 8))
        raw = e.read(emu.GDT + (sel & ~7), 8)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        msgs.append(tuple(e.read(base + off, 3)))
        lens.append(e.u32(esp + 16) & 0xFF)

    e.uc.hook_add(UC_HOOK_CODE, onsend, None, SEND, SEND)
    arms = [0]
    e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: arms.__setitem__(0, arms[0] + 1), None, SYSEX, SYSEX)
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
    assert e.read(SCRATCH, COPY + 0x10400) == bytes(COPY + 0x10400), 'scratch in use'
    ntracks = e.u16(hdr + 0xe4)
    tracks = [e.u32(e.u32(hdr + 0xe8) + 4 * i) for i in range(ntracks)]
    playing = [i for i, t in enumerate(tracks) if e.u8(t + 0x21) & 0x80]
    if not playing:
        playing = list(range(ntracks))
    ti = r.choice(playing)
    t = tracks[ti]
    old = e.u32(t + 0x5b)

    def length():
        return r.choice([0, 1, 2, 3, 4, 7, r.randrange(8, 0x80), r.randrange(0x80, 0x200),
                         0x10000 + r.randrange(0x100)])

    pre = b'\xf0' + sysex(length())
    if r.random() < 0.4:
        # a second under running status: its length's low byte below 80h
        n = length() & 0x7F
        pre += varlen(r.choice([0, 1, r.randrange(2, 300)])) + sysex(n)
    pre += varlen(r.choice([0, 1, r.randrange(2, 200), r.randrange(0x80, 0x4000)]))
    if e.u8(old) < 0x80:
        pre += bytes([e.u8(t + 0x42)])
    wait = r.choice([0, 0, 1, r.randrange(2, 50)])
    e.write(SCRATCH, pre + e.read(old, COPY))
    e.w32(t + 0x5b, SCRATCH)
    e.w32(t + 0x53, wait)
    del msgs[:]
    del lens[:]
    arms[0] = 0
    for i in range(300):
        audiodpmi.raise_irq(e, st, 8)
    print('%s | %d %d | %x | %x | %s | %s | %x:%08x | %08x | %08x | %d' % (
        song, case, k, ti, wait, packed(pre), state, len(msgs), fnv(b''.join(bytes(m) for m in msgs)),
        fnv(bytes(lens)), fnv(state_now()), arms[0]),
        flush=True)
    e.close()
