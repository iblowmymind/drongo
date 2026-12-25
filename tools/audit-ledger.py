#!/usr/bin/env python3
"""Keep the function-by-function comparison of Drongo with the real Services code.

Usage: audit-ledger.py scan REF            find the functions, keeping what is written
       audit-ledger.py set FILE STATUS FUNCTION -- NOTE    one function compared by itself (todo, glue and scope take several)
       audit-ledger.py grouped FILE [N]    functions judged together under one note, to be compared one by one
       audit-ledger.py count               write docs/audit/functions/README.md
       audit-ledger.py next FILE [N]       the next functions to do

The ledger is docs/audit/functions/*.tsv: `function, copies, status, note`, one line for each
distinct function.  Copies are the programs or releases that hold the same code (the same
instructions once addresses are taken out), so one comparison answers for all of them.

REF is the folder of reference code: gvds/sds12 and gvds/sds14 (carved objects), decomp/
(disassembled Services 11.2 configurations), sds12/ and sds14/ (the CDs' files)."""
import collections, hashlib, os, re, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'docs', 'audit', 'functions')
STATUSES = ('todo', 'match', 'fixed', 'differs', 'glue', 'scope')
COMPARED = ('match', 'fixed', 'differs')


def sparc_print(words, relocated):
    """Two prints of a function: its instructions without the addresses in them, and what stays
    the same when another compiler makes them (calls, conditional branches, constants compared
    or loaded)."""
    out, high = [], set()
    calls, branches, constants = 0, 0, set()
    for i, w in enumerate(words):
        op, rd, op2, op3, rs1 = w >> 30, w >> 25 & 31, w >> 22 & 7, w >> 19 & 63, w >> 14 & 31
        if op == 1:
            w = 1 << 30
            calls += 1
        elif op == 0:
            branches += op2 == 2 and rd & 15 not in (0, 8)
            if op2 == 4:
                high.add(rd)
                w &= 0xFFC00000
        elif i in relocated or (w >> 13 & 1 and rs1 in high):
            w &= 0xFFFFE000
        elif op == 2 and op3 == 0x38:
            calls += rd == 15
        elif op == 2 and w >> 13 & 1 and rs1 not in (14, 30) and (op3 == 0x14 or rs1 == 0) and 1 < w & 0x1FFF < 0x1000:
            constants.add(w & 0x1FFF)
        out.append(w)
    while out and out[-1] == 0x01000000:
        out.pop()
    exact = hashlib.sha1(struct.pack('>%dI' % len(out), *out)).hexdigest()
    return exact, (calls, branches, frozenset(constants))


def both(a, b):
    """The prints of a procedure and of a body that follows it, together."""
    return hashlib.sha1((a[0] + b[0]).encode()).hexdigest(), (a[1][0] + b[1][0], a[1][1] + b[1][1], a[1][2] | b[1][2])


def elf_functions(path):
    """[(address, name, print)] of an ELF SPARC object or program."""
    b = open(path, 'rb').read()
    shoff, n = struct.unpack('>I', b[32:36])[0], struct.unpack('>H', b[48:50])[0]
    secs = [struct.unpack('>10I', b[shoff + 40 * i:shoff + 40 * i + 40]) for i in range(n)]
    code = {i for i, s in enumerate(secs) if s[1] == 1 and s[2] & 4}
    relocated, found = {i: set() for i in code}, {i: [] for i in code}
    for s in secs:
        if s[1] == 4 and s[7] in code:
            for o in range(s[4], s[4] + s[5], 12):
                relocated[s[7]].add(struct.unpack('>I', b[o:o + 4])[0])
        if s[1] == 2:
            names = secs[s[6]][4]
            for o in range(s[4], s[4] + s[5], 16):
                name, value, _, info, _, sec = struct.unpack('>IIIBBH', b[o:o + 16])
                if sec in code and info & 15 in (0, 2) and name:
                    e = b.index(b'\0', names + name)
                    found[sec].append((value, b[names + name:e].decode('latin1')))
    for sec, f in found.items():
        s = secs[sec]
        yield from cut(f, b[s[4]:s[4] + s[5]], s[3], relocated[sec])


