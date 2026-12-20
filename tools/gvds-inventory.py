#!/usr/bin/env python3
"""Write docs/coverage/gvds-modules.md: every module of the SDS 14 GVDS applications (the
Services Mesa code ported to GlobalView), by application, with its procedure count and status.

Usage: gvds-inventory.py DEC14_DIR STATUS_FILE OUT_FILE

DEC14_DIR holds the Ghidra output `<Application>/elfN.r.c` (tools/gvds); a module is a
`XR_DeclareGlobalFrame(s_<Module>_...)` and its procedures the `// ==== <Name>_P<n> @` headers
up to the next module. STATUS_FILE is docs/coverage/status.tsv (`<module>\\t<status>\\t<note>`);
a module not in it is open."""
import os, re, sys

dec, status_file, out = sys.argv[1:4]
status = {}
for line in open(status_file):
    if line.strip() and not line.startswith('#'):
        k, s, *note = line.rstrip('\n').split('\t')
        status[k] = (s, note[0] if note else '')
apps = {}
for app in sorted(os.listdir(dec)):
    mods = {}
    for f in sorted(os.listdir(os.path.join(dec, app))):
        if not f.endswith('.r.c'):
            continue
        text = open(os.path.join(dec, app, f), errors='replace').read()
        for m in re.finditer(r'XR_DeclareGlobalFrame\s*\(\s*s_([A-Za-z0-9]+?)_[0-9a-f]{8}', text):
            mods.setdefault(m.group(1), 0)
        for m in re.finditer(r'^// ==== ([A-Za-z0-9]+?)_P\d+ @', text, re.M):
            pass
        procs = re.findall(r'^// ==== ([A-Za-z][A-Za-z0-9]*)_P\d+ @', text, re.M)
        # Count a module's own procedures: P0 is its main body, named after the module.
        cur = None
        for line in text.split('\n'):
            m = re.search(r'XR_DeclareGlobalFrame\s*\(\s*s_([A-Za-z0-9]+?)_[0-9a-f]{8}', line)
            if m:
                cur = m.group(1)
            m = re.match(r'// ==== ([A-Za-z][A-Za-z0-9]*)_P\d+ @', line)
            if m and cur and m.group(1) != cur:
                mods[cur] = mods.get(cur, 0) + 1
    apps[app] = mods
lines = ['# SDS 14 GVDS modules', '',
         'Every module of the SDS 14 GVDS applications (the Services Mesa code ported to GlobalView, read with names; see '
         '[../audit/gvds.md](../audit/gvds.md)), by application: its named procedures and how far it has been compared. '
         'Written by `tools/gvds-inventory.py`; statuses come from `docs/coverage/status.tsv`, the same file as the Services '
         '11.2 inventory (a module of the same name in both has one status).', '',
         'Status: **open** (not yet read), **read** (read, behaviour noted in COVERAGE.md), **checked** (Drongo matches it, '
         'with a test), **n/a** (GlobalView, UNIX or storage internals Drongo has no need of).', '']
for app, mods in apps.items():
    if not mods:
        continue
    done = sum(1 for m in mods if status.get(m, ('open',))[0] == 'checked')
    lines += [f'## {app.replace("_", " ")} ({done}/{len(mods)})', '', '| Module | Procedures | Status |', '|---|---|---|']
    for m in sorted(mods):
        s, note = status.get(m, ('open', ''))
        shown = f'**{s}**' if s == 'open' else s + (f' ({note})' if note else '')
        lines.append(f'| {m} | {mods[m]} | {shown} |')
    lines.append('')
open(out, 'w').write('\n'.join(lines))
