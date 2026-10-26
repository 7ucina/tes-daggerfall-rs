"""init.c's controls (4F07D..4F19C in main's start-up 4ED36): the default
bindings copied, then CONTROLS.DAT (or the file [1788E4] names) read into
the settings and the bindings, or XnGine's mouse sensitivities fetched
(controls.rs).

Each case: a booted session restored; the settings block 195E7A (5Ch
bytes, bindings included) and XnGine's 152A00 (34h bytes) filled with
fill(seed); the data paths set (hard disk and CD both
c:\\dagger\\arena2\\, empty disk tables, so a name resolves under the CD
path); the name pointer left at "controls.dat" or pointed at another name
(one with a directory part); and a controls file planted (fill(seed+1),
some size) or not. The slice runs in a frame of its own. XnGine's CE8A0
(get: writes the two bytes at EAX, EDX) and CE88D (set: EAX, EDX) are
stubbed and logged.

Line: case seed | name size (-1: no file) file-sens-x file-sens-y (bytes
2, 3 of a file over 3 bytes) get-x get-y | calls | digests of DGROUP and
the heap arena | result"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

START, END = 0x4F07D, 0x4F19C
FRAME = emu.STACK_TOP - 0x400
NAMEBUF = 0x3F0000
FILES_AREA, DIRS_AREA = 0x360000, 0x368000
PATH = b'c:\\dagger\\arena2\\\0'
NAMES = {'default': None, 'keys': b'keys.cfg\0', 'subdir': b'sub\\ctl.dat\0'}
REAL = b'betaplyr.dat\0'

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
calls = []
answer = [0, 0]


def get(m):
    calls.append('G %x %x' % (m.reg('eax'), m.reg('edx')))
    m.w8(m.reg('eax'), answer[0])
    m.w8(m.reg('edx'), answer[1])


def set_(m):
    calls.append('S %x %x' % (m.reg('eax'), m.reg('edx')))


e.stub(0xCE8A0, get)
e.stub(0xCE88D, set_)


def run():
    from unicorn import UcError
    from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP
    for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=FRAME, esp=FRAME - 0x200).items():
        e.set_reg(x, v)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
    e.fault = None
    e.exited = None
    try:
        e.uc.emu_start(START, END, count=5_000_000)
    except UcError as x:
        raise emu.Fault(e.fault or str(x))
    if e.exited is not None:
        raise emu.GameExit(e.exited)
    if e.uc.reg_read(UC_X86_REG_EIP) != END:
        raise emu.Hang('budget')


SENS = [0, 1, 5, 6, 7, 0x2A, 0x2B, 0x80, 0xFF]


def case(n, r, real=False):
    snap.restore()
    calls.clear()
    seed = r.getrandbits(32)
    name = 'real' if real else r.choice(list(NAMES))
    size = -1 if real else r.choice([-1, -1, 0, 1, 5, 0x36, 0x37, 0x40, 0x5B, 0x5C, 0x5C, 0x5C, 0x80])
    answer[:] = [r.choice(SENS), r.choice(SENS)]
    e.write(0x195E7A, fill(seed, 0x5C))
    e.write(0x152A00, fill(seed + 2, 0x34))
    for at in (0x1917E4, 0x191834):
        e.write(at, PATH)
    for at, v in ((0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA), (0x1A49F8, DIRS_AREA), (0x1A49FC, DIRS_AREA),
                  (0x1A4A08, 0)):
        e.w32(at, v)
    e.write(FILES_AREA, b'\0' * 8)
    e.write(DIRS_AREA, b'\0' * 8)
    fname = 'controls.dat'
    given = REAL if real else NAMES[name]
    if given is not None:
        e.write(NAMEBUF, given)
        e.w32(0x1788E4, NAMEBUF)
        fname = given[:-1].decode()
    sens = (r.choice(SENS), r.choice(SENS))
    if size >= 0:
        body = bytearray(fill(seed + 1, size))
        if size > 3:
            body[2], body[3] = sens
        d.files[d.key('c:\\dagger\\arena2\\' + fname)] = body
    try:
        run()
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    if os.environ.get('CONTROLS_DUMP') == str(n):
        open(os.environ['CONTROLS_DUMP_TO'], 'wb').write(e.read(0x170000, 0x1B6000 - 0x170000))
    dg = '%08x %08x %08x' % (fnv(e.read(0x170000, 0x1B4000 - 0x170000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
                             fnv(e.read(0x152A00, 0x34)))
    print('%d %x | %s %d %x %x %x %x | %s | %s | %s' % (n, seed, name, size, sens[0], sens[1], answer[0], answer[1],
                                                    ' ; '.join(calls) or '-', dg, res), flush=True)


for n in range(count):
    case(n, r)
# the game's own controls file (Z.CFG's `controls betaplyr.dat`): the
# install's BETAPLYR.DAT read through the DOS model, nothing planted (an
# aim block on its own stream: the lines above are unchanged)
rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 20):
    case(n, rr, real=True)
