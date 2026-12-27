#!/usr/bin/env python3
"""slim.py DEST: a copy of this repository's master, history and all, without
the test data (tests/vectors, some 400 MB of history), for publishing.

Every commit is made again with that directory holding only a .gitignore;
its message and dates stay as they are, and its author, but for the name,
which is the present user.name wherever the address is user.email's. So the same history always
gives the same commits: run again after new work, the copy only gains the
new ones and a push of it goes forward. (A commit named in a message is
named by its new id.) This repository is only read. DEST is made, or, where
an earlier run made it, brought up to date.
"""
import os
import re
import subprocess
import sys

LEFT_OUT = b'vectors'  # of tests/
IGNORE = b'# The test data, made from your own copy of the game: docs/TESTDATA.md.\n*\n!.gitignore\n'


def git(d, *a, data=None, env=None):
    return subprocess.run(['git', '-C', d, *a], input=data, stdout=subprocess.PIPE, check=True, env=env).stdout


def main():
    here = git('.', 'rev-parse', '--show-toplevel').decode().rstrip('\n')
    dest = os.path.abspath(sys.argv[1])
    if not os.path.isdir(os.path.join(dest, '.git')):
        if os.path.exists(dest):
            sys.exit(f'{dest} is there already and is no repository')
        subprocess.run(['git', 'init', '-q', '-b', 'master', dest], check=True)
    if git(dest, 'status', '--porcelain'):
        sys.exit(f'{dest} has changes of its own')
    me = [git(here, 'config', k).strip() for k in ('user.name', 'user.email')]
    objects = git(here, 'rev-parse', '--path-format=absolute', '--git-path', 'objects').decode().rstrip('\n')
    # the old objects seen from the copy while it is made (not kept there)
    env = dict(os.environ, GIT_ALTERNATE_OBJECT_DIRECTORIES='"' + objects + '"')
    cat = subprocess.Popen(['git', '-C', dest, 'cat-file', '--batch'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)

    def read(name):
        cat.stdin.write(name + b'\n')
        cat.stdin.flush()
        n = int(cat.stdout.readline().split()[2])
        body = cat.stdout.read(n)
        cat.stdout.read(1)
        return body

    def write(kind, body):
        return git(dest, 'hash-object', '-w', '-t', kind, '--stdin', data=body, env=env).strip()

    def entries(tree):
        body, out, i = read(tree), [], 0
        while i < len(body):
            z = body.index(b'\0', i)
            mode, name = body[i:z].split(b' ', 1)
            out.append((mode, name, body[z + 1:z + 21]))
            i = z + 21
        return out

    def tree_of(es):
        return write('tree', b''.join(m + b' ' + n + b'\0' + h for m, n, h in es))

    ignore = write('blob', IGNORE)
    only = tree_of([(b'100644', b'.gitignore', bytes.fromhex(ignore.decode()))])
    tests_made, new = {}, {}

    def slim(tree):
        out = []
        for m, n, h in entries(tree):
            if n == b'tests' and m == b'40000':
                if h not in tests_made:
                    es = [(a, b, bytes.fromhex(only.decode()) if b == LEFT_OUT else c) for a, b, c in entries(h.hex().encode())]
                    tests_made[h] = bytes.fromhex(tree_of(es).decode())
                h = tests_made[h]
            out.append((m, n, h))
        return tree_of(out)

    commits = git(here, 'rev-list', '--topo-order', '--reverse', 'master').split()

    def renamed(m):
        old = [c for c in new if c.startswith(m[0])] if len(m[0]) >= 7 else []
        return new[old[0]][:len(m[0])] if len(old) == 1 else m[0]

    for c in commits:
        head, msg = read(c).split(b'\n\n', 1)
        lines = []
        for line in head.split(b'\n'):
            k, _, v = line.partition(b' ')
            if k in (b'author', b'committer') and b' <' + me[1] + b'> ' in v:
                v = me[0] + v[v.index(b' <'):]
            lines.append(k + b' ' + (slim(v) if k == b'tree' else new[v] if k == b'parent' else v))
        msg = re.sub(rb'\b[0-9a-f]{7,40}\b', renamed, msg)
        new[c] = write('commit', b'\n'.join(lines) + b'\n\n' + msg)
    tip = new[commits[-1]].decode()
    cat.stdin.close()
    cat.wait()
    # the objects it needs copied in, so that it stands alone
    pack = subprocess.run(['git', '-C', dest, 'pack-objects', '--revs', '-q', os.path.join(dest, '.git/objects/pack/pack')],
                          input=tip.encode() + b'\n', env=env, stdout=subprocess.PIPE, check=True)
    assert pack.stdout.strip()
    old = subprocess.run(['git', '-C', dest, 'rev-parse', '-q', '--verify', 'HEAD'], stdout=subprocess.PIPE).stdout.decode().strip()
    if old and subprocess.run(['git', '-C', dest, 'merge-base', '--is-ancestor', old, tip]).returncode:
        sys.exit(f'the copy at {old} does not lead to {tip}: left as it was')
    git(dest, 'reset', '-q', '--hard', tip)
    git(dest, 'gc', '-q', '--prune=now')
    git(dest, 'fsck', '--full', '--strict')
    print(f'{len(commits)} commits, {dest} at {tip}')


main()
