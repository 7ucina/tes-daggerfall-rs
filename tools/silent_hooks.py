"""List hook methods that do nothing: an adapter's method (`impl FooHooks
for Bar`) or a trait's own default whose body is empty or only a
constant, so the routine it stands for neither runs a port nor reaches
`Defaults::answer` by address - invisible to the ENGINE_DEFAULTS
inventory (docs/rounds/last-6.md).

Usage: python3 -I tools/silent_hooks.py [--all] [--stores] [src files...]

Methods whose body calls `Defaults::noop` (or `noop(`) are intentional,
counted by the inventory, and listed only with --all.

--stores also lists (tag `store`) the methods that call nothing but the
machine's own reads and writes and std's helpers and write something -
their arguments, a field or a constant into memory or into the adapter -
instead of running a port (audit-6: `Gen`'s and `Custom`'s text field
wrote the name whole). Each listed one needs a look: an accessor, a
recorder or a script's feed is fine.
"""
import re
import sys
from pathlib import Path

TRIVIAL = re.compile(
    r"^(?:\(\)|0|0u32|1|true|false|None|Some\(0\)|Some\(\(\)\)|Some\(1\)|Ok\(\(\)\)"
    r"|u32::MAX|Default::default\(\)|Vec::new\(\)|0x[0-9A-Fa-f_]+|[0-9_]+)?;?$"
)


def strip_comments(s):
    s = re.sub(r"/\*.*?\*/", "", s, flags=re.S)
    return re.sub(r"//[^\n]*", "", s)


def block(s, i):
    """The text between the brace at s[i] and its match, and the end."""
    assert s[i] == "{"
    depth = 0
    j = i
    while j < len(s):
        c = s[j]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return s[i + 1 : j], j + 1
        elif c == '"':
            j += 1
            while s[j] != '"':
                j += 2 if s[j] == "\\" else 1
        elif c == "'" and s[j + 1 : j + 3] != "_ " and re.match(r"'(\\.|[^\\'])'", s[j : j + 4]):
            j = s.index("'", j + 1 + (s[j + 1] == "\\"))
        j += 1
    raise ValueError("unbalanced")


FN = re.compile(r"\bfn\s+(\w+)\s*(<[^>]*>)?\s*\(")


def methods(body):
    """(name, signature, fn body or None) for each fn in an impl/trait."""
    out = []
    pos = 0
    while True:
        m = FN.search(body, pos)
        if not m:
            return out
        # the signature runs to the first `{` or `;` at paren depth 0
        j = m.end()
        depth = 1
        while depth:
            depth += {"(": 1, ")": -1}.get(body[j], 0)
            j += 1
        k = j
        while body[k] not in "{;":
            k += 1
        sig = " ".join(body[m.start() : k].split())
        if body[k] == ";":
            out.append((m.group(1), sig, None))
            pos = k + 1
        else:
            b, end = block(body, k)
            out.append((m.group(1), sig, b))
            pos = end


def trivial(b):
    t = " ".join(b.split())
    # `let _ = (a, b);`: only discards the method's own arguments
    t = re.sub(r"\blet _\w* = \(?[\w, ]*\)?;", "", t).strip()
    return bool(TRIVIAL.match(t))


# the calls a stand-in may make without running anything of the game's:
# the machine's memory, std's iterator, integer and Option helpers
INERT = {
    "w8", "w16", "w32", "r8", "r16", "r32", "Some", "Ok", "Err", "iter", "iter_mut", "take", "chain",
    "enumerate", "copied", "cloned", "collect", "bytes", "into", "unwrap_or", "unwrap_or_default", "len",
    "push", "pop_front", "push_back", "contains", "get", "min", "max", "is_some", "is_none", "clone",
    "to_vec", "as_slice", "map", "filter", "zip", "skip", "rev", "insert", "remove", "extend",
}
KEYWORDS = {"for", "if", "while", "match", "return", "in", "loop"}


def stores(b):
    """A body that calls only INERT helpers (or wrapping_*/checked_*
    arithmetic) and writes something: memory or a field."""
    t = " ".join(b.split())
    for c in re.findall(r"([\w:]+)\s*\(", t):
        name = c.split("::")[-1]
        if name in INERT or name in KEYWORDS or re.match(r"(wrapping|checked|saturating|overflowing)_", name):
            continue
        return False
    return bool(re.search(r"\bm\.w(8|16|32)\(|\bself\.\w+(\.\w+)*\s*[-+|&^]?=[^=]", t))


def scan(path):
    s = strip_comments(path.read_text())
    lines = s[: 0]
    impls, traits = [], []
    for m in re.finditer(r"^\s*(?:pub(?:\([^)]*\))?\s+)?trait\s+(\w+Hooks)\b[^{]*\{", s, re.M):
        b, _ = block(s, m.end() - 1)
        traits.append((m.group(1), s.count("\n", 0, m.start()) + 1, b))
    for m in re.finditer(r"^\s*impl\s*(?:<[^{]*?>)?\s*([\w:]+Hooks)(?:<[^{]*?>)?\s+for\s+([^{]+?)\s*\{", s, re.M):
        b, _ = block(s, m.end() - 1)
        impls.append((m.group(1).split("::")[-1], m.group(2).strip(), s.count("\n", 0, m.start()) + 1, b))
    return impls, traits


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    show_all = "--all" in sys.argv
    show_stores = "--stores" in sys.argv
    files = [Path(a) for a in args] or sorted(Path("src").glob("*.rs"))
    trait_defaults = {}  # trait -> {method: (file, line, trivial?)}
    trait_methods = {}
    all_impls = []
    for f in files:
        impls, traits = scan(f)
        for name, line, b in traits:
            ms = methods(b)
            trait_methods[name] = [n for n, _, _ in ms]
            trait_defaults[name] = {
                n: (f, line, body is not None and trivial(body), body is not None and "noop(" in body)
                for n, _, body in ms
            }
        for tr, ty, line, b in impls:
            all_impls.append((f, tr, ty, line, b))
    found = 0
    for f, tr, ty, line, b in all_impls:
        ms = methods(b)
        overridden = {n for n, _, _ in ms}
        for n, sig, body in ms:
            # a switch between a port and the by-address path (`real_*`)
            # answers nothing itself
            if body is None or "real_" in n:
                continue
            if trivial(body) or (show_all and "noop(" in body):
                tag = "noop" if "noop(" in body else "silent"
                print(f"{tag}\t{f}:{line}\t{tr} for {ty}\t{n}\t{' '.join(body.split())[:60]}")
                found += tag == "silent"
            elif show_stores and stores(body):
                print(f"store\t{f}:{line}\t{tr} for {ty}\t{n}\t{' '.join(body.split())[:60]}")
        for n, (tf, tl, triv, noop) in trait_defaults.get(tr, {}).items():
            if n not in overridden and "real_" not in n and (triv or (show_all and noop)):
                tag = "noop" if noop else "silent-default"
                print(f"{tag}\t{f}:{line}\t{tr} for {ty}\t{n}\t(trait default, {tf}:{tl})")
                found += tag != "noop"
    print(f"{found} silent", file=sys.stderr)


if __name__ == "__main__":
    main()
