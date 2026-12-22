#!/usr/bin/env python3
"""Give each module's local `globalframe` symbol in a GVDS relocatable a unique name, GF_<Module>,
found from the XR_DeclareGlobalFrame(name, globalframe, ...) call that declares it.
Usage: gfname.py IN.o OUT.o"""
import struct, sys
from elftools.elf.elffile import ELFFile

src, dst = sys.argv[1:3]
d = bytearray(open(src, 'rb').read())
f = ELFFile(open(src, 'rb'))
symtab = f.get_section_by_name('.symtab')
strtab = f.get_section_by_name('.strtab')
data = f.get_section_by_name('.data')
ddat = data.data()
syms = list(symtab.iter_symbols())
rel = sorted(f.get_section_by_name('.rela.text').iter_relocations(), key=lambda r: r['r_offset'])

def cstr(sec, off):
    b = sec.data()[off:off + 80]
    return b.split(b'\0')[0].decode('latin1')

names = {}
gfs = {s['st_value']: i for i, s in enumerate(syms) if s.name == 'globalframe'}
def secname(sym):
    return f.get_section(sym['st_shndx']).name if sym['st_info']['type'] == 'STT_SECTION' else None
for i, r in enumerate(rel):
    s = syms[r['r_info_sym']]
    if s.name == 'XR_DeclareGlobalFrame':
        gf = mod = None
        for p in reversed(rel[max(0, i - 8):i]):
            ps = syms[p['r_info_sym']]
            sn = secname(ps)
            if sn == '.data' and p['r_addend'] in gfs and gf is None:
                gf = gfs[p['r_addend']]
            # SDS 14 keeps the name in .data1, SDS 12 in .data among other strings
            if sn in ('.data', '.data1') and mod is None and not (sn == '.data' and p['r_addend'] in gfs):
                name = cstr(f.get_section_by_name(sn), p['r_addend'])
                mod = name if name.isidentifier() and name.isascii() else None
        if gf is not None and mod:
            names[gf] = 'GF_' + ''.join(c if c.isalnum() else '_' for c in mod)

# every other duplicated local (string1, string2 ... in each module) gets its section and offset
from collections import Counter
cnt = Counter(s.name for s in syms)
for i, s in enumerate(syms):
    if i in names or cnt[s.name] < 2 or not s.name or s['st_info']['bind'] != 'STB_LOCAL' or s['st_info']['type'] == 'STT_SECTION': continue
    if not isinstance(s['st_shndx'], int): continue
    names[i] = f"{s.name}_{f.get_section(s['st_shndx']).name.strip('.')}_{s['st_value']:x}"
# append the new names to .strtab (it is the last thing we touch: rewrite the file with a grown strtab at the end)
st_off = strtab['sh_offset']
newstr = bytearray(strtab.data())
symoff = symtab['sh_offset']; ent = symtab['sh_entsize']
for idx, nm in names.items():
    pos = len(newstr)
    newstr += nm.encode() + b'\0'
    struct.pack_into('>I', d, symoff + idx * ent, pos)
# put the new strtab at the end of the file and point the section header at it
newoff = len(d)
d += newstr
shoff = f['e_shoff']; shentsize = f['e_shentsize']
k = [i for i, s in enumerate(f.iter_sections()) if s.name == '.strtab'][0]
struct.pack_into('>II', d, shoff + k * shentsize + 16, newoff, len(newstr))
open(dst, 'wb').write(d)
print(f'{len(names)} of {sum(1 for s in syms if s.name == "globalframe")} globalframes named', file=sys.stderr)
