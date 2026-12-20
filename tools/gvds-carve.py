#!/usr/bin/env python3
"""Carve the compiled modules out of a GlobalView Distributed Services application.

The GVDS applications in GVX's newAppls (Clearinghouse, Mail, Print, Time Service,
Distributed Services Common Software, Network Initialization Utility, SE Core) are
NS-file containers holding SPARC relocatables: ELF in SDS 14, SunOS a.out (OMAGIC)
in SDS 12.  Each is written to OUT/elfN.o or OUT/aoutN.o; SDS 14's keep their symbol
names (`llvm-objdump -d -r` reads them).

Usage: gvds-carve.py APPLICATION OUT
"""
import os
import re
import struct
import sys


def elf_end(d, o):
    shoff, = struct.unpack('>I', d[o + 32:o + 36])
    shentsize, shnum = struct.unpack('>HH', d[o + 46:o + 50])
    end = shoff + shentsize * shnum
    for k in range(shnum):
        s = d[o + shoff + k * shentsize:o + shoff + (k + 1) * shentsize]
        if len(s) < 24:
            break
        typ, off, size = struct.unpack('>I', s[4:8])[0], *struct.unpack('>II', s[16:24])
        if typ != 8:  # SHT_NOBITS takes no room in the file
            end = max(end, off + size)
    return end


def aout_end(d, o):
    text, data, _bss, syms, _entry, trsize, drsize = struct.unpack('>7I', d[o + 4:o + 32])
    stroff = o + 32 + text + data + trsize + drsize + syms
    if stroff + 4 > len(d):
        return None
    strsize, = struct.unpack('>I', d[stroff:stroff + 4])
    end = stroff + strsize - o
    return end if 0 < end <= len(d) - o else None


def main():
    src, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    d = open(src, 'rb').read()
    n = 0
    for m in re.finditer(rb'\x7fELF\x01\x02', d):
        end = elf_end(d, m.start())
        open(f'{out}/elf{n}.o', 'wb').write(d[m.start():m.start() + end])
        n += 1
    for m in re.finditer(rb'\x01\x03\x01\x07', d):
        end = aout_end(d, m.start())
        if end:
            open(f'{out}/aout{n}.o', 'wb').write(d[m.start():m.start() + end])
            n += 1
    print(f'{n} objects')


if __name__ == '__main__':
    main()
