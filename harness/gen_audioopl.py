"""Reference OPL3 register streams of the original music player, for the
port of HMI's SOS sequencer and its OPL3 MIDI driver (no Rust consumer
yet: this file is the target that port is checked against).

Per song: a fresh boot; sosez.c's init 11016 with no digital device and
the MIDI device A009h (OPL3), which loads HMIMDRV.386's OPL3 driver and
MELODIC.BNK/DRUM.BNK through harness/audiodpmi.py's descriptor services;
the master volume (A1D3C 7Fh); MIDI.BSA opened; the song loaded (11870)
and started (A27A0); then the timer interrupt (IRQ0 = int 8, the vector
SOS sets through int 21h 25h) raised `ticks` times. Every OUT is captured
(unicorn's instruction hook): the OPL ports 388h-38Bh, the PIT and PIC.

Line: song | init result, song handle | total OUTs, OPL writes, the PIT
writes | the first 48 OPL writes (port-388h value pairs) | fnv of the OPL
stream per 500 ticks"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT  # noqa: E402

ticks = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FM_DNGN3.HMI', 'FDAY___D.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI',
         'FMOVER_S.HMI', 'FSNEAK2.HMI', 'FGOOD.HMI', 'FBAD.HMI', 'FM_SQR_2.HMI', '11FM.HMI', 'FCURSE.HMI',
         'FPALAC.HMI', 'FM_NITE3.HMI', '23FM.HMI', '17FM.HMI', '06FM.HMI', 'D7FM.HMI', '30FM.HMI',
         # General MIDI arrangements on the FM driver (the quest-song table swap plays these on FM)
         'D1.HMI', 'DUNGEON.HMI', 'SUNNYDAY.HMI', 'TAVERN.HMI']
NAME = 0x300000

for song in SONGS:
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    outs = []
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: outs.append((p, v & 0xFF)), None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    init = e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.write(NAME + 0x20, song.encode() + b'\0')
    handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
    e.call(0xa27a0, eax=handle)
    marks = [len(outs)]
    for i in range(ticks):
        audiodpmi.raise_irq(e, st, 8)
        if (i + 1) % 500 == 0:
            marks.append(len(outs))
    opl = [(p, v) for p, v in outs if 0x388 <= p <= 0x38B]
    pit = [v for p, v in outs if p in (0x40, 0x43)]
    blocks = []
    for a, b in zip(marks, marks[1:]):
        seg = [(p, v) for p, v in outs[a:b] if 0x388 <= p <= 0x38B]
        blocks.append('%x:%08x' % (len(seg), fnv(b''.join(struct.pack('<HB', p, v) for p, v in seg))))
    print('%s | %x %x | %x %x %s | %s | %s' % (
        song, init, handle, len(outs), len(opl), ''.join('%02x' % v for v in pit),
        ' '.join('%x.%02x' % (p - 0x388, v) for p, v in opl[:48]), ' '.join(blocks)))
    e.close()
