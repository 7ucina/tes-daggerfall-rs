"""HMI's OPL3 MIDI driver (HMIMDRV.386, ID A009h) on synthetic MIDI
messages, for src/opl3drv.rs.

One boot: sosez.c's init 11016 (no digital device, MIDI device A009h)
loads the driver into DPMI memory at 1001000h, runs its init (OPL writes),
sends the controller resets (7Bh, 07h, 79h on every channel but 9) and
hands it MELODIC.BNK and DRUM.BNK (harness/audiodpmi.py's descriptor
services). Every OPL port write (388h-38Bh) is captured.

Then each case starts from that state (the driver's memory and both banks
restored) and sends its messages through the driver's message entry
(selector 30h, offset 68Bh: a far call with the message's far pointer on
the stack, as SOS does).

Messages are drawn from the case's seed, never from game data: status
nibbles 8..F on channels 0..15 (9 = drums), notes 12..127 (below 12 a
pitch bend runs 1B5F's octave loop on a wrapped count - ~357M rounds; see
src/opl3drv.rs), controllers 07h/0Ah/40h/66h/79h/7Bh and others, programs
below the melodic bank's count, pitch bends.

Line 0 (`init`): count and fnv of the OPL writes made by the init above.
Case line: n seed | the messages (6 hex digits each) | count and fnv of
the case's OPL writes (port offset 0-3 and value per write)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_CS, UC_X86_REG_EFLAGS  # noqa: E402

seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
cases = int(sys.argv[4]) if len(sys.argv) > 4 else 1000
DRV = 0x1001000
SEL = 0x30
MSG = 0x300000
KEEP = (0x1000000, 0x1010000)   # the driver and both banks

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
st = audiodpmi.install(e, d)
outs = []


def onout(uc, p, s, v, u):
    if 0x388 <= p <= 0x38B:
        outs.append((p - 0x388, v & 0xFF))


e.uc.hook_add(UC_HOOK_INSN, onout, None, 1, 0, UC_X86_INS_OUT)
e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
init = e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
assert init == 0, init


def digest(ws):
    return '%x %08x' % (len(ws), fnv(b''.join(struct.pack('<BB', p, v) for p, v in ws)))


print('init | %s' % digest(outs))
mel = struct.unpack('<h', e.read(0x1005038 + 8, 2))[0]   # the melodic bank's count (+8)
snap = e.read(KEEP[0], KEEP[1] - KEEP[0])


def send(msg):
    e.write(MSG, bytes(msg))
    esp = emu.STACK_TOP - 16
    e.w32(esp, emu.RET_MAGIC)
    e.w32(esp + 4, emu.SEL_CODE)
    e.w32(esp + 8, MSG)
    e.w32(esp + 12, 0x10)
    e.set_reg('esp', esp)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x2)
    e.uc.reg_write(UC_X86_REG_CS, SEL)
    e.uc.emu_start(0x68B, emu.RET_MAGIC, count=5_000_000)
    e.uc.reg_write(UC_X86_REG_CS, emu.SEL_CODE)


CTLS = [0x07, 0x0A, 0x40, 0x66, 0x79, 0x7B, 0x01, 0x5B, 0x00, 0x7F]


def message(r, held):
    kind = r.choice('99998888bbbbcceeadf')
    ch = r.choice([r.randrange(16), r.randrange(16), 9, r.randrange(3)])
    if kind == '9':
        note = r.randrange(12, 128)
        vel = r.choice([0, r.randrange(1, 128), 127, 64])
        if vel:
            held.append((ch, note))
        return [0x90 | ch, note, vel]
    if kind == '8':
        if held and r.random() < 0.8:
            ch, note = held.pop(r.randrange(len(held)))
        else:
            note = r.randrange(12, 128)
        return [0x80 | ch, note, r.randrange(128)]
    if kind == 'b':
        ctl = r.choice(CTLS)
        val = r.choice([0, 127, 64, 63, 0x40, r.randrange(128), r.randrange(128)])
        if ctl == 0x66:
            val = r.randrange(0, 13)
        return [0xB0 | ch, ctl, val]
    if kind == 'c':
        return [0xC0 | ch, r.randrange(mel), 0]
    if kind == 'e':
        return [0xE0 | ch, r.randrange(128), r.choice([0, 0x40, 0x7F, 0x3F, r.randrange(128)])]
    return [int(kind, 16) << 4 | ch, r.randrange(128), r.randrange(128)]


def run(n, seed, msgs):
    e.write(KEEP[0], snap)
    del outs[:]
    for m in msgs:
        send(m)
    print('%d %x | %s | %s' % (n, seed, ' '.join('%02x%02x%02x' % tuple(m) for m in msgs), digest(outs)))
    if os.environ.get('AUDIODRV_DUMP'):
        sys.stderr.write('%d %s\n' % (n, ' '.join('%x.%02x' % w for w in outs)))


for n in range(cases):
    seed = seed0 * 1000003 + n
    r = random.Random(seed)
    held = []
    run(n, seed, [message(r, held) for _ in range(r.choice([4, 16, 32, 64]))])

# Aim block 1, its own stream (the cases above stay byte-identical):
# edges random messages rarely reach.
r = random.Random(seed0 * 1000 + 1)
img = e.read(DRV, 0x3861)


def d32(o):
    o &= 0xFFFFFFFF
    return struct.unpack('<I', img[o:o + 4])[0] if o + 4 <= len(img) else None


def semi(n):
    return d32(0x3614 + 4 * (n & 0xFFFFFFFF))


# notes and bend ranges whose 1B5F difference lands on its 2CFh limit
edges = {'down': [], 'up': []}
for note in range(12, 128):
    nt = note - 12
    f = semi(nt)
    for rng in range(128):
        lo, hi = semi(nt - rng), semi(nt + rng)
        if lo is not None and 0x2CE <= (f - lo) & 0xFFFFFFFF <= 0x2D1:
            edges['down'].append((note, rng))
        if hi is not None and 0x2CE <= (hi - f) & 0xFFFFFFFF <= 0x2D1:
            edges['up'].append((note, rng))
aims = []
for k in range(40):
    # every voice on a bending channel, then notes on channels 9..15:
    # 2033 falls through to the channel less 9
    ch = r.choice([9, 9, 10, 15, r.randrange(9, 16)])
    m = [[0xE0 | c, 0, r.randrange(128)] for c in range(9)]
    m += [[0x90 | c, r.randrange(12, 128), r.randrange(1, 128)] for c in range(9)]
    m += [[0x90 | ch, r.randrange(12, 128), r.randrange(1, 128)], [0x90 | ch, r.randrange(12, 128), 0]]
    aims.append(m)
for k in range(30):
    # sustain held past the 20h-entry list (31, 32, 33 note-offs)
    ch = r.choice([0, 3, 9, 15, r.randrange(16)])
    m = [[0xB0 | ch, 0x40, 0x7F]]
    for i in range(r.choice([30, 31, 32, 33, 34])):
        m += [[0x90 | ch, 12 + i, 0x50], [0x80 | ch, 12 + i, i]]
    m += [[0xB0 | ch, 0x40, 0]]
    aims.append(m)
for k in range(40):
    # 79h's per-voice velocity at channel index, then a volume change
    v = r.randrange(9)
    m = [[0x90 | c, r.randrange(12, 128), r.randrange(1, 128)] for c in range(v + 1)]
    m += [[0xB0 | v, 0x79, 0], [0xB0 | v, 0x07, r.randrange(128)], [0xB0 | v, 0x0A, r.randrange(128)]]
    aims.append(m)
for side in ('down', 'up'):
    for note, rng in r.sample(edges[side], min(40, len(edges[side]))):
        bend = r.randrange(0x40) if side == 'down' else r.randrange(0x40, 0x80)
        aims.append([[0xB0, 0x66, rng], [0x90, note, 0x60], [0xE0, 0, bend]])
for k, msgs in enumerate(aims):
    run(cases + k, seed0 * 1000 + 1, msgs)

# Aim block 2, its own stream: the sustain list's 20h limit seen - a
# sounding note's note-off arrives with 30..33 entries already held, then
# a volume change writes the levels of the voices still sounding.
r = random.Random(seed0 * 1000 + 2)
base = cases + len(aims)
for k in range(40):
    ch = r.choice([0, 2, 8, 15, r.randrange(16)])
    notes = r.sample(range(40, 100), 9)
    m = [[0xB0 | ch, 0x40, 0x7F]] + [[0x90 | ch, n, 0x60] for n in notes]
    m += [[0x80 | ch, 20, 0]] * r.choice([30, 31, 32, 33])
    m += [[0x80 | ch, r.choice(notes), 0], [0xB0 | ch, 0x07, r.randrange(1, 128)], [0xB0 | ch, 0x40, 0]]
    run(base + k, seed0 * 1000 + 2, m)
e.close()
