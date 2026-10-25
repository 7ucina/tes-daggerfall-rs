"""damage.c 2F02C, a monster's hit landing: disease, poison, fatigue drain,
lycanthropy or vampirism by the attacker's career (tests/monhit.rs).

Disease 65937, has-effect 5B772, add-effect 5AAE4 and the black-out
2F369 (screen) are stubbed and their calls recorded; the dice 7D6AE and
the infection setters 2F288/2F2FA run for real."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

ATTACKER, TARGET, PLAYER = 0x300000, 0x301000, 0x302000
SIZE = 0x400
PLAYER_PTR, GAME_TIME = 0x195be0, 0x195bf4

e = emu.Emu(sys.argv[1])
calls = []
answers = []


def disease(m):
    calls.append('D %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))


def has_effect(m):
    v = answers.pop(0)
    calls.append('H %x %x %x %d' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), v))
    m.set_reg('eax', v)


def add_effect(m):
    calls.append('A %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))


def black_out(m):
    calls.append('B %x' % m.reg('eax'))


e.stub(0x65937, disease)
e.stub(0x5b772, has_effect)
e.stub(0x5aae4, add_effect)
e.stub(0x2f369, black_out)

r = random.Random(1)
for n in range(3000):
    leakcheck.case(e)
    # buffers from fill(n*3+k); then the overrides, all written into the line
    bufs = {a: fill(n * 3 + k, SIZE) for k, a in enumerate((ATTACKER, TARGET, PLAYER))}
    career = r.choice([r.randrange(0x30), r.randrange(256), 0, 3, 6, 9, 10, 14, 19, 20, 28, 30])
    bufs[ATTACKER][0x8a] = career
    if r.random() < 0.5:  # infection guards: not already infected, player state < 8
        bufs[PLAYER][0x81] = r.choice([0, 1, 2])
        bufs[PLAYER][0x43] = r.randrange(10)
    if r.random() < 0.3:  # fatigue near the drain's reach
        bufs[TARGET][0xe2:0xe4] = r.randrange(0, 2200).to_bytes(2, 'little')
    over = '%x %x %x %x' % (bufs[PLAYER][0x81], bufs[PLAYER][0x43],
                            int.from_bytes(bufs[TARGET][0xe2:0xe4], 'little'), career)
    seed = r.getrandbits(32)
    time = r.getrandbits(32)
    answer = r.choice([0, 1, r.getrandbits(32)])
    answers[:] = [answer]
    calls.clear()
    for a, b in bufs.items():
        e.write(a, b)
    e.w32(PLAYER_PTR, PLAYER)
    e.w32(GAME_TIME, time)
    e.w32(emu.RAND_SEED, seed)
    e.call(0x2f02c, eax=ATTACKER, edx=TARGET)
    after = [fnv(e.read(a, SIZE)) for a in (ATTACKER, TARGET, PLAYER)]
    print(n, '%x %x %x' % (seed, time, answer), over,
          '|', ' '.join('%08x' % h for h in after), e.u32(emu.RAND_SEED),
          '|', ' ; '.join(calls))
