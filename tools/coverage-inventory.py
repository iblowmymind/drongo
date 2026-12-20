#!/usr/bin/env python3
"""Write docs/coverage/services11-modules.md and docs/coverage/sds-programs.md: every module
of the Services 11.2 configurations and every behaviour function of the SDS 12 and 14 programs,
by service, with the Drongo code that answers for it and its status.

Usage: coverage-inventory.py DECOMP_DIR STATUS_FILE OUT_DIR

DECOMP_DIR holds `mesatools info` listings (svc11-<config>/info.txt) and symbol lists of the
SDS programs (sds12-<program>/symbols.txt, sds14-<program>/symbols.txt, `nm` format).
STATUS_FILE says, a line each, `<module or function>\t<status>\t<note>`: what has been
compared so far; everything else is `open`. An SDS function may be keyed `<program>:<function>`
(e.g. `scsx-58adm:main`) for the one program, ahead of its bare name."""
import os, re, sys

decomp, status_file, out = sys.argv[1:4]
status = {}
for line in open(status_file):
    if line.strip() and not line.startswith('#'):
        k, s, *note = line.rstrip('\n').split('\t')
        status[k] = (s, note[0] if note else '')

# Services 11.2: (sub)configuration -> (service, Drongo code).
SERVICE = {
    'CHServer': ('Clearinghouse', 'src/chs, src/xns/clearinghouse.rs'),
    'CHExtInterface': ('Clearinghouse', 'src/exec/chs.rs'),
    'Objects': ('Clearinghouse', 'src/chs (SQLite)'),
    'RestartAndOrConvertDB': ('Clearinghouse', 'src/chs (SQLite)'),
    'SupportUtilities': ('Clearinghouse', 'src/chs'),
    'VMConfig': ('Clearinghouse', 'src/chs (SQLite)'),
    'ClearinghouseSDF': ('Clearinghouse', 'src/catalog.rs'),
    'CHSAnnouncer': ('Clearinghouse', 'src/server.rs'),
    'AuthServer': ('Authentication', 'src/xns/authentication.rs'),
    'MSCommandConfig': ('Mail', 'src/exec/ms.rs, src/mail'),
    'MSTransportConfig': ('Mail', 'src/mail.rs, src/xns/mail.rs'),
    'ProtocolConfig': ('Mail', 'src/xns/mail.rs'),
    'MailStubConfig': ('Mail', 'src/xns/mail.rs'),
    'MailGatewayConfig': ('Mail Gateway', 'none yet'),
    'P1P2Config': ('Mail Gateway', 'none yet'),
    'LogConfig': ('Server', 'src/server.rs (log)'),
    'RealImpl': ('Server', 'n/a (Mesa floating point)'),
    'ECServiceConfig': ('External Communication', 'src/ecs.rs, src/exec/ecs.rs'),
    'ExternalCommunicationSDF': ('External Communication', 'src/catalog.rs'),
    'RS232CCommon': ('External Communication', 'src/ecs.rs'),
    'CIUMultiRS232CHeads': ('External Communication', 'n/a (CIU hardware)'),
    'CIURS232CHeadsDLion': ('External Communication', 'n/a (RS232C hardware)'),
    'CommSvcComSoft': ('Internetwork Routing', 'src/irs.rs'),
    'SMServiceConfig': ('Server Monitor', 'none yet'),
    'ServerMonitorConfig': ('Server Monitor', 'none yet'),
    'ServerMonitorSDF': ('Server Monitor', 'none yet'),
    'LibrarianService': ('Librarian', 'none yet'),
    'LibrarianSDF': ('Librarian', 'none yet'),
    'ESRConfig': ('ESR', 'none yet'),
    'GreeterConfig': ('Remote System Administration', 'src/xns/gap.rs, src/exec'),
    'DiagnosticsConfig': ('Test', 'src/exec/test.rs'),
    'BasicHeadsTriDLion': ('Pilot', 'n/a (processor heads)'),
    'ServicesPilotConfig': ('Pilot', 'n/a (operating system)'),
    'StartServiceBcds': ('Server', 'src/server.rs'),
    # ServicesBaseConfig's own pieces.
    'NSExecConfig': ('Executive', 'src/exec'),
    'NSTTYConfig': ('Executive', 'src/exec/term.rs'),
    'NSRemoteExecConfig': ('Executive', 'src/exec, src/xns/gap.rs'),
    'NSStringConfig': ('Executive', 'src/exec'),
    'NSStringConvertConfig': ('Executive', 'src/exec'),
    'ClientOpsConfig': ('Server', 'src/server.rs'),
    'SelfRegConfig': ('Server', 'src/server.rs (register_server)'),
    'UserProfileConfig': ('Server', 'src/prefix/profile.rs'),
    'ServicesErrorConfig': ('Server', 'src/server.rs'),
    'ServicesBaseConfig': ('Server', 'src/server.rs'),
    'ServicesPFSupportConfig': ('Server', 'src/volumes.rs'),
    'SCSKernelConfig': ('Server', 'src/server.rs'),
    'SCSComSoftConfig': ('Server', 'src/server.rs'),
    'BWSComSoftConfig': ('Server', 'src/server.rs'),
    'MessageConfig': ('Server', 'src/exec'),
    'NetMgtServiceConfig': ('Server', 'src/exec (statistics commands)'),
    'NetMgtClientConfig': ('Server', 'src/xns/client.rs'),
    'NSTimeServerImpl': ('Time', 'src/time.rs, src/lib.rs'),
    'CHStub': ('Clients', 'src/xns/client/clearinghouse.rs'),
    'AuthStub': ('Clients', 'src/xns/client.rs'),
    'Filing5Stub': ('Clients', 'src/xns/client/filing.rs'),
    'NSFilingCommonConfig': ('Clients', 'src/xns/client/filing.rs'),
    'NSFilingConfig': ('Clients', 'src/xns/client/filing.rs'),
    'NSFilingDistributedConfig': ('Clients', 'src/xns/client/filing.rs'),
    'NSFilingRemoteConfig': ('Clients', 'src/xns/client/filing.rs'),
    'NSStubsConfig': ('Clients', 'src/xns/client.rs'),
    'CredentialsCache': ('Clients', 'src/xns/client.rs'),
    'TomStub': ('Clients', 'src/xns/client.rs'),
    'GateService': ('Remote System Administration', 'src/xns/gap.rs'),
    'GateStubConfig': ('Remote System Administration', 'src/xns/gap.rs'),
    'BasicFileConfig': ('File Service', 'src/volumes.rs'),
    'CopyVolumeConfig': ('File Service', 'src/volumes.rs (copy_volume)'),
    'ScavOpsConfig': ('File Service', 'src/volumes/scavenge.rs'),
    'NSVolumeSupport': ('File Service', 'src/volumes.rs'),
    'IndexConfig': ('Server', 'src/volumes.rs'),
    'LockConfig': ('Server', 'src/server.rs'),
    'PFConfig': ('Server', 'src/volumes.rs'),
    'FloppyImpl': ('Boot', 'src/floppy.rs'),
    'InrConfig': ('Internetwork Routing', 'src/irs.rs'),
}

