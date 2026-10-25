"""The per-frame input's state planted for a case (425F2, src/input.rs):
shared by gen_frame.py (main's loop) and gen_custom.py (the custom-class
screens' menus)."""

# 425F2's actions, and the scan codes it reads directly (gen_spellbook.py's)
ACTIONS = [0x1d, 0x1b, 0x1a, 0x1e, 0x20, 0xc, 0x22, 0xe, 0xf, 0x10, 0x11, 0xb, 0x1f, 0x13, 0xd, 0x16, 0x17,
           0x14, 0x15, 9]
SCANS = [0x57, 0x44, 2, 0x3b, 0x3e, 0x43, 0x1a, 0x1b]


def writes(r):
    """The input's state, drawn from `r`: the bindings, key states and
    latches (all cleared, then some down, some latched), the buttons, the
    mouse's bits and motion, the interaction mode. (address, size, value)."""
    w = []
    codes = r.sample(range(1, 0x58), 0x30)
    for a in range(0x30):
        w.append((0x195eb0 + a, 1, r.choice([codes[a]] * 6 + [0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce, 0xcf,
                                                               0xd4, 0])))
    for k in list(range(0, 0x60, 4)) + list(range(0xc4, 0xd8, 4)):
        w += [(0x142308 + k, 4, 0), (0x190484 + k, 4, 0)]
    for k in [codes[a] for a in ACTIONS if r.random() < 0.2] + [k for k in SCANS if r.random() < 0.15]:
        w.append((0x142308 + k, 1, r.choice([1, 1, 0x80])))
        if r.random() < 0.3:
            w.append((0x190484 + k, 1, 1))
    w += [(0x152a30, 1, r.choice([0, 0, 1])), (0x152a31, 1, r.choice([0, 0, 1])),
          (0x199704, 1, r.choice([0, 0, 1])), (0x199705, 1, r.choice([0, 0, 1])),
          (0x12ac00, 1, r.choice([0, 0, 1, 2, 4, 7])), (0x196279, 1, r.choice([0, 0, 1, 2, 4])),
          (0x152a20, 4, r.choice([0, 0, 1, 0xffffffff, 0x10, 0xfffffff0])),
          (0x152a24, 4, r.choice([0, 0, 1, 0xffffffff, 0x10])), (0x196276, 1, r.choice([0, 1, 2, 3, 4])),
          (0x1a5c27, 1, r.choice([0, 0, 0, 1]))]
    return w