def aout_functions(path):
    """The same of a SunOS a.out object or program; a stripped one is cut where procedures begin,
    and takes its names from <program>-sds12.names beside this tool."""
    b = open(path, 'rb').read()
    magic, text, data, _, syms, _, tr, dr = struct.unpack('>8I', b[:32])
    # A paged program's text starts with the header, at address 0x2000.
    at, base = (0, 0x2000) if magic & 0xFFFF == 0x10B else (32, 0)
    start = at + text + data + tr + dr
    strings, relocated, found = start + syms, set(), []
    for o in range(at + text + data, at + text + data + tr, 12):
        relocated.add(struct.unpack('>I', b[o:o + 4])[0])
    for o in range(start, strings, 12):
        name, kind, _, _, value = struct.unpack('>IBbHI', b[o:o + 12])
        if kind & 0xFE == 4:
            s = b[strings + name:b.index(b'\0', strings + name)].decode('latin1')
            if s.startswith('_'):
                found.append((value, s[1:]))
    if not syms:
        names = os.path.join(HERE, os.path.basename(path) + '-sds12.names')
        if os.path.exists(names):
            lines = (line.split() for line in open(names) if line[0] != '#')
            found = [(int(a, 16), name) for a, name in lines]
        named = {a for a, _ in found}
        for o in range(at, at + text, 4):
            # `save %sp, -n, %sp`, or for a frame too large for that `sethi; add; save %sp, %g1, %sp`.
            word = struct.unpack('>I', b[o:o + 4])[0]
            if word == 0x9DE38001:
                o -= 8
            elif word >> 13 != 0x9DE3A000 >> 13:
                continue
            if base + o - at not in named:
                found.append((base + o - at, f'sub_{base + o - at:x}'))
    yield from cut(found, b[at:at + text], base, relocated)


