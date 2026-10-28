"""sound.c's start-up 68A1D and shut-down 68B1B under the original, for
src/soundinit.rs (tests/soundinit.rs): HMISET.CFG read (1149A), sosez's
init 11016 (the MIDI driver HMIMDRV.386 and both banks loaded through
harness/audiodpmi.py's descriptor services), the master volume, MIDI.BSA,
the channels, the game's 140 Hz timer slot (69B0E: CDDA8 counting
[1A3F40]); then a song played through SOS's timer at the rate the PIT
now runs (the fastest slot, 140 Hz: a song's 120 Hz tick no longer one
per interrupt), and 68B1B.

The digital device can't be run here (HMIDRV.386 probes a Sound Blaster
at its port: no hardware), so the planted HMISET.CFG gives [DIGITAL]
DeviceID -1 in every case; the MIDI device varies: A009h (OPL3), A002h
(OPL2), -1 (none: 11016 loads no driver and returns 0), a missing [MIDI]
section or no file (1149A: 0, so 68A1D gives 0).

Per case: a fresh boot; disk.c's tables holding MIDI.BSA (the roots
c:\\dagger\\arena2\\ and d:\\..., as gen_archive); HMISET.CFG; 68A1D; if it gave 1, the song `SONG`
loaded (11870 by name) and started (A27A0), `ticks` timer interrupts
(int 8, the vector SOS set); 68B1B.

Line: case midi-id song | 68A1D's result | after it: the sound words
(1A3F5D, 1A3F5E, 1A3F3C, 18DC3C, 18DC64, 18DC7C, 18DD54, 18DD5C, the
MIDI device slot 18C038) and the timer arrays 18B5B4..18B740 (fnv) | OPL
writes per 500 interrupts (count:fnv) | [1A3F40] after them | after
68B1B: the sound words and the timer arrays (fnv), then DGROUP's (the
start-up stack's residue zeroed; after 68A1D too) | the by-address calls
(BYADDR: outermost only, ADDR:EAX; 9F9A7's ADDR:EAX:EDX:EBX) during 68A1D | during 68B1B"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import (UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_EAX, UC_X86_REG_EBX,  # noqa: E402
                               UC_X86_REG_EDX, UC_X86_REG_ESP)

NAME = 0x300000
FILES_AREA, DIRS_AREA = 0x360000, 0x368000
SONGS = ['FM_DNGN1.HMI', 'D1FM.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI', 'FM_NITE3.HMI', 'FCURSE.HMI',
         'TAVERN.HMI', '11FM.HMI']
# the routines soundinit.rs reaches by address, logged (address and EAX)
# when called from the ported code (its callers' ranges below), not from
# inside a driver
BYADDR = [0x9e8ff, 0x9e9c2, 0x9ec82, 0x9f4de, 0x9fee5, 0x9f9a7, 0x9f253, 0x9ec0a, 0x9e95b, 0xa3c53, 0xa3c99,
          0xa3dac, 0xa3d54, 0xa3d80, 0x994f0, 0x9957d]
PORTED = [(0x68a1d, 0x68ba8), (0x69b0e, 0x69b7f), (0x697e3, 0x6987b), (0x11016, 0x1149a), (0x1198a, 0x11a6b),
          (0x9e1a1, 0x9e4af), (0x9e61a, 0x9e818)]


def calls(e):
    log = []

    def hit(uc, a, size, _):
        ret = struct.unpack('<I', e.read(uc.reg_read(UC_X86_REG_ESP), 4))[0]
        if any(lo <= ret < hi for lo, hi in PORTED):
            log.append('%x:%x' % (a, uc.reg_read(UC_X86_REG_EAX)))
            if a == 0x9f9a7:
                # a driver's unload: its two flags too (EDX, EBX)
                log[-1] += ':%x:%x' % (uc.reg_read(UC_X86_REG_EDX), uc.reg_read(UC_X86_REG_EBX))
    for a in BYADDR:
        e.uc.hook_add(UC_HOOK_CODE, hit, begin=a, end=a)
    return log


# zeroed before DGROUP's digest: the start-up stack's residue, and what the
# drivers' own loading (by address in the port) writes - the checker's
# note of its allocations, the driver file's mode, SOS's driver system
# (HMIMDRV.386's name, its function tables, the device records, the
# selectors DPMI gives it): the timer
# arrays inside that range are compared on their own
MASKED = [(0x188a98, 0x188aa8), (0x1893e0, 0x189410), (0x18d14c, 0x18d150), (0x18dd70, 0x18dd78), (0x18b400, 0x18b5b4), (0x18b740, 0x18c200),
          (0x1b53d8, 0x1b5520)]


def dgroup(e):
    """DGROUP with MASKED zeroed."""
    b = bytearray(e.read(0x170000, 0x46000))
    for lo, hi in MASKED:
        b[lo - 0x170000:hi - 0x170000] = bytes(hi - lo)
    return bytes(b)


WORDS = [(0x1a3f5d, 1), (0x1a3f5e, 1), (0x1a3f3c, 4), (0x18dc3c, 4), (0x18dc64, 4), (0x18dc7c, 4),
         (0x18dd54, 4), (0x18dd5c, 4), (0x18c038, 4), (0x18b418, 1), (0x18b41c, 1), (0x18dd48, 4), (0x18dd44, 4)]


def words(e):
    """WORDS (with 9E1A1's two flags and the banks' pointers, inside the
    masked ranges or not in DGROUP's digest after 68B1B), the timer
    arrays, then archive.c's tables (DIRS..NAMES: 68B1B's close of
    MIDI.BSA)."""
    return ' '.join(e.read(a, n)[::-1].hex() for a, n in WORDS) + ' %08x %08x' % (
        fnv(e.read(0x18b5b4, 0x18c)), fnv(e.read(0x1962b4, 0xa0)))


def disk(e):
    """disk.c's tables as game start leaves them for MIDI.BSA: the roots
    (Z.CFG's path, pathcd) and MIDI.BSA among the root files (6D491), so
    68A1D's 12E04 finds it (set up as gen_archive does)."""
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.write(FILES_AREA, bytes(0x8000))
    e.write(DIRS_AREA, bytes(0x1000))
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    e.write(NAME, b'MIDI.BSA\0')
    e.call(0x6D491, eax=NAME)


def cfg(midi, sections=True, digital='-1'):
    s = '\r\n[DIGITAL]\r\nDeviceName  = None\r\nDeviceIRQ   = 7\r\nDeviceDMA   = 1\r\n' \
        'DevicePort  = 0x220\r\nDeviceID    = %s\r\n\r\n' % digital
    if sections:
        s += '[MIDI]\r\nDeviceName  = FM\r\nDevicePort  = 0x388\r\nDeviceID    = %s\r\n' % midi
    return s.encode()


ticks = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
CASES = [('0xa009', s) for s in SONGS] + [('0xa002', SONGS[0]), ('0xa002', SONGS[3]), ('-1', SONGS[0]),
                                           ('nomidi', SONGS[0]), ('nofile', SONGS[0])]
# 11016's failures, with a file missing: the MIDI driver HMIMDRV.386 (9EC82
# fails: 2), MELODIC.BNK (3), DRUM.BNK (4), or a digital device E016h
# whose driver HMIDRV.386 is missing (9F4DE fails: 1); 68A1D gives 0
FAIL = {'nodrv': ['HMIMDRV.386'], 'nomel': ['MELODIC.BNK'], 'nodrum': ['DRUM.BNK'], 'digdrv': ['HMIDRV.386']}
CASES += [('0xa009/' + f, SONGS[0]) for f in FAIL] + [('-1/digdrv', SONGS[0]), ('0xa002/nodrum', SONGS[0])]
for n, (midi, song) in enumerate(CASES):
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    outs = []
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: outs.append((p, v & 0xFF)), None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    if midi == 'nofile':
        d.deleted.add(d.key('HMISET.CFG'))
    else:
        dev, _, fail = midi.partition('/')
        for f in FAIL.get(fail, []):
            d.deleted.add(d.key(f))
        d.files[d.key('HMISET.CFG')] = bytearray(cfg(dev, dev != 'nomidi', '0xe016' if fail == 'digdrv' else '-1'))
    disk(e)
    log = calls(e)
    res = e.call(0x68a1d, budget=500_000_000)
    after = words(e) + ' %08x' % fnv(dgroup(e))
    start_log = ' '.join(log) or '-'
    del log[:]
    blocks, count = '-', '-'
    if res == 1 and e.u32(0x18dd54) != 0xFFFFFFFF:
        e.write(NAME, song.encode() + b'\0')
        handle = e.call(0x11870, stack=(NAME,), budget=50_000_000)
        e.call(0xa27a0, eax=handle)
        marks = [len(outs)]
        for i in range(ticks):
            audiodpmi.raise_irq(e, st, 8)
            if (i + 1) % 500 == 0:
                marks.append(len(outs))
        bl = []
        for a, b in zip(marks, marks[1:]):
            seg = [(p, v) for p, v in outs[a:b] if 0x388 <= p <= 0x38B]
            bl.append('%x:%08x' % (len(seg), fnv(b''.join(struct.pack('<HB', p, v) for p, v in seg))))
        blocks = ' '.join(bl)
        count = '%x' % e.u32(0x1a3f40)
    del log[:]
    e.call(0x68b1b, budget=200_000_000)
    print('%d %s %s | %x | %s | %s | %s | %s %08x | %s | %s' % (
        n, midi, song, res, after, blocks, count, words(e), fnv(dgroup(e)), start_log, ' '.join(log) or '-'))
    e.close()
