"""Coverage of tests/vectors/textnames.txt: fully compared cases per %code
(templates) and per building kind (8BD50 cases)."""
import collections
import sys

codes, kinds = collections.Counter(), collections.Counter()
for line in open(sys.argv[1] if len(sys.argv) > 1 else 'tests/vectors/textnames.txt'):
    p = line.split(' | ')
    h = p[0].split()
    if p[3].startswith('fault') or h[2] != 'P':
        continue
    if h[0] == 't':
        for w in bytes.fromhex(p[1]).decode().split('%')[1:]:
            codes[''.join(ch for ch in w if ch.isalnum())] += 1
    else:
        over = p[2].split()
        kinds[(int(over[29], 16), p[1] != '0')] += 1
print(sorted(codes.items()))
print(sorted(kinds.items()))
