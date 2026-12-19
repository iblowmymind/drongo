#!/usr/bin/env python3
"""SunOS 4 SPARC a.out (ZMAGIC) -> ELF32 big-endian executable with symbols, for static
translation and reading.  Usage: aout2elf.py IN OUT [--nm]"""
import struct, sys
src, dst = sys.argv[1], sys.argv[2]
b = open(src, 'rb').read()
w0, text, data, bss, syms, entry, trsize, drsize = struct.unpack('>8I', b[:32])
magic = w0 & 0xffff
assert magic in (0o413, 0o410, 0o407), oct(magic)
dynamic = bool(w0 >> 31)
PAGE = 0x2000
taddr = PAGE  # ZMAGIC: header is in the first page of text
toff = 0
daddr = (taddr + text + PAGE - 1) // PAGE * PAGE
doff = text
symoff = text + data + trsize + drsize
stroff = symoff + syms
strsize = struct.unpack(">I", b[stroff:stroff+4])[0] if syms else 0
strtab = b[stroff:stroff+strsize]
symbols = []
for i in range(syms // 12):
    strx, typ, other, desc, val = struct.unpack('>IBBhI', b[symoff+12*i:symoff+12*i+12])
    if typ & 0xe0:  # stab
        continue
    name = strtab[strx:strtab.index(b'\0', strx)].decode('latin-1') if strx else ''
    t = typ & 0x1e
    if name.startswith('_'): name = name[1:]
    symbols.append((name, t, bool(typ & 1), val))
if '--nm' in sys.argv:
    for n, t, ext, v in sorted(symbols, key=lambda s: s[3]):
        k = {4: 'T', 6: 'D', 8: 'B', 2: 'A', 0: 'U'}.get(t, '?')
        print(f"{v:08x} {k if ext else k.lower()} {n}")
    sys.exit()
# ELF
shstr = b'\0.text\0.data\0.bss\0.symtab\0.strtab\0.shstrtab\0'
def off(n): return shstr.index(n)
estr = bytearray(b'\0'); esyms = bytearray(b'\0' * 16)
sec_of = {4: 1, 6: 2, 8: 3}
locals_, globals_ = [], []
for n, t, ext, v in symbols:
    if t not in sec_of or not n: continue
    (globals_ if ext else locals_).append((n, t, v))
for group in (locals_, globals_):
    for n, t, v in group:
        nameoff = len(estr); estr += n.encode('latin-1') + b'\0'
        info = ((1 if group is globals_ else 0) << 4) | (2 if t == 4 else 1)
        esyms += struct.pack('>IIIBBH', nameoff, v, 0, info, 0, sec_of[t])
nlocal = 1 + len(locals_)
ehsize, phentsize, shentsize = 52, 32, 40
phoff = ehsize; phnum = 2
body = bytearray(b'\0' * (phoff + phnum * phentsize))
def align(x, a): return (x + a - 1) // a * a
text_off = align(len(body), PAGE)
textbytes = b[toff:toff+text]
body += b'\0' * (text_off - len(body)) + textbytes
data_off = align(len(body), PAGE)
body += b'\0' * (data_off - len(body)) + b[doff:doff+data]
sym_off = align(len(body), 4); body += b'\0' * (sym_off - len(body)) + esyms
str_off = len(body); body += estr
shs_off = len(body); body += shstr
sh_off = align(len(body), 4); body += b'\0' * (sh_off - len(body))
def sh(name, typ, flags, addr, off_, size, link=0, info=0, align_=1, entsize=0):
    return struct.pack('>10I', name, typ, flags, addr, off_, size, link, info, align_, entsize)
body += sh(0,0,0,0,0,0)
body += sh(off(b'.text'), 1, 6, taddr, text_off, text, align_=4)
body += sh(off(b'.data'), 1, 3, daddr, data_off, data, align_=8)
body += sh(off(b'.bss'), 8, 3, daddr + data, 0, bss, align_=8)
body += sh(off(b'.symtab'), 2, 0, 0, sym_off, len(esyms), 5, nlocal, 4, 16)
body += sh(off(b'.strtab'), 3, 0, 0, str_off, len(estr))
body += sh(off(b'.shstrtab'), 3, 0, 0, shs_off, len(shstr))
struct.pack_into('>16sHHIIIIIHHHHHH', body, 0, b'\x7fELF\x01\x02\x01' + b'\0'*9, 2, 2, 1, entry, phoff, sh_off, 0, ehsize, phentsize, phnum, shentsize, 7, 6)
struct.pack_into('>8I', body, phoff, 1, text_off, taddr, taddr, text, text, 5, PAGE)
struct.pack_into('>8I', body, phoff + 32, 1, data_off, daddr, daddr, data, data + bss, 6, PAGE)
open(dst, 'wb').write(body)
print(f"dynamic={dynamic} text={text:#x}@{taddr:#x} data={data:#x}@{daddr:#x} bss={bss:#x} symbols={len(symbols)}")
