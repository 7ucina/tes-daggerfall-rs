"""Stubs for a missile's callees in the 3D engine and elsewhere (the
ported missile.rs reaches them through MissileHooks; tests/common's
`MissileAnswers` answers the same): for generators whose routines reach
the missile routines for real.

`q` holds the scripted answers: lists 'sight' (23C72), 'way' (23EC2),
'col' (219B8), and 'met' (what [195C48] gets on a hit). Recorded (tag =
the address, the registers in hex) unless in `skip`: 69938, 64589,
2F72F, 7E31C, CDB7A, 5ABE6. 23C72 logs a b answer; 23EC2 logs the
object, the point and its answer, writing [195C48] = met when nonzero;
219B8 logs the object, the point, the headings and its answer, moves
the object to the point and writes [195C48] = met when the flags have 2
or 8; 135DE4 logs its registers and answers `picture`; C2000 logs from,
the point and out, writing x^y, y^z, z^x at out; C2043 logs "step dir
len" and adds nothing when (dir.x ^ len) & 7 is 0, else (dir.i >> 3) +
len to each dword of the point (answering it, or 0)."""
MET = 0x195c48


def install(e, calls, q, picture, skip=()):
    def pop(key):
        return q[key].pop(0) if q[key] else 0

    for a, regs in ((0x69938, ('eax', 'edx', 'ebx')), (0x64589, ('eax', 'edx')),
                    (0x2f72f, ('eax', 'edx', 'ebx', 'ecx')), (0x7e31c, ('eax',)),
                    (0xcdb7a, ('eax', 'edx', 'ebx')), (0x5abe6, ('eax', 'edx', 'ebx'))):
        if a not in skip:
            e.record(a, '%x' % a, calls, regs=regs)

    def sight(m):
        a, b = m.reg('eax'), m.reg('edx')
        v = pop('sight')
        calls.append('23c72 %x %x %x' % (a, b, v))
        m.set_reg('eax', v)

    def way(m):
        o, p = m.reg('eax'), m.reg('edx')
        pt = [m.u32(p + 4 * i) for i in range(3)]
        v = pop('way')
        calls.append('23ec2 %x %x %x %x %x' % (o, pt[0], pt[1], pt[2], v))
        if v:
            m.w32(MET, q['met'])
        m.set_reg('eax', v)

    def collide(m):
        o, p, a = m.reg('eax'), m.reg('edx'), m.reg('ebx')
        pt = [m.u32(p + 4 * i) for i in range(3)]
        an = [m.u32(a + 4 * i) for i in range(3)]
        v = pop('col')
        calls.append('219b8 %x %s %x' % (o, ' '.join('%x' % x for x in pt + an), v))
        for i in range(3):
            m.w32(o + 7 + 4 * i, pt[i])
        if v & 0xa:
            m.w32(MET, q['met'])
        m.set_reg('eax', v)

    def pic(m):
        calls.append('135de4 %x %x' % (m.reg('eax'), m.reg('edx')))
        m.set_reg('eax', picture)

    def aim(m):
        fr, to, out = (m.reg(x) for x in ('eax', 'edx', 'ebx'))
        x, y, z = (m.u32(to + 4 * i) for i in range(3))
        calls.append('c2000 %x %x %x %x %x' % (fr, x, y, z, out))
        for i, v in enumerate((x ^ y, y ^ z, z ^ x)):
            m.w32(out + 4 * i, v)

    def step(m):
        d, ln, out = (m.reg(x) for x in ('eax', 'edx', 'ebx'))
        dv = [m.u32(d + 4 * i) for i in range(3)]
        calls.append('step %x %x' % (d, ln))
        if (dv[0] ^ ln) & 7 == 0:
            m.set_reg('eax', 0)
            return
        for i in range(3):
            add = (((dv[i] ^ 0x80000000) - 0x80000000) >> 3) + ln
            m.w32(out + 4 * i, (m.u32(out + 4 * i) + add) & 0xFFFFFFFF)
        m.set_reg('eax', out)

    for a, f in ((0x23c72, sight), (0x23ec2, way), (0x219b8, collide), (0x135de4, pic), (0xc2000, aim),
                 (0xc2043, step)):
        if a not in skip:
            e.stub(a, f)