def cut(found, text, base, relocated):
    found = sorted(set(found))
    ends = [a for a, _ in found[1:]] + [base + len(text)]
    for (a, name), end in zip(found, ends):
        code = text[a - base:end - base]
        words = struct.unpack('>%dI' % (len(code) // 4), code[:len(code) // 4 * 4])
        # Relocations count from the section's start in an object (base 0).
        yield a, name, sparc_print(words, {(r - a) // 4 for r in relocated if a <= r < end})


def by_module(functions):
    """GVX objects end each module with XR_install_<Module>; its procedures come before.
    NoName_* are the bodies and catch phrases of the procedure they follow, XR_* the run-time's."""
    waiting = []
    for _, name, p in functions:
        m = re.match(r'XR_install_(.*)', name)
        if m:
            for w in waiting:
                yield f'{m[1]}.{w[0]}', w[1]
            waiting = []
        elif name.startswith('NoName_') and waiting:
            waiting[-1][1] = both(waiting[-1][1], p)
        elif not name.startswith(('XR_', 'NoName_')):
            waiting.append([name, p])


def clean(name):
    """GVX procedure names end in a number the compiler gave them, which moves between releases."""
    return re.sub(r'_P\d+(_text_\w+)?$', '', name)


def merge(units):
    """{unit: [(name, print)]} -> [(name, copies)], one row for each different code.  `~` marks a
    copy another compiler made: the same calls, branches and constants in another order."""
    rows, at, known = [], {}, {}
    for unit, functions in units.items():
        seen = {}
        for name, p in functions:
            if name.startswith('sub_'):
                # A stripped program's: the one named function with this print, if there is one.
                same = known.get(p[0]) or known.get(p[1]) or set()
                if len(same) == 1:
                    row = rows[next(iter(same))]
                    if not any(c.rstrip('~') == unit for c in row[1]):
                        row[1].append(unit + '~')
                    continue
                name = f'{name}@{unit}'
            k = seen[name] = seen.get(name, 0) + 1
            full = name if k == 1 else f'{name}#{k}'
            here = at.setdefault(full, [])
            row, mark = next(((r, '') for q, r in here if q[0] == p[0]), None) or next(((r, '~') for q, r in here if q[1] == p[1]), (None, ''))
            if row is None:
                row = len(rows)
                here.append((p, row))
                rows.append([full if len(here) == 1 else f'{full}@{unit}', []])
            rows[row][1].append(unit + mark)
            for q in (p[0], p[1]):
                if q is p[0] or p[1][0] + p[1][1] + len(p[1][2]) > 6:
                    known.setdefault(q, set()).add(row)
    return rows


# SDS programs by what they do.
UNIX = {
    'filing': ['fileservice/p10.v5', 'fileservice/p10.v4', 'fileservice/fsadm5', 'fileservice/fsadmin5'],
    'clearinghouse-client': ['scsx/px2.v2', 'scsx/logon', 'scsx/Register', 'scsx/ValidateName', 'scsx/getXNSinfo'],
    'gap': ['gapbase/p3.v3'],
    'executive': ['scsx/58adm', 'scsx/58get', 'scsx/58set', 'scsx/58del', 'scsx/rprofile', 'scsx/fixval', 'scsx/VCSU', 'scsx/VCSR', 'scsx/VCSV', 'scsx/vcs_cleanup', 'scsx/GetChoiceSH', 'scsx/GetYesNoSH', 'scsx/GetNSNameSH', 'scsx/GetTextSH', 'scsx/GetDecimalSH', 'scsx/sread', 'scsx/aread', 'scsx/Convert', 'scsx/XCToISO', 'scsx/CatPrints', 'scsx/ShowTime', 'docsvs/setty'],
    'genesis': ['sdsbase/init_genesis'],
    'logwatch': ['docsvs/p32.v1', 'docsvs/p2552.v1'],
    'time': ['usrxns/xnstime', 'usrxns/xnstime.svr', 'usrxns/xnstime.ws'],
    'mail': ['MailGV2Unix/gvxsend', 'MailGV2Unix/gvxscan', 'MailGV2Unix/gvxdecode'],
    'transport': ['etcxns/xnsstart', 'etcxns/tihelper', 'etcxns/courmux', 'etcxns/pexti', 'etcxns/pextim_xpe', 'etcxns/xecho_xr', 'etcxns/xpe_xr', 'etcxns/xr', 'etcxns/xs_xr', 'etcxns/spcp_tcp', 'etcxns/nulls', 'etcxns/xnshelper', 'etcxns/xnsdrv.o'],
}

# Services 11.2 (sub)configurations by the service they belong to; the rest are the server's.
SERVICES11 = {
    'Clearinghouse': ['CHServer', 'CHExtInterface', 'Objects', 'RestartAndOrConvertDB', 'SupportUtilities', 'VMConfig', 'ClearinghouseSDF', 'CHSAnnouncer'],
    'Authentication': ['AuthServer'],
    'Mail': ['MSCommandConfig', 'MSTransportConfig', 'ProtocolConfig', 'MailStubConfig'],
    'Mail Gateway': ['MailGatewayConfig', 'P1P2Config'],
    'Server': ['LogConfig', 'RealImpl', 'StartServiceBcds', 'ClientOpsConfig', 'SelfRegConfig', 'UserProfileConfig', 'ServicesErrorConfig', 'ServicesBaseConfig', 'ServicesPFSupportConfig', 'SCSKernelConfig', 'SCSComSoftConfig', 'BWSComSoftConfig', 'MessageConfig', 'NetMgtServiceConfig', 'NetMgtClientConfig', 'IndexConfig', 'LockConfig', 'PFConfig'],
    'External Communication': ['ECServiceConfig', 'ExternalCommunicationSDF', 'RS232CCommon', 'CIUMultiRS232CHeads', 'CIURS232CHeadsDLion'],
    'Internetwork Routing': ['CommSvcComSoft', 'InrConfig'],
    'Server Monitor': ['SMServiceConfig', 'ServerMonitorConfig', 'ServerMonitorSDF'],
    'Librarian': ['LibrarianService', 'LibrarianSDF'],
    'ESR': ['ESRConfig'],
    'Remote System Administration': ['GreeterConfig', 'GateService', 'GateStubConfig'],
    'Test': ['DiagnosticsConfig'],
    'Pilot': ['BasicHeadsTriDLion', 'ServicesPilotConfig'],
    'Executive': ['NSExecConfig', 'NSTTYConfig', 'NSRemoteExecConfig', 'NSStringConfig', 'NSStringConvertConfig'],
    'Time': ['NSTimeServerImpl'],
    'Clients': ['CHStub', 'AuthStub', 'Filing5Stub', 'NSFilingCommonConfig', 'NSFilingConfig', 'NSFilingDistributedConfig', 'NSFilingRemoteConfig', 'NSStubsConfig', 'CredentialsCache', 'TomStub'],
    'File Service': ['BasicFileConfig', 'CopyVolumeConfig', 'ScavOpsConfig', 'NSVolumeSupport'],
    'Boot': ['FloppyImpl'],
}
# Services 11.0, the only release here whose File, PC File and Print Services are at hand.
SERVICES110 = {
    'File Service': ['FileServiceConfig', 'FSCommonConfig', 'FileSDF'],
    'PC File Service': ['PCFileServiceConfig', 'PCFileOpsConfig', 'PCProtocolConfig', 'PCFileSDF'],
    'Print Service': ['PrintServiceConfig', 'PSRasterConfig', 'DecompressorsConfig', 'PrintSDF'],
    'Interpress': ['IPKernelConfig'],
    'Printer Engines': ['RavenConfig', 'BansheeConfig'],
    'Foreign Gateway': ['FGAService', 'FGASDF', 'HDLCConfig'],
    'Mail Service': ['MailSDF', 'MSStarter', 'MailStubConfig'],
    'Clearinghouse and Mail': ['DistSvcConfig'],
    'Communication': ['RS232CCommon', 'CommSvcComSoft', 'CIUMultiRS232CHeads', 'CIURS232CHeadsDLion'],
    'ESR': ['ESRConfig'],
    'System': ['BackstopBody', 'BasicHeadsDLion'],
    # Not Services but the 8010's own tests, on floppies beside them: compared with Dunnock's 8010.
    'Disk Diagnostics': ['RigidDiskDiagnostics'],
    'Earlier Disk Diagnostics': ['EarlierDiskDiagnostics'],
    # The germs: Pilot's boot loader for the 8010, with and without the network, and an earlier one.
    'Boot Loader': ['NetworkGerm', 'OtherGerms'],
    'Earlier Boot Loader': ['EarlierGerm'],
}


def mesa_functions(path):
    """The functions of a disassembled configuration: module, entry, and the code without addresses."""
    module, name, code = None, None, []
    for line in open(path, errors='replace'):
        m = re.match(r'-- (?!code)(\S+)  \(', line)
        n = re.match(r'entry (\d+):', line)
        if (m or n) and name:
            yield module, name, tuple(code)
            name = None
        if m:
            module = m[1]
        elif n and module:
            name, code = n[1], []
        elif name and (i := re.match(r' +[0-9a-f]+: (?:[0-9a-f]{2} )*[0-9a-f]{2}\s+(\S.*)$', line)):
            code.append(re.sub(r'-> 0x[0-9a-f]+', '->', ' '.join(i[1].split())))
    if name:
        yield module, name, tuple(code)


def read(path):
    if not os.path.exists(path):
        return {}
    rows = (line.rstrip('\n').split('\t') for line in open(path) if line.strip() and line[0] != '#')
    return {r[0]: r for r in rows}


def write(name, rows):
    with open(os.path.join(OUT, name + '.tsv'), 'w') as f:
        f.write('# function\tcopies\tstatus\tnote\n')
        for r in rows:
            f.write('\t'.join(r) + '\n')


def scan(ref):
    os.makedirs(OUT, exist_ok=True)

    def keep(name, rows):
        have = read(os.path.join(OUT, name + '.tsv'))
        out = []
        for fn, copies in rows:
            _, _, status, note = have.get(fn) or (fn, '', 'todo', '')
            out.append([fn, copies, status, note])
        write(name, out)

    apps = sorted(os.listdir(os.path.join(ref, 'gvds', 'sds14')))
    for app in apps:
        units = {}
        for release, reader in (('sds14', elf_functions), ('sds12', aout_functions)):
            d = os.path.join(ref, 'gvds', release, app)
            fs = []
            for o in sorted(os.listdir(d)) if os.path.isdir(d) else []:
                if o.endswith('.o'):
                    fs += [(clean(n), p) for n, p in by_module(reader(os.path.join(d, o)))]
            if fs:
                units[release] = fs
        name = re.sub('distributed-services-', '', app.lower().replace('_', '-'))
        keep('gvds-' + name, [(n, ','.join(c)) for n, c in merge(units)])

    # GVX's own printing, which is not one of the Distributed Services: the print queue and job
    # control (`pr14core`, objects cut from the Printing CD's core) and its three applications.
    units, printing = {}, os.path.join(ref, 'gvds', 'pr14in')
    for app in ['core'] + sorted(os.listdir(printing)):
        d = os.path.join(ref, 'gvds', 'pr14core') if app == 'core' else os.path.join(printing, app)
        units[app] = [(clean(n), p) for o in sorted(os.listdir(d)) if o.endswith('.o') for n, p in by_module(elf_functions(os.path.join(d, o)))]
    keep('gvx-printing', [(n, ','.join(c)) for n, c in merge(units)])

    for area, programs in UNIX.items():
        units = {}
        for release, root, reader in (('', 'sds14/installdir.Solaris', elf_functions), ('sds12:', 'sds12/installdir', aout_functions)):
            for p in programs:
                path = os.path.join(ref, root, p)
                if os.path.exists(path) and open(path, 'rb').read(2) != b'#!':
                    units[release + os.path.basename(p)] = [(n, q) for _, n, q in reader(path)]
        rows = [[n, ','.join(c)] for n, c in merge(units)]
        keep('unix-' + area, rows)

    service = {config: s for s, configs in SERVICES11.items() for config in configs}
    found = {}
    for d in sorted(os.listdir(os.path.join(ref, 'decomp'))):
        info = os.path.join(ref, 'decomp', d, 'info.txt')
        # The Adobe Service's code is on XDE's project management floppies.
        adobe = d == 'xde5-AdobeService'
        if not (d.startswith('svc11-') or adobe) or not os.path.exists(info):
            continue
        config = d.split('-', 1)[1]
        place = {}
        for line in open(info):
            m = re.match(r'\s+gfi\s+\d+ (\S+)(?: in (\S+))?\s+file .*entries (\d+)', line)
            if m:
                sub = m[2] or config
                place[m[1]] = service.get(sub) or service.get(config) or 'Server'
        module = None
        for line in open(os.path.join(ref, 'decomp', d, 'all.dis'), errors='replace'):
            m = re.match(r'-- (\S+)  \(', line)
            if m:
                module = m[1]
            m = re.match(r'entry (\d+):', line)
            if m and module:
                area = 'xde5-adobe' if adobe else 'services11-' + place.get(module, 'Server').lower().replace(' ', '-')
                found.setdefault(area, {}).setdefault(f'{module}.{m[1]}', set()).add(config)
    decomp = os.path.join(ref, 'decomp')
    later = {(m, code) for d in os.listdir(decomp) if d.startswith('svc11-') for m, _, code in mesa_functions(os.path.join(decomp, d, 'all.dis'))}
    for area, configs in SERVICES110.items():
        for config in configs:
            for m, n, code in mesa_functions(os.path.join(decomp, 'svc110-' + config, 'all.dis')):
                if (m, code) not in later:
                    found.setdefault('services110-' + area.lower().replace(' ', '-'), {}).setdefault(f'{m}.{n}', set()).add(config)
    for area, fns in sorted(found.items()):
        keep(area, [(n, ','.join(sorted(c))) for n, c in fns.items()])


def grouped(rows):
    """The compared functions whose note another function has too: judged together, not each by itself."""
    notes = collections.Counter((r[2], r[3]) for r in rows)
    return [r for r in rows if r[2] in COMPARED and notes[(r[2], r[3])] > 1]


def count():
    rows = []
    for f in sorted(os.listdir(OUT)):
        if f.endswith('.tsv'):
            n = dict.fromkeys(STATUSES, 0)
            lines = list(read(os.path.join(OUT, f)).values())
            for r in lines:
                n[r[2]] += 1
            n['grouped'] = len(grouped(lines))
            rows.append((f, n))
    path = os.path.join(OUT, 'README.md')
    head = open(path).read().split('<!-- count -->')[0] if os.path.exists(path) else ''
    total = {s: sum(n[s] for _, n in rows) for s in (*STATUSES, 'grouped')}
    with open(path, 'w') as f:
        f.write(head + '<!-- count -->\n')
        everything = sum(total[s] for s in STATUSES)
        alone = sum(total[s] for s in COMPARED) - total['grouped']
        f.write(f'**{alone} of {everything - total["glue"] - total["scope"]} functions compared by themselves. {total["grouped"]} more were judged in groups '
                f'and are to be gone back over, {total["todo"]} are left; {total["glue"]} are glue and {total["scope"]} out of scope.**\n\n')
        f.write('| Ledger | Functions | Left | In groups | Match | Fixed | Differs | Glue | Out of scope |\n|---|---|---|---|---|---|---|---|---|\n')
        for name, n in rows + [('Total', total)]:
            link = name if name == 'Total' else f'[{name[:-4]}]({name})'
            f.write(f'| {link} | {sum(n[s] for s in STATUSES)} | {n["todo"]} | {n["grouped"]} | {n["match"]} | {n["fixed"]} | {n["differs"]} | {n["glue"]} | {n["scope"]} |\n')
    print(f'{alone} compared by themselves, {total["grouped"]} in groups, {total["todo"]} left, {total["glue"]} glue, {total["scope"]} out of scope')


def set_status(name, status, args):
    if status not in STATUSES:
        sys.exit(f'status is one of {", ".join(STATUSES)}')
    k = args.index('--') if '--' in args else len(args)
    names, note = args[:k], ' '.join(args[k + 1:])
    if not note and status != 'todo':
        sys.exit('say what was compared, after --')
    if status in COMPARED and (len(names) != 1 or names[0].endswith('*')):
        sys.exit('one function at a time, with a note of its own')
    path = os.path.join(OUT, name + '.tsv')
    rows = read(path)
    for n in names:
        hits = [r for r in rows if r == n or (n.endswith('*') and r.startswith(n[:-1]))]
        if not hits:
            sys.exit(f'no function {n}')
        for h in hits:
            if not (n.endswith('*') and rows[h][2] != 'todo'):
                rows[h][2:] = [status, note]
    write(name, rows.values())
    count()


if __name__ == '__main__':
    match sys.argv[1:]:
        case ['scan', ref]:
            scan(ref)
            count()
        case ['set', name, status, *args]:
            set_status(name, status, args)
        case ['count']:
            count()
        case ['next', name, *n]:
            todo = [r for r in read(os.path.join(OUT, name + '.tsv')).values() if r[2] == 'todo']
            for r in todo[:int(n[0]) if n else 20]:
                print('\t'.join(r))
        case ['grouped', name, *n]:
            for r in grouped(list(read(os.path.join(OUT, name + '.tsv')).values()))[:int(n[0]) if n else 20]:
                print('\t'.join(r))
        case _:
            sys.exit(__doc__)
