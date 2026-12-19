#!/usr/bin/env python3
"""cases.py MODULE.dis JIWPC: per case of a JIW/JIB jump, the calls (link names) in its code
up to the next case's code. MODULE.dis is one module's slice of a mesatools dis listing."""
import re, sys
lines = open(sys.argv[1]).read().split('\n')
jpc = int(sys.argv[2], 16)
ins = []
for l in lines:
    m = re.match(r'\s+([0-9a-f]+): ((?:[0-9a-f]{2} )+)\s*(\S+)?\s*(.*)', l)
    if m: ins.append((int(m.group(1), 16), m.group(2).split(), m.group(3) or '', m.group(4)))
byaddr = {p: i for i, (p, *_ ) in enumerate(ins)}
j = ins[byaddr[jpc]]
base = int(j[1][1], 16) << 8 | int(j[1][2], 16)
base *= 2
# read table bytes from data dump lines
data = {}
for l in lines:
    m = re.match(r'\s+([0-9a-f]+): ((?:[0-9a-f]{2} )+)\s*\|', l)
    if m:
        a = int(m.group(1), 16)
        for k, b in enumerate(m.group(2).split()): data[a + k] = int(b, 16)
targets = []
k = 0
while base + 2 * k + 1 in data and len(targets) < int(sys.argv[3]):
    d = data[base + 2 * k] << 8 | data[base + 2 * k + 1]
    targets.append(jpc + (d - 0x10000 if d & 0x8000 else d)); k += 1
order = sorted(set(targets))
for k, t in enumerate(targets):
    nxt = next((o for o in order if o > t), None)
    calls = []
    for p, b, n, note in ins:
        if p < t or (nxt and p >= nxt): continue
        if p > t and n in ('JW',) and nxt is None: break
        m = re.search(r'; (\S+)', note)
        if n.startswith(('EFC', 'LFC', 'SFC', 'KFC')) or (n.startswith('LI') and False):
            calls.append((m.group(1) if m and n.startswith('EFC') else n + (' ' + note.split(';')[-1].strip() if n == 'LFC' else '')))
    print(f"{k:2} {t:#06x}: " + ", ".join(calls))
