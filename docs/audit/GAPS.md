# What is left to check (2026-12-20, updated at the end of the day)

**Since 2026-12-21 the measure is the function, not the module**: every function of the reference code
has a line in [functions/](functions/README.md), with what comparing it with Drongo gave. A module
called "checked" or "read" below has been looked at, not compared function by function.

An honest count of how much of the reference code has been compared with Drongo, so the sweep can be
resumed and its progress measured. The per-module lists are in
[../coverage/services11-modules.md](../coverage/services11-modules.md),
[../coverage/sds-programs.md](../coverage/sds-programs.md) and
[../coverage/gvds-modules.md](../coverage/gvds-modules.md), all written from
[../coverage/status.tsv](../coverage/status.tsv).

## 1. COVERAGE.md rows

421 table rows: 357 **done**, 17 **checked**, 13 **served**, 7 **not served**, 6 **n/a**, 3 **out of scope**,
1 **read**, 17 headers or source descriptions.

"Done" is weaker than it sounds: only about 66 of the done rows cite the reference code they were compared
with. The other ~290 were done from the manuals (Services 10 booklets, release documents) or from
behaviour observed with a client, and have not been held against the decompiled code. Whole groups are
manual-only: Adobe (22 rows), RBS (12), CMS (10), External Mail Gateway (9), Communication Services
messages (6), 850/860 (4), ITS (4).

Rows that are not done or checked:

| Row | State |
|---|---|
| 16 Clearinghouse internal | not served (replication between clearinghouses) |
| 142 Clearinghouse network management | not served (CHPolicy remote control; read) |
| 49 Remote line monitor | not served (decoded) |
| 50/51 Diagnostics | echo tests and counters served (`src/xns/diagnostics.rs`); no RS-232-C or dialer tests |
| 35 TomP | not served (decoded) |
| 30 Network Management 10-17, 31, 32 | not served |
| Courier programs found only in records | not read |
| Executive help for each command (`MSHelpImpl` and the other services' help files) | not served |
| Executive broadcasts ("MS: Backup started") | not served |
| Drawer and volume changes while the Pup services run | the Pup file servers read their folders as they start, so the services go back on the network and open transport connections drop (Filing sessions and open files stay); without Pup nothing drops |
| Validate Desktops (Services 11.2 profile entry; "Validating User Desktops ..." at Online Volume) | not served |
| Printers added or deleted, the ITS address and the boot profile changed | the services go back on the network, dropping open connections |
| SDS 14 Executive differences | not followed, deliberately |
| Copy Container, Deactivate, Display Bad Page Table, Retrieve Remote Files, Scavenge Volume | n/a |
| List/Set/Show Software Options | out of scope (owner) |

## 2. Source coverage

| Source | Units | Checked | Read | Open |
|---|---|---|---|---|
| Services 11.2 (disassembled BCD modules) | 697 modules | 67 | 209 (+371 n/a) | 50 (on main; branches claude/audit-sweep-net and -rest close most of them) |
| SDS 12/14 UNIX programs (functions) | 4037 functions | 736 | 188 (+3106 n/a) | 0 |
| SDS 14 GVDS (named modules) | 197 modules, ~4300 procedures | 24 | 105 (+68 n/a) | 0 |
| PARC Courier `.cr` | 8 specs | CHOps3, Authentication2 compared procedure by procedure; Filing5, Printing3, MailTransport5, Inbasket2, Time2, CHACLOps1 compared earlier at the argument/result level | | |
| GlobalView 2.3 sources | client side and the Interpress interpreter | swept module by module, not function by function: [gv23-sources.md](gv23-sources.md) | | |

Services 11.2 by service (checked/total): Authentication 2/4, Boot 0/5, Clearinghouse 5/71, Clients 1/58,
ESR 5/7, Executive 1/38, External Communication 7/127, File Service 0/18, Internetwork Routing 0/7,
Librarian 0/15, Mail 6/51, Mail Gateway 0/37, Pilot 0/115 (mostly n/a: the Pilot kernel), Remote System
Administration 0/8, Server 7/99, Server Monitor 2/12, Test 0/22, Time 1/3.

SDS programs: Filing p10.v5 36/1092 and p10.v4 36/1091, fsadm5 11/1008, GAP p3.v3 1/52, scsx-58adm 4/318,
init_genesis 0/29, gvxsend 0/111, gvxdecode 0/23, xnshelper 0/313. Much of these is UNIX plumbing and will
be n/a once looked at, but that has not been done yet.

GVDS by application: Clearinghouse 7/44, Common Software 6/74, Print 0/38, SE Core 0/31, Time 1/4,
Network Initialization 0/3, Adjust Time Tool 0/2. GVDS Mail is only a starter; SDS 14 mail is on the UNIX
side (MailGV2Unix, not in the archives here).

After the first sweep (Clearinghouse, Filing 5/4, Print, Time, Common Software, SE Core, Genesis), every GVDS
module and nearly all of the Filing servers have a status. "Read" still means the behaviour was noted but not
held to a test; a read module can still hide a difference. The open work is now the Services 11.2 modules
and the rest of the SDS programs (fsadm5's own functions, scsx-58adm, xnshelper, gvxsend).

## 3. Read but not built or tested

Program 16 (CH replication), 142, 49, 35, 30 procedures 10-17/31/32,
IRS (140) reports, LogWatch as SDS serves it
natively (p32.v1, in no archive here), ECS port types for the later host families, the Mail Service's
message file words.

## 4. Known differences that are not deliberate

Everything in section 3, plus whatever the open modules above hold: until a module is read, Drongo is not
known to match it.

Accented, Greek and Cyrillic letters: names, passwords and patterns compare as XChar does (`xns::xchar`). File
names (Filing), mail and the other databases still fold ASCII only. Accented text typed at the Executive or in the
manager is not turned into Xerox character codes, so such a name or password does not match the one a workstation
sends.

Registering in another Clearinghouse: a Services server enters itself and its services in the Clearinghouse that
serves its domain, wherever that runs, with the administrator's credentials (`SelfRegImpl`). Drongo enters them in its
own only. A Drongo that serves files, mail or printing in a domain kept by another server must be entered there by
hand, and strong credentials issued there for it do not work, as it does not know the key.

Groups on another Clearinghouse: IsMember and access lists look into subgroups of Drongo's own domains only. The
reference asks the other server (CHIsMemberClosureImpl.ProcessName), so a member who is only in a group kept
elsewhere is not admitted here. For the same reason a domain kept elsewhere is noSuchDomain, not wrongServer.

X.400: the Services 11.2 Mail Gateway also carries mail to X.400 partners (P1 and P2 over a reliable transfer,
OSI transport and X.25) and has the operator commands for it: Add, Change, Delete, List and Show Partner, Add,
Delete and Show Message Domain, Add, Change, Delete and Show Mail Gateway Info, Change Code Name and Observe
Gateway Log. Drongo has the Mail Service 10.0 booklet's Foreign Gateway and Foreign Domain commands and only
gateways between Xerox networks.
