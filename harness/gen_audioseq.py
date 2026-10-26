"""The MIDI messages HMI's SOS sequencer sends the OPL3 driver, per song:
the target for a port of the sequencer, separate from the driver's
(src/opl3drv.rs, checked by gen_audiodrv; gen_audioopl checks the two
together as OPL writes).

Same run as gen_audioopl (a fresh boot per song; sosez.c's init 11016
with MIDI device A009h; master volume 7Fh; MIDI.BSA; the song loaded by
11870 and started by A27A0; IRQ0 raised `ticks` times), with a code hook
at the driver's message entry (selector 30h, 1001000h + 68Bh) reading
each message's three bytes through its far pointer.

Line: song | count and fnv of the messages sent before the first tick
(sosez's controller resets) | per 500 ticks: count and fnv of that
block's messages, each as (tick within the song, u16 LE) + 3 bytes.
Digests only: the messages are the song's notes."""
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
    tick = [0]

    def onsend(uc, addr, size, u):
        esp = uc.reg_read(UC_X86_REG_ESP)
        off, sel = struct.unpack('<II', e.read(esp + 8, 8))
        raw = e.read(emu.GDT + (sel & ~7), 8)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        msgs.append((tick[0], tuple(e.read(base + off, 3))))

    e.uc.hook_add(UC_HOOK_CODE, onsend, None, SEND, SEND)
    init = e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.write(NAME + 0x20, song.encode() + b'\0')
    handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
    e.call(0xa27a0, eax=handle)
    before = list(msgs)
    blocks = []
    for i in range(ticks):
        tick[0] = i
        n = len(msgs)
        audiodpmi.raise_irq(e, st, 8)
        if i % 500 == 0:
            start = n
        if (i + 1) % 500 == 0:
            blocks.append(digest(msgs[start:]))
    print('%s | %x %x | %s | %s' % (song, init, handle, digest(before), ' '.join(blocks)))
    e.close()
