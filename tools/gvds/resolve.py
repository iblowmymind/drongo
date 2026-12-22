#!/usr/bin/env python3
"""Resolve interface-record calls in Ghidra decompiles of GVDS objects.
Every module's install code stores each imported interface record in its global frame
(`XR_ImportInterface(name, type, n); GF_M._OFF_4_ = rec`); a call through item k is
`(GF_M._OFF_4_ + 16 + 4k)` (four header words; checked: a module's ImportProcS items are exactly the offsets it calls).  Exporters say `XR_ExportInterface(name); XR_ExportProcS(rec, desc, code)`
with item (code >> 8) & 0xff and desc a data word pointing at the procedure.
SDS 12's a.out code keeps the records in plain data words (`DAT_x = rec`) and names the exports' items in
`XR_ExportProc(rec, item, &PTR_name)`.
Usage: resolve.py DECDIR...   (rewrites every *.c into *.r.c, prints unresolved counts)"""
import glob, os, re, sys, struct
from elftools.elf.elffile import ELFFile

files = []
for d in sys.argv[1:]:
    files += sorted(glob.glob(f'{d}/*/*.c'))
files = [f for f in files if not f.endswith('.r.c')]

class Obj:
    def __init__(self, cpath):
        self.c = open(cpath, encoding='latin1').read()
        self.blocks = {}; self.ptrs = {}
        for line in open(cpath + '.ptrs'):
            p = line.split()
            if p[0] == "BLOCK":
                if ":" not in p[2]: self.blocks[p[1]] = (int(p[2], 16), int(p[3]))
            else: self.ptrs[int(p[1], 16)] = p[2]
        e = ELFFile(open(cpath[:-2] + '.o', 'rb'))
        self.sec = {s.name: s.data() for s in e.iter_sections() if s.name in self.blocks}
    def cstr(self, addr):
        for n, (b, sz) in self.blocks.items():
            if b <= addr < b + sz and n in self.sec:
                return self.sec[n][addr - b:addr - b + 100].split(b'\0')[0].decode('latin1')
        return None
    def name(self, tok):
        tok = tok.strip()
        m = re.match(r'\w+_(data1?|rodata)_([0-9a-f]+)$', tok)
        if m:
            b = self.blocks.get('.' + m.group(1))
            return self.cstr(b[0] + int(m.group(2), 16)) if b else None
        m = re.match(r'(?:&?(?:s_\w+?|DAT|PTR\w*?)_)([0-9a-f]{8})$', tok)
        return self.cstr(int(m.group(1), 16)) if m else None

objs = {f: Obj(f) for f in files}
exports = {}   # (iface, idx) -> proc
imports = {}   # (file, GF, off) -> iface
slots = {}     # (file, DAT_address) -> iface: SDS 12's a.out code keeps no global frame names
for f, o in objs.items():
    funcs = re.split(r'(?m)^// ==== ', o.c)
    for body in funcs:
        if not any(x in body for x in ('XR_DeclareGlobalFrame', 'XR_ExportProc', 'XR_ImportInterface')): continue
        m = re.search(r'XR_DeclareGlobalFrame\([^,]+,(GF_\w+)', body)
        gf = m.group(1) if m else None
        cur = None; var = {}
        for line in body.split('\n'):
            m = re.search(r'(\w+) = (&?\w+);', line)
            if m and ('s_' in m.group(2) or 'DAT_' in m.group(2) or 'string' in m.group(2)): var[m.group(1)] = o.name(m.group(2))
            m = re.search(r'XR_(Import|Export)Interface\(([^,]+),', line)
            if m: cur = (m.group(1), o.name(m.group(2)))
            m = re.search(r'(GF_\w+)\._(\d+)_4_ = (\w+);', line)
            if m and cur and cur[0] == 'Import':
                imports[(f, m.group(1), int(m.group(2)))] = cur[1]
            m = re.search(r'(DAT_[0-9a-f]{8}) = (\w+);', line)
            if m and cur and cur[0] == 'Import' and cur[1]: slots[(f, m.group(1))] = cur[1]
            m = re.search(r'XR_ExportProc\(\w+,(\w+),&PTR_(\w+?)(?:_text_[0-9a-f]+)?_[0-9a-f]{8},', line)
            if m and cur and cur[0] == 'Export': exports[(cur[1], int(m.group(1), 0))] = m.group(2)
            m = re.search(r'XR_ExportProcS\(\w+,0x([0-9a-f]+),(0x[0-9a-f]+|0)\)', line)
            if m and cur and cur[0] == 'Export':
                idx = (int(m.group(2), 16) >> 8) & 0xff
                proc = o.ptrs.get(int(m.group(1), 16))
                if proc: exports[(cur[1], idx)] = proc
unres = 0
for f, o in objs.items():
    def sub(m):
        global unres
        gf, off, k = m.group(1), int(m.group(2)), int(m.group(3) or '0', 0)
        iface = imports.get((f, gf, off))
        if not iface: unres += 1; return m.group(0)
        if k == 0: return iface          # the record itself
        k = k // 4 - 4                  # a record has four header words before its items
        p = exports.get((iface, k))
        return f'{iface}.{p or "#%d" % k}'
    def slot(m):
        iface = slots.get((f, m.group(1)))
        if not iface: return m.group(0)
        k = int(m.group(2) or '0', 0)
        if k == 0: return iface
        k = k // 4 - 4
        return f'{iface}.{exports.get((iface, k)) or "#%d" % k}'
    out = re.sub(r'(GF_\w+)\._(\d+)_4_(?: \+ (0x[0-9a-f]+|\d+))?', sub, o.c)
    out = re.sub(r'\b(DAT_[0-9a-f]{8})(?: \+ (0x[0-9a-f]+|\d+))?', slot, out)
    # tidy the call shape: (*(code *)**(undefined4 **)(X.Y))(args) -> X.Y(args)
    out = re.sub(r'\(\*\(code \*\)\*\*\(undefined4 \*\*\)\(?([\w#.]+)\)?\)', r'\1', out)
    out = re.sub(r'\(\*\*\(code \*\*\)\(?([\w#.]+)\)?\)', r'\1', out)
    out = re.sub(r',\s*\*\(undefined4 \*\*\)\(?([\w#.]+)\)?\)', ')', out)
    open(f[:-2] + '.r.c', 'w').write(out)
print(f'{len(exports)} exported items, {len(imports)} import slots, {unres} unresolved refs', file=sys.stderr)