rows = {}
for d in sorted(os.listdir(decomp)):
    if not d.startswith('svc11-'):
        continue
    config = d[len('svc11-'):]
    info = os.path.join(decomp, d, 'info.txt')
    if not os.path.exists(info):
        continue
    for line in open(info):
        m = re.match(r'\s+gfi\s+\d+ (\S+)(?: in (\S+))?\s+file .*entries (\d+)', line)
        if not m or 'code:' not in line:
            continue
        module, sub, entries = m.group(1), m.group(2) or config, m.group(3)
        service, drongo = SERVICE.get(sub) or SERVICE.get(config) or ('Server', 'src/server.rs')
        s, note = status.get(module, ('open', ''))
        rows.setdefault(service, []).append((module, f'{config}/{sub}' if sub != config else config, entries, drongo, s, note))

os.makedirs(out, exist_ok=True)
with open(os.path.join(out, 'services11-modules.md'), 'w') as f:
    total = sum(len(v) for v in rows.values())
    f.write('# Services 11.2 modules\n\n')
    f.write(f'Every module of the Services 11.2 configurations ({total} modules), by service: the configuration it is bound in, its entry count, the Drongo code that answers for it, and how far it has been compared. Written by `tools/coverage-inventory.py` from `mesatools info`; statuses come from `docs/coverage/status.tsv`.\n\n')
    f.write('Status: **open** (not yet read), **read** (disassembly read, behaviour noted in COVERAGE.md), **checked** (Drongo matches it, with a test), **n/a** (hardware or Pilot internals Drongo has no need of).\n\n')
    for service in sorted(rows):
        v = rows[service]
        done = sum(1 for r in v if r[4] in ('checked', 'n/a'))
        f.write(f'## {service} ({done}/{len(v)})\n\n| Module | Configuration | Entries | Drongo | Status |\n|---|---|---|---|---|\n')
        for module, cfg, entries, drongo, s, note in sorted(v):
            st = s if s != 'open' else '**open**'
            f.write(f'| {module} | {cfg} | {entries} | {drongo} | {st}{" (" + note + ")" if note else ""} |\n')
        f.write('\n')

