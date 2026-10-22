"""damage.c 2E55C, an item's and a class's damage bonus against the
target's group, and 2E8AE, healing capped at max health (tests/enchant.rs).
The damage a 15h/0 enchantment does to its wielder runs for real (2E914
and, when it kills, 2ECBE); their callees are stubbed as gen_death.py's
(harness/dmgstubs.py), with scripted answers in the line. The wielder's
object header (A - 47h, outside the buffers) is zeroed every case."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dmgstubs  # noqa: E402
import emu  # noqa: E402
from fill import Bufs, fnv  # noqa: E402

I, A, T = 0x300000, 0x301000, 0x302000
SIZE = 0x300


def main():
    e = emu.Emu(sys.argv[1])
    calls = []
    answers = {'guards': 0, 'infected': 0, 'faction': 0}
    dmgstubs.install(e, calls, answers)
    r = random.Random(3)
    for n in range(6000):
        b = Bufs(n * 3, (SIZE, SIZE, SIZE))
        b.set(1, 0x23a, 1, r.choice([0, r.getrandbits(8), 1 << r.randrange(8)]))
        b.set(1, 0x81, 1, r.choice([r.randrange(1, 31), r.getrandbits(8)]))
        b.set(2, 0x43, 1, r.choice([r.randrange(0x2b), r.getrandbits(8)]))
        if r.random() < 0.9:  # a well-formed list: L entries, -1 after unless full
            count = r.choice([0, 1, 2, 3, 9, 10, 10, r.randrange(11)])
            for k in range(count):
                b.set(0, 0x43 + 4 * k, 2, r.choice([4, 0x14, 0x15, r.randrange(0x30), r.getrandbits(16)]))
                b.set(0, 0x45 + 4 * k, 2, r.choice([0, 1, 2, 3, r.getrandbits(16)]))
            if count < 10:
                b.set(0, 0x43 + 4 * count, 2, 0xffff)
        answers['guards'] = r.choice([0, 0, 1])
        answers['infected'] = r.choice([0, 1])
        answers['faction'] = r.choice([0, r.getrandbits(32)])
        if r.random() < 0.3:  # a wielder near death, so the hurt can kill
            b.set(1, 0x7c, 2, r.choice([1, 2, 3, r.randrange(1, 10)]))
        for k, a in enumerate((I, A, T)):
            e.write(a, b.b[k])
        e.write(A - 0x47, bytes(0x47))
        calls.clear()
        got = e.call(0x2e55c, eax=I, edx=A, ebx=T)
        print('E', n, '%x.%x.%x' % (answers['guards'], answers['infected'], answers['faction']), b, '|', '%x' % got,
              ' '.join('%08x' % fnv(e.read(a, SIZE)) for a in (I, A, T)), '|', ' ; '.join(calls))
    for n in range(3000):
        b = Bufs(100000 + n, (SIZE,))
        if r.random() < 0.8:
            mx = r.choice([r.randrange(1, 300), r.randrange(-0x8000, 0x8000)])
            b.set(0, 0x7e, 2, mx)
            b.set(0, 0x7c, 2, r.choice([r.randrange(-50, 300), mx, mx - 1, r.getrandbits(16)]))
        amount = r.choice([r.randrange(-20, 100), r.randrange(0x10000), r.getrandbits(32)]) & 0xFFFFFFFF
        e.write(I, b.b[0])
        got = e.call(0x2e8ae, eax=I, edx=amount)
        print('H', n, '%x' % amount, b, '|', '%x' % got, '%08x' % fnv(e.read(I, SIZE)))


if __name__ == '__main__':
    main()
