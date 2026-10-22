"""Deterministic buffer filler shared with tests/common (splitmix64), so a
test rebuilds a case's memory from its number instead of storing it."""


def splitmix(state):
    while True:
        state = (state + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
        z = state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
        yield z ^ (z >> 31)


def fill(seed, n):
    """n bytes: the low byte of each successive splitmix64 output."""
    g = splitmix(seed)
    return bytearray(next(g) & 0xFF for _ in range(n))


def fnv(b):
    """FNV-1a 32, as tests/common::fnv."""
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h
