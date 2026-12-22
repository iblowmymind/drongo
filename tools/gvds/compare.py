#!/usr/bin/env python3
"""Compare the functions SDS 12 has another version of with SDS 14's, by what they call and test.
The two were built by different compilers from Mesa, so the text of the decompiles never agrees; what
stays is which procedures a function calls, the numbers it tests for and the constants (message keys,
file types, program numbers) it uses.  Reads the outputs of decomp-all.sh and resolve.py.
Usage: compare.py [--messages OLD.txt NEW.txt] DEC12 DEC14 SERVICE LEDGER.tsv [PREFIX...]
The two message lists (messages12.py, mesatools unmsg) pair keys that moved but kept their text.
Prints, for each `Module.Function@sds12` row, what only one of the two has, and how alike their order is;
rows with nothing listed and an order of 0.80 or more need no second look, the others must be read."""
import collections, difflib, glob, os, re, sys

RUNTIME = re.compile(r'XR_(Raise(Bounds|Nil|Narrow|Arithmetic)Fault|Fill\w+|GetTypeIndexS?|Enable|MoveField|EqualWords|EqualFields|install_\w+|run_\w+)$')
TOKEN = re.compile(r'[A-Za-z_][\w.#]*|0x[0-9a-f]+|\d+|[=!<>]=|&&|\|\||\S')


def frames(path):
    """(module, offset) -> interface, for calls through a pointer to the global frame."""
    slots, name = {}, None
    for line in open(path, encoding='latin1'):
        if m := re.search(r'XR_ImportInterface\((?:s_(\w+?)_[0-9a-f]{8})?', line): name = m[1]
        if (m := re.search(r'GF_(\w+)\._(\d+)_4_ = \w+;', line)) and name:
            slots[(m[1], int(m[2]))] = name; name = None
    return slots


def load(root, service):
    """`Module.Function` -> the function's body and those of the blocks that belong to it."""
    table = {}
    for path in sorted(glob.glob(os.path.join(root, service, 'elf*.r.c'))):
        slots = frames(path[:-4] + '.c')
        parts = [p.split('\n', 1) for p in re.split(r'(?m)^// ==== ', open(path, encoding='latin1').read())[1:]]
        module, run = None, []
        for header, body in parts:
            run.append((header.split(' @')[0], body))
            if m := re.match(r'XR_run_(\w+)', header):
                add(table, m[1], run, slots); run = []
        add(table, '?', run, slots)
    return table


def add(table, module, run, slots):
    seen, key = collections.Counter(), None
    frame = lambda m: f'{slots[(module, int(m[1], 0))]}.#{int(m[2], 0) // 4 - 4}' if (module, int(m[1], 0)) in slots else m[0]
    for name, body in run:
        body = re.sub(r'\*\(int \*\)\(\w+ \+ (0x[0-9a-f]+|\d+)\) \+ (0x[0-9a-f]+|\d+)', frame, body)
        if name.startswith('NoName'):
            if key and 'ImportInterface' not in body: table[key] += body
            continue
        name = re.sub(r'_[PQ]\d+$', '', re.sub(r'_text_\w+$', '', name))
        seen[name] += 1
        key = f'{module}.{name}' + (f'#{seen[name]}' if seen[name] > 1 else '')
        table[key] = body


def essence(body, names):
    """Calls, numbers tested and other constants, in order."""
    body = re.sub(r'(?s)/\*.*?\*/', '', body)
    body = body.split('\n{', 1)[-1]
    body = re.sub(r'\b(_?DAT|s|PTR|UNK|LAB|ram0x)_\w*|\b0x0*[0-9a-f]{5}\b', ' G ', body)
    tokens = TOKEN.findall(body)
    out = []
    for i, t in enumerate(tokens):
        t = re.sub(r'_text_[0-9a-f]+$', '', t); before = tokens[i - 1] if i else ''
        if 'auStack' in t or RUNTIME.match(t) or t.startswith('NoName') or t.startswith('GF_'): continue
        if re.match(r'\w+\.[\w#]+$', t):
            out.append(names.get(t, re.sub(r'_P\d+$', '', t)))
        elif re.search(r'_P\d+$', t) or t.startswith('XR_'):
            out.append(re.sub(r'_P\d+$', '', t))
        elif re.match(r'(0x[0-9a-f]+|\d+)$', t):
            n = int(t, 0)
            if before in ('==', '!=', 'case') and n: out.append(f'={n}')
            elif before not in ('+', '-', '*', '<<', '>>') and 40 < n < 0x100000: out.append(f'#{n}')
            elif before in (',', '(') and n and tokens[i + 1:i + 2] in ([','], [')']): out.append(f'@{n}')
    return out


def names(roots, service):
    """`Interface.#n` -> its procedure, where either release names it."""
    # resolve.py names what it can; an item only one of the two resolves is matched by its number.
    found = {}
    for root in roots:
        for path in glob.glob(os.path.join(root, '*', 'elf*.c')):
            if path.endswith('.r.c'): continue
            iface = None
            for line in open(path, encoding='latin1'):
                if m := re.search(r'XR_ExportInterface\((?:&?s_(\w+?)_[0-9a-f]{8})?', line): iface = m[1]
                if (m := re.search(r'XR_ExportProc\(\w+,(\w+),&PTR_(\w+?)_P\d+', line)) and iface:
                    found[f'{iface}.#{int(m[1], 0)}'] = f'{iface}.{m[2]}'
    return found


def moved_keys(old, new):
    """Step in SDS 12 -> the steps in SDS 14 with the key of the same message text."""
    texts = [dict(re.findall(r'(?m)^ *(\d+) "(.*)"$', open(path, encoding='latin1').read())) for path in (old, new)]
    keys = collections.defaultdict(list)
    for key, text in texts[1].items(): keys[text].append(key)
    return {f'{mark}{key}': [f'{mark}{k}' for k in keys[text]] for key, text in texts[0].items() for mark in '#@'}


def main():
    moved = moved_keys(sys.argv[2], sys.argv[3]) if sys.argv[1] == '--messages' else {}
    if moved: del sys.argv[1:4]
    old, new, service, ledger, *prefixes = sys.argv[1:]
    known = names([old, new], service)
    a, z = load(old, service), load(new, service)
    alike = 0
    for line in open(ledger):
        row = line.split('\t')[0]
        if not row.endswith('@sds12') or prefixes and not row.startswith(tuple(prefixes)): continue
        key = row[:-6]
        if key not in a or key not in z:
            print(f'{row}: not found in {"SDS 12" if key not in a else "SDS 14"}'); continue
        x, y = essence(a[key], known), essence(z[key], known)
        x = [next((k for k in moved.get(s, []) if k in y), s) if s not in y else s for s in x]
        only = [sorted(set(p) - set(q)) for p, q in ((x, y), (y, x))]
        order = difflib.SequenceMatcher(None, x, y, autojunk=False).ratio()
        if not any(only) and order >= 0.8: alike += 1; print(f'{row}: alike, order {order:.2f}, {len(x)} steps'); continue
        print(f'{row}: LOOK order {order:.2f}, {len(x)}/{len(y)} steps\n    12: {" ".join(only[0])}\n    14: {" ".join(only[1])}')
    print(f'{alike} alike', file=sys.stderr)


main()
