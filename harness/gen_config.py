"""args.c's Z.CFG loader 827C3 with the C library's stdio under it
(fopen A3093, fscanf A31A6, fgetc/ungetc, fclose A31C7), on a booted
machine restored per case (tests/config.rs).

Config texts are synthetic (keywords in any case, values, blanks of
every kind, CR/LF/^Z, unknown keys, long keys, a missing key at the end)
plus the user's own Z.CFG ('real': the test reads it from the game
directory). The messages 9DAEE are recorded; exit 9DB11 stops the run.

Line: case | name given-flags cheat-word | text (hex, or 'real') | result
calls | digests of DGROUP, the heap arena, the controls buffer; errno"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

NAME, CONTROLS = 0x3F0000, 0x3F0100
KEYWORDS = ['path', 'pathcd', 'controls', 'fadecolor', 'mapfile', 'faction', 'fpu', 'startMap', 'artifact',
            'facloop', 'custom', 'item', 'gender', 'ps2fix', 'user', 'region', 'debug', 'blockStr', 'helmet',
            'maps', 'marker', 'seed', 'stereo', 'objmemsize', 'TextureMemory', 'MagicRepair', 'cheatMode']
OTHER = ['type', 'rendergame', 'maxSpeed', 'pathx', 'pat', 'x', '#']

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls = []


class Exited(Exception):
    pass


def print_msg(m):
    calls.append('P %x' % m.stack_arg(0))


def exit_prog(m):
    calls.append('X %x' % m.reg('eax'))
    m.uc.emu_stop()


e.stub(0x9daee, print_msg)
e.stub(0x9db11, exit_prog)


def token(kind):
    if kind == 'num':
        return str(r.choice([0, 1, 5, 17, 179, 200, 255, 256, 65535, 70000, -3, 2 ** 31 - 1]))
    if kind == 'path':
        p = r.choice(['c:\\dagger\\arena2', 'c:\\dagger\\arena2\\', 'd:\\x', 'a', '\\', 'arena2\\'])
        return p
    n = r.choice([1, 3, 8, 15, 19, 20, 31])
    return ''.join(r.choice('abcdXYZ019.\\_-') for _ in range(n))


def blank():
    return r.choice([' ', ' ', '  ', '\t', ' \t '])


def eol():
    return r.choice(['\n', '\r\n', '\r\n', '\n\n', '\r\n\r\n', '\r'])


def config():
    lines = []
    want = r.random()
    for _ in range(r.randrange(0, 14)):
        k = r.random()
        if k < 0.7:
            kw = r.choice(KEYWORDS)
            kw = r.choice([kw, kw.lower(), kw.upper()])
            kind = 'path' if kw.lower().startswith('path') else r.choice(['num', 'num', 'word'])
            lines.append(kw + blank() + token(kind))
        elif k < 0.85:
            lines.append(r.choice(OTHER) + blank() + token(r.choice(['num', 'word'])))
        elif k < 0.95:
            # a long key spills into the value buffer (up to 63 bytes)
            lines.append(''.join(r.choice('abc') for _ in range(r.randrange(32, 64))) + blank() + token('num'))
        else:
            lines.append(token('word'))
    if want < 0.75:  # usually a working configuration
        lines.insert(r.randrange(len(lines) + 1), 'path' + blank() + token('path'))
        lines.insert(r.randrange(len(lines) + 1), 'mapfile' + blank() + r.choice(['d', 'd', 'mapsave.sav', 'x']))
    text = ''.join(l + eol() for l in lines)
    if r.random() < 0.1:
        text += '\x1a' + r.choice(['', 'path c:\\late\\'])
    if r.random() < 0.1:
        text = text.rstrip('\r\n')
    if r.random() < 0.1:
        text += r.choice(['dangling', 'path', '   '])
    return text.encode('latin-1')


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 600):
    snap.restore()
    calls.clear()
    real = n % 50 == 0
    name = 'Z.CFG' if real else r.choice(['T.CFG', 't.cfg', 'C:\\DAGGER\\T.CFG', 'MISSING.CFG'])
    text = None
    if not real:
        text = config()
        if name != 'MISSING.CFG':
            d.files[d.key(name)] = bytearray(text)
    given = r.choice([0, 0, 0, 1, 4, 5])
    cheat = r.choice([0, 0, 1])
    e.write(NAME, name.encode() + b'\0')
    e.write(CONTROLS, bytes(16))
    e.w32(0x1788e4, CONTROLS)
    e.w8(0x1a5c29, given)
    e.w32(0x187cad, cheat)
    try:
        e.call(0x827c3, eax=NAME)
        res = 'ok'
    except emu.Hang:
        res = 'exit' if calls and calls[-1].startswith('X') else 'hang'
    except emu.Fault:
        res = 'fault'
    top = d.arena
    ds = '%08x %08x %08x' % (fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, top - 0x1000000)),
                             fnv(e.read(CONTROLS, 16)))
    print('%d | %s %x %x | %s | %s %s | %s %x' % (
        n, name, given, cheat, 'real' if real else (text.hex() or '-'), res, ' ; '.join(calls) or '-', ds,
        e.u32(0x1ad404)))
