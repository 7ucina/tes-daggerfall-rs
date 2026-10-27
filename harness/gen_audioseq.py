"""The MIDI messages HMI's SOS sequencer sends the OPL3 driver, per song:
the target for a port of the sequencer, separate from the driver's
(src/opl3drv.rs, checked by gen_audiodrv; gen_audioopl checks the two
together as OPL writes).

Same run as gen_audioopl (a fresh boot per song; sosez.c's init 11016
with MIDI device A009h; master volume 7Fh; MIDI.BSA; the song loaded by
11870 and started by A27A0; IRQ0 raised `ticks` times - for the songs
in JUMPS more, past their first song-level jump (B1437 from A77EB's FEh
15h, B1521 each track to its label: every song loops through one;
harness/probe_sysex.py gives when)), with a code hook
at the driver's message entry (selector 30h, 1001000h + 68Bh) reading
each message's three bytes through its far pointer.

Line: song | init result, song handle | count and fnv of the messages
sent before the first tick (sosez's controller resets) | per 500 ticks:
count and fnv of that block's messages, each as (tick within the song,
u16 LE) + 3 bytes | the start state a port builds from (addresses and
the timer's slots, read after the load and before the start) | fnv of
the state after the start (the song, its note list and channel table,
the device's channel records, the timer's arrays 18B5B4..18B740) | the
same after the last tick, with the device entry's flags and id
(18C035..18C03C) | fnv of every message's length (the driver's third
stack argument, a byte each), resets included.
Digests only: the messages are the song's notes.

AUDIOSEQ_DUMP=SONG prints that song's messages to stderr."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_ESP  # noqa: E402

ticks = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
# each song's first song-level jump (harness/probe_sysex.py's tick): run
# on to the 500 after it and a block more
JUMPS = {
    'D1FM.HMI': 27000, 'FM_DNGN1.HMI': 7500, 'FM_DNGN3.HMI': 15000, 'FDAY___D.HMI': 15500,
    'FM_SUNNY.HMI': 6500, 'FM_RAIN.HMI': 10000, 'FMOVER_S.HMI': 10500, 'FSNEAK2.HMI': 16000,
    'FGOOD.HMI': 11500, 'FBAD.HMI': 11500, 'FM_SQR_2.HMI': 5000, '11FM.HMI': 14500, 'FCURSE.HMI': 13500,
    'FPALAC.HMI': 12000, 'FM_NITE3.HMI': 15500, '23FM.HMI': 8500, '17FM.HMI': 8500, '06FM.HMI': 9500,
    'D7FM.HMI': 24500, '30FM.HMI': 13000, 'D1.HMI': 27000, 'DUNGEON.HMI': 26500, 'SUNNYDAY.HMI': 6500,
    'TAVERN.HMI': 4500}
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FM_DNGN3.HMI', 'FDAY___D.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI',
         'FMOVER_S.HMI', 'FSNEAK2.HMI', 'FGOOD.HMI', 'FBAD.HMI', 'FM_SQR_2.HMI', '11FM.HMI', 'FCURSE.HMI',
         'FPALAC.HMI', 'FM_NITE3.HMI', '23FM.HMI', '17FM.HMI', '06FM.HMI', 'D7FM.HMI', '30FM.HMI',
         'D1.HMI', 'DUNGEON.HMI', 'SUNNYDAY.HMI', 'TAVERN.HMI']
NAME = 0x300000
SEND = 0x1001000 + 0x68B


def digest(msgs):
    return '%x:%08x' % (len(msgs), fnv(b''.join(struct.pack('<H3B', t & 0xFFFF, *m) for t, m in msgs)))


for song in SONGS:
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    msgs = []
    lens = []
    tick = [0]

    def onsend(uc, addr, size, u):
        esp = uc.reg_read(UC_X86_REG_ESP)
        off, sel = struct.unpack('<II', e.read(esp + 8, 8))
        raw = e.read(emu.GDT + (sel & ~7), 8)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        msgs.append((tick[0], tuple(e.read(base + off, 3))))
        lens.append(e.u32(esp + 16) & 0xFF)

    e.uc.hook_add(UC_HOOK_CODE, onsend, None, SEND, SEND)
    init = e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.write(NAME + 0x20, song.encode() + b'\0')
    handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
    # the state a port starts from, read before the start: where the song,
    # its note list (A021C's first allocation) and A7658's channel table
    # (the second) were put, the device and its channel records, and the
    # timer's slots (callback, rate, step, accumulator, song)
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
    loaded = fnv(state_now())
    before = list(msgs)
    blocks = []
    for i in range(max(ticks, JUMPS.get(song, 0))):
        tick[0] = i
        n = len(msgs)
        audiodpmi.raise_irq(e, st, 8)
        if i % 500 == 0:
            start = n
        if (i + 1) % 500 == 0:
            blocks.append(digest(msgs[start:]))
    if os.environ.get('AUDIOSEQ_DUMP') == song:
        for t, m in msgs:
            print('msg %d %02x %02x %02x' % (t, *m), file=sys.stderr)
    after = fnv(state_now() + e.read(0x18c035, 7))
    print('%s | %x %x | %s | %s | %s | %08x | %08x | %08x' % (song, init, handle, digest(before), ' '.join(blocks),
                                                          state, loaded, after, fnv(bytes(lens))))
    e.close()
