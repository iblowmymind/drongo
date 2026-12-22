#!/usr/bin/env python3
"""SunOS 4 SPARC relocatable a.out (OMAGIC, SDS 12's GVDS objects) -> ELF32 SPARC relocatable that
gfname.py and Ghidra read like SDS 14's.  Usage: aoutrel2elf.py IN OUT"""
import struct, sys

TEXT, DATA, BSS = 1, 2, 3
SECTION = {4: TEXT, 6: DATA, 8: BSS}

src, dst = sys.argv[1:3]
b = open(src, 'rb').read()
w0, text, data, bss, syms, entry, trsize, drsize = struct.unpack('>8I', b[:32])
assert w0 & 0xffff == 0o407, oct(w0 & 0xffff)
base = {TEXT: 0, DATA: text, BSS: text + data}
at = 32 + text + data
relocs = {TEXT: b[at:at + trsize], DATA: b[at + trsize:at + trsize + drsize]}
at += trsize + drsize
table, strings = b[at:at + syms], b[at + syms:]

names, local, shared = bytearray(b'\0'), [], []
for i in range(syms // 12):
    strx, typ, _, _, value = struct.unpack_from('>IBBhI', table, 12 * i)
    name = strings[strx:strings.index(b'\0', strx)].decode('latin-1') if strx else ''
    kind = typ & 0x1e
    if typ & 0xe0 or kind not in SECTION and not (kind == 0 and typ & 1):
        continue
    section = SECTION.get(kind, 0)
    common = section == 0 and value
    (shared if typ & 1 else local).append((i, name.removeprefix('_'), 0xfff2 if common else section, value - base.get(section, 0), value if common else 0))

entries = [bytes(16)] + [struct.pack('>IIIBBH', 0, 0, 0, 3, 0, s) for s in (TEXT, DATA, BSS)]
index = {}
for bind, group in ((0, local), (1, shared)):
    for i, name, section, value, size in group:
        index[i] = len(entries)
        entries.append(struct.pack('>IIIBBH', len(names), 4 if section == 0xfff2 else value, size, bind << 4 | {TEXT: 2, DATA: 1, BSS: 1}.get(section, 0), 0, section))
        names += name.encode('latin-1') + b'\0'


def rela(section):
    """a.out's relocation types are ELF's less one; a displacement's addend holds the place already."""
    out = bytearray()
    records = relocs[section]
    for i in range(len(records) // 12):
        place, word, addend = struct.unpack_from('>IIi', records, 12 * i)
        symbol, extern, kind = word >> 8, word >> 7 & 1, (word & 31) + 1
        if 4 <= kind <= 8:
            addend += place + base[section]
        if extern:
            symbol = index[symbol]
        else:
            symbol = SECTION[symbol & 0x1e]
            addend -= base[symbol]
        out += struct.pack('>IIi', place, symbol << 8 | kind, addend)
    return bytes(out)


sections = [
    ('.text', 1, 6, b[32:32 + text], 0, 0, 0),
    ('.data', 1, 3, b[32 + text:32 + text + data], 0, 0, 0),
    ('.bss', 8, 3, bytes(bss), 0, 0, 0),
    ('.rela.text', 4, 0, rela(TEXT), 6, TEXT, 12),
    ('.rela.data', 4, 0, rela(DATA), 6, DATA, 12),
    ('.symtab', 2, 0, b''.join(entries), 7, 4 + len(local), 16),
    ('.strtab', 3, 0, bytes(names), 0, 0, 0),
]
shstr = b'\0' + b''.join(n.encode() + b'\0' for n, *_ in sections) + b'.shstrtab\0'
sections.append(('.shstrtab', 3, 0, shstr, 0, 0, 0))
body, headers = bytearray(52), [bytes(40)]
for name, kind, flags, content, link, info, size in sections:
    body += bytes(-len(body) % 8)
    headers.append(struct.pack('>10I', shstr.index(b'\0' + name.encode() + b'\0') + 1, kind, flags, 0, len(body), len(content), link, info, 8, size))
    if kind != 8:
        body += content
body += bytes(-len(body) % 8)
struct.pack_into('>16sHHIIIIIHHHHHH', body, 0, b'\x7fELF\x01\x02\x01', 1, 2, 1, 0, 0, len(body), 0, 52, 0, 0, 40, len(headers), len(headers) - 1)
open(dst, 'wb').write(body + b''.join(headers))
