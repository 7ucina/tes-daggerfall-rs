"""sosez.c's HMISET.CFG reader 1149A (profile.c's 11A6B/11D1B/126B4/
11C24) under the original, for src/hmiset.rs (tests/hmiset.rs).

Per case: the boot restored; a configuration file planted (or none: the
path names a missing file) - sections, keys and values drawn from the
real HMISET.CFG's and their near misses: lower case, prefixes, missing
'=', CR-less lines, ',' lists, hex with odd digits, long tokens, values
running past the file's end into the buffer's slack; then 1149A(path).
After `count` such cases, count/2 aimed ones: files cut a byte or two
from a '[', ']', '=' or key, LF-only lines with empty values, hex digits
past 7Fh. Then the SLACK cases: a file one letter short of a section's
or key's name, the name's rest planted past the file's end in the
buffer's slack (an extra field: ` | ADDR HEX`). The profile and both structs start as a pattern of the case
number (pattern(): byte i = n*7 + i*13 + k, k 0/1/2), not zeros.
The profile struct stands on 1149A's stack at STACK_TOP - 0Ch - 0BCh
(the port is handed that address).

Bounds (outcome `bound`, see harness/bound.py): the value copy at 1204E
past its 32-byte local, its NUL at 12057 likewise, and 12D3B with no
digits (a 4G loop): the port stops there too.

Line: case path | outcome (ok R / bound ADDR / fault) | the allocation
(buffer, size; - none) | fnv of DGROUP 170000..1B6000 (the start-up
stack's residue 1B53D8..1B5520 zeroed) | the profile's
+84h..+ABh dwords and path | fnv of the buffer's bytes | the file (hex)"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

NAME = 0x3E0000
FRAME = emu.STACK_TOP - 0xC - 0xBC

DIGITAL = [('DeviceName', ['Sound Blaster 16/AWE32    ', 'None', '']),
           ('DeviceIRQ', ['7', '5', '0x7', '10']), ('DeviceDMA', ['1', '0x1', '3']),
           ('DevicePort', ['0x220', '0x240', '544']), ('DeviceID', ['0xe016', '0xE016', '0xe013', '-1',
                                                                    '0xffffffff', '57366'])]
MIDI = [('DeviceName', ['Sound Blaster 16          ', 'General MIDI']),
        ('DevicePort', ['0x388', '0x330', '904']), ('DeviceID', ['0xa009', '0xa002', '0xA00A', '-1'])]


def junk(r):
    return r.choice([
        '', ' ', '0x', '0x0', '0xg1', '0x12345678', '0x123456789A', 'x7', '1x', '+12', '-0', '  12, 13',
        '7,8,9', '7 ,8', '0xFFFFffff', '2147483648', '99999999999', 'abc', '0X10', '\t5', '0xab,0xcd',
        'A' * r.randrange(25, 34), '0x' + 'f' * r.randrange(1, 30), '9' * r.randrange(1, 40)])


def value(r, choices):
    return r.choice(choices) if r.random() < 0.85 else junk(r)


def section(r, name, keys):
    head = '[%s]' % name
    if r.random() < 0.08:
        head = r.choice(['[%s' % name, '[%s ]' % name, '[%s]x' % name, '[%s]' % name.lower(),
                         '[%sX]' % name, '[%s]' % name[:-1], ' [%s]' % name])
    lines = [head]
    ks = list(keys)
    if r.random() < 0.3:
        r.shuffle(ks)
    for k, vals in ks:
        if r.random() < 0.08:
            continue
        name_ = k
        if r.random() < 0.06:
            name_ = r.choice([k.lower(), k + 'X', k[:-1], 'X' + k, k.upper()])
        sp1 = r.choice(['  ', ' ', '', '\t', '   '])
        sp2 = r.choice([' ', '', '  '])
        eq = '=' if r.random() > 0.04 else r.choice([':', ' ', ''])
        lines.append('%s%s%s%s%s' % (name_, sp1, eq, sp2, value(r, vals)))
        if r.random() < 0.05:
            lines.append(r.choice(['; a comment', '', 'Device', '[', 'DeviceIDs = 3']))
    return lines


def text(r):
    secs = [('DIGITAL', DIGITAL), ('MIDI', MIDI)]
    if r.random() < 0.15:
        secs.reverse()
    if r.random() < 0.1:
        secs.insert(r.randrange(3), (r.choice(['SETUP', 'MIDI2', 'DIGITAL2', 'X']), MIDI))
    if r.random() < 0.06:
        secs.pop(r.randrange(len(secs)))
    lines = [''] if r.random() < 0.8 else []
    for n, k in secs:
        lines += section(r, n, k)
        if r.random() < 0.7:
            lines.append('')
    nl = r.choice(['\r\n'] * 8 + ['\n', '\r'])
    body = nl.join(lines)
    if r.random() < 0.85:
        body += nl
    if r.random() < 0.05:
        body = body[:r.randrange(len(body) + 1)]
    return body.encode('latin-1')




def dgroup(e):
    """DGROUP with the C runtime's start-up stack (1B53D8..1B5520, residue
    of the boot nothing reads: the port's boot leaves it 0) zeroed."""
    b = bytearray(e.read(0x170000, 0x46000))
    b[0x1b53d8 - 0x170000:0x1b5520 - 0x170000] = bytes(0x1b5520 - 0x1b53d8)
    return bytes(b)


e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
seen = {}


def at(addr, test):
    def hit(uc, a, size, _):
        if test(uc):
            e.bounded = '%x' % addr
            uc.emu_stop()
    e.uc.hook_add(UC_HOOK_CODE, hit, begin=addr, end=addr)


