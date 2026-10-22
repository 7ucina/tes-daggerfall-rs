"""Show text vector lines readably: show_text.py VECTORS [filter-word] [n]"""
import sys

want = sys.argv[2] if len(sys.argv) > 2 else ''
n = int(sys.argv[3]) if len(sys.argv) > 3 else 10
for line in open(sys.argv[1]):
    if want and want not in line:
        continue
    p = line.split(' | ')
    print(p[0], repr(bytes.fromhex(p[1]).decode('latin1')), p[3].split()[0])
    n -= 1
    if not n:
        break
