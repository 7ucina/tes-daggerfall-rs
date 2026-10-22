"""Faction trees built from a compact spec both sides replay (= tests/
common::faction_tree): nodes at BASE + 5Ch*i, zeroed, then
+00 type, +01 region, +02 name byte, +1D reputation, +1F power, +21 id,
+27 seed word; linked under their parent (FFFF: top level) as last child,
+50 next, +54 first child, +58 parent. [19672C] = first top-level node (0
when empty), [196710] = the node count (the record array 4B66E walks).

Spec: 'type.region.name.parent.rep.power.id.seed' per node, ';'-joined,
hex, 16-bit two's complement where signed."""

BASE = 0x380000
SIZE = 0x5C
MAX = 40


def random_spec(r, n=None, regions=62, focus=None, want=None):
    """focus: a region half the nodes rule (so lookups for it find them);
    want: the type a third of those focused nodes take."""
    n = r.randrange(1, MAX) if n is None else n
    nodes = []
    for i in range(n):
        parent = r.choice([0xFFFF] * 3 + list(range(i))) if i else 0xFFFF
        kind = r.choice([7, 7, 0xE, 0xE, 0xD, 1, 2, 4, 9, r.randrange(16)])
        region = r.choice([r.randrange(regions), r.randrange(regions), 0xFF, r.randrange(256)])
        if focus is not None and r.random() < 0.5:
            region = focus
            if want is not None and r.random() < 0.33:
                kind = want
        name = r.choice([0, r.randrange(1, 10)])
        rep = r.choice([0, r.randrange(-120, 121), 101, -101, 100, -100, 1, -1]) & 0xFFFF
        power = r.randrange(-50, 300) & 0xFFFF
        fid = 0x1FE if i == 0 and r.random() < 0.8 else r.randrange(1, 0x400)
        nodes.append((kind, region, name, parent, rep, power, fid, r.getrandbits(16)))
    return ';'.join('.'.join('%x' % v for v in nd) for nd in nodes)


def build(e, spec):
    nodes = [[int(x, 16) for x in s.split('.')] for s in spec.split(';')] if spec else []
    e.write(BASE, bytes(SIZE * MAX))
    e.w32(0x19672C, 0)
    last_top, last_child = 0, {}
    for i, (kind, region, name, parent, rep, power, fid, seed) in enumerate(nodes):
        a = BASE + SIZE * i
        e.w8(a, kind)
        e.w8(a + 1, region)
        e.w8(a + 2, name)
        e.w16(a + 0x1D, rep)
        e.w16(a + 0x1F, power)
        e.w16(a + 0x21, fid)
        e.w16(a + 0x27, seed)
        if parent == 0xFFFF:
            if last_top:
                e.w32(last_top + 0x50, a)
            else:
                e.w32(0x19672C, a)
            last_top = a
        else:
            p = BASE + SIZE * parent
            e.w32(a + 0x58, p)
            if parent in last_child:
                e.w32(last_child[parent] + 0x50, a)
            else:
                e.w32(p + 0x54, a)
            last_child[parent] = a
    e.w32(0x196710, len(nodes))