# SDS 12 and 14: behaviour functions, without the generated marshalling.
STUB = re.compile(r'^(internalize_|externalize_|BDTread|BDTwrite|clear_|sizeof_|_|\.|GC_|my_|libc_|fs_malloc|fs_free|fs_realloc|alloc_bug|print_|display_|dump_|debug_)')
PROGRAMS = [
    ('fileservice-p10.v5', 'Filing 5 server', 'src/xns/filing'),
    ('fileservice-p10.v4', 'Filing 4 server', 'src/xns/filing'),
    ('fileservice-fsadm5', 'File Service administration (SDS 14 fsadm5; SDS 12 fsadmin5 is stripped)', 'src/exec/fs.rs, src/volumes.rs'),
    ('gapbase-p3.v3', 'GAP 3 server (SDS 12 copy stripped)', 'src/xns/gap.rs'),
    ('scsx-58adm', 'Executive', 'src/exec'),
    ('sdsbase-init_genesis', 'Genesis', 'src/genesis.rs'),
    ('MailGV2Unix-gvxsend', 'GlobalView mail to Unix (SDS 12 only)', 'none'),
    ('MailGV2Unix-gvxdecode', 'GlobalView mail decoding (SDS 12 only)', 'none'),
    ('etcxns-xnshelper', 'XNS helper (SDS 12 only)', 'n/a (Drongo has its own transport)'),
]
def functions(path):
    if not os.path.exists(path):
        return None
    names = set()
    for line in open(path):
        p = line.split()
        if len(p) >= 3 and p[1] == 'T' and not STUB.match(p[2]):
            names.add(p[2])
    return names
with open(os.path.join(out, 'sds-programs.md'), 'w') as f:
    f.write('# SDS 12 and SDS 14 programs\n\n')
    f.write('Every behaviour function of the SDS programs (the generated Courier marshalling, allocators and debug printers left out), with whether SDS 12 (GVX 1.0, SunOS a.out, read through `tools/aout2elf.py`) and SDS 14 (GVX 2.1, Solaris ELF) have it, the Drongo code that answers for it, and its status. Written by `tools/coverage-inventory.py`; statuses from `docs/coverage/status.tsv`.\n\n')
    for prog, role, drongo in PROGRAMS:
        a, b = functions(os.path.join(decomp, 'sds12-' + prog, 'symbols.txt')), functions(os.path.join(decomp, 'sds14-' + prog, 'symbols.txt'))
        names = sorted((a or set()) | (b or set()), key=str.lower)
        if not names:
            continue
        # `<program>:<function>` (e.g. `scsx-58adm:main`) names one program's own function where
        # the bare name is shared by several (main, or library code linked into each).
        look = lambda n: status.get(f'{prog}:{n}') or status.get(n, ('open', ''))
        done = sum(1 for n in names if look(n)[0] in ('checked', 'n/a'))
        f.write(f'## {prog}: {role} ({done}/{len(names)})\n\nDrongo: {drongo}\n\n| Function | SDS 12 | SDS 14 | Status |\n|---|---|---|---|\n')
        for n in names:
            s, note = look(n)
            st = s if s != 'open' else '**open**'
            f.write(f'| {n} | {"yes" if a and n in a else ("stripped" if a is not None and not a else "")} | {"yes" if b and n in b else ""} | {st}{" (" + note + ")" if note else ""} |\n')
        f.write('\n')