from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDX  # noqa: E402
at(0x1204e, lambda uc: uc.reg_read(UC_X86_REG_EDX) >= 0x20)
at(0x12057, lambda uc: uc.reg_read(UC_X86_REG_EAX) >= 0x20)
at(0x12d3b, lambda uc: e.read(uc.reg_read(UC_X86_REG_EAX), 1) == b'\0')


def took(uc, a, size, _):
    seen['buf'] = (uc.reg_read(UC_X86_REG_EAX), e.u32(FRAME + 0x8C))


e.uc.hook_add(UC_HOOK_CODE, took, begin=0x11b0b, end=0x11b0b)
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)


def aimed(r):
    """A file cut where a bound decides: within a byte or two of a '[',
    a section's name or ']', a key's last letter, a value; or LF-only
    lines with empty values; or hex digits past 7Fh."""
    k = r.randrange(3)
    if k == 0:
        t = text(r)
        marks = [i for i, c in enumerate(t) if c in b'[]=' or t[i:i + 6] == b'Device']
        i = r.choice(marks) + r.randrange(-2, 10)
        return t[:max(0, min(len(t), i))]
    if k == 1:
        v = r.choice(['', ' ', '  ', '0x7', '9'])
        s = '\n[DIGITAL]\nDeviceID = %s\nDevicePort =%s\nDeviceDMA = 1\nDeviceIRQ = %s\n\n[MIDI]\n' \
            'DeviceID =%s\nDevicePort = %s\n' % (v, r.choice(['', ' ', '5']), v, r.choice(['', ' ']), v)
        return s.encode()
    hx = '0x' + ''.join(r.choice(['\xe0', '\xff', '\x80', 'a', 'F', '1']) for _ in range(r.randrange(1, 6)))
    return ('\r\n[DIGITAL]\r\nDeviceID = %s\r\nDevicePort = 0x220\r\nDeviceDMA = %s\r\nDeviceIRQ = 7\r\n'
            '[MIDI]\r\nDeviceID = %s\r\nDevicePort = 0x388\r\n' % (hx, hx, hx)).encode('latin-1')


def pattern(n, k):
    """The bytes a case leaves before 1149A where it reads or clears
    without writing first (the profile on the stack, the two structs)."""
    return bytes((n * 7 + i * 13 + k) & 0xFF for i in range(0x10C))


count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
# last: files that end one letter short of a section's or key's name, the
# rest of it planted in the buffer's slack past the file's end (the read
# leaves the slack alone): the compares' `off` bounds decide whether that
# letter matches (last-4.md). A first run finds the buffer's address.
SLACK = [(pre + name[:len(name) - k], name[len(name) - k:] + rest)
         for pre, name, rest in [(b'\r\n[', b'DIGITAL', b']\r\nDeviceID = 5\r\n'), (b'[', b'MIDI', b']\r\nDeviceID = 7\r\n'),
                                 (b'\r\n[DIGITAL]\r\n', b'DeviceID', b' = 5\r\n'),
                                 (b'\r\n[DIGITAL]\r\nDeviceID = 5\r\n', b'DevicePort', b' = 0x220\r\n'),
                                 (b'[DIGITAL]\r\nDeviceID=1\r\n[MIDI]\r\n', b'DeviceID', b'=3\r\n')]
         for k in range(len(name) + 1)]
for n in range(count + count // 2 + len(SLACK)):
    snap.restore()
    seen.clear()
    slack = None
    if n >= count + count // 2:
        data, slack = SLACK[n - count - count // 2]
    else:
        data = text(r) if n < count else aimed(r)
    path = 'hmiset.cfg'
    if n < count and r.random() < 0.04:
        path = r.choice(['nofile.cfg', 'HMISET.CF'])
    elif n < count and r.random() < 0.1:
        path = r.choice(['HMISET.CFG', 'C:\\DAGGER\\HMISET.CFG', 'other.cfg'])
    if path not in ('nofile.cfg', 'HMISET.CF'):
        d.files[d.key(path)] = bytearray(data)
    else:
        data = b''
    def plant():
        e.write(NAME, path.encode() + b'\0')
        e.write(FRAME, pattern(n, 0)[:0xB0])
        e.write(0x18DC38, pattern(n, 1))
        e.write(0x18DD64, pattern(n, 2)[:0x2E])
    plant()
    planted = ''
    if slack:
        try:
            e.call(0x1149a, stack=(NAME,), budget=400_000_000)
        except (emu.Bound, emu.Fault, emu.Hang):
            pass
        at = seen['buf'][0] + len(data)
        snap.restore()
        seen.clear()
        d.files[d.key(path)] = bytearray(data)
        plant()
        e.write(at, slack)
        planted = ' | %x %s' % (at, slack.hex())
    try:
        res = e.call(0x1149a, stack=(NAME,), budget=400_000_000)
        out = 'ok %x' % res
    except emu.Bound as b:
        out = 'bound %s' % b.args[0]
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    buf, size = seen.get('buf', (0, 0))
    alloc = '%x %x' % (buf, size) if 'buf' in seen else '-'
    prof = ' '.join('%x' % e.u32(FRAME + o) for o in range(0x84, 0xAC, 4))
    pth = e.read(FRAME + 4, 0x80).split(b'\0')[0].decode('latin-1')
    bufd = '%08x' % fnv(e.read(buf, size)) if buf and size < 0x100000 else '-'
    print('%d %s | %s | %s | %08x | %s %s | %s | %s%s' % (
        n, path.replace(' ', '_'), out, alloc, fnv(dgroup(e)), prof, pth.replace(' ', '_'),
        bufd, data.hex() or '-', planted))
