#!/usr/bin/env python3
"""msum.py LISTING.dis ENTRY...: a compact flow of Mesa entries: calls by link name,
literal constants, compares/branches with targets, returns. ENTRY = number or 'all'."""
import re, sys
lines = open(sys.argv[1], errors='replace').read().split('\n')
want = set(sys.argv[2:])
LIT = {f'LI{i}': i for i in range(11)}; LIT['LIN1'] = -1
cur = None; out = []
for l in lines:
    m = re.match(r'^entry (\d+):', l) or re.match(r'^(catch \d+)', l)
    if m:
        if cur and out: print(f'== entry {cur}: ' + ' '.join(out))
        cur = m.group(1); out = []; continue
    if cur is None or ('all' not in want and cur not in want): continue
    m = re.match(r'\s+([0-9a-f]+): ((?:[0-9a-f]{2} )+)\s+(\S+)\s*(.*)$', l)
    if not m: continue
    pc, n, rest = m.group(1), m.group(3), m.group(4)
    note = rest.split(';', 1)[1].strip() if ';' in rest else ''
    ops = rest.split(';')[0].split()
    if n.startswith('EFC') or n in ('LLKB', 'RKIB', 'RKDIB'):
        if n.startswith('EFC'): out.append(f'{pc}:CALL({note.replace(" (proc)","")})')
    elif n in ('LFC',): out.append(f'{pc}:LCALL({note})')
    elif n in ('SFC', 'KFCB'): out.append(f'{pc}:{n}{"("+ops[0]+")" if ops else ""}')
    elif n in LIT: out.append(str(LIT[n]))
    elif n in ('LIB', 'LIW') and ops: out.append(f'#{int(ops[0]) if n=="LIB" else note}')
    elif n.startswith('J') : out.append(f'{pc}:{n}{" "+note if note else ""}')
    elif n in ('RET',): out.append(f'{pc}:RET')
    elif n in ('CATCH',): out.append('CATCH')
    elif n in ('REC', 'REC2'): out.append(n)
    elif n in ('EQ','NE','LE','GE','LT','GT','DCMP','UDCMP','DEQ','DNE'): out.append(n)
if cur and out and ('all' in want or cur in want): print(f'== entry {cur}: ' + ' '.join(out))
