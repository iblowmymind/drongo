# drongo

A Xerox network services server for modern platforms. Drongo is the
"Services" machine of a Xerox internet: the Clearinghouse,
Authentication, File, Print, Mail, External Communication, Boot, Time and
Internetwork Routing services, Remote System Administration, and the Pup
services (FTP, Leaf, Grapevine, name and time lookup, EFTP boot) that
Xerox workstations from the Alto to GlobalView expect to find on their
Ethernet.

It aims to be the real thing in behaviour, not just in protocol: the
Services Executive takes the commands and syntax of Xerox Services 10 and
11, and the services are checked against the decompiled code of the
Services 11.2 and SDS 12/14 servers (see [How it is checked](#how-it-is-checked)).

It runs on its own, and it is also the network side of the
[Dunnock](https://github.com/iblowmymind/dunnock) emulator, which bundles
it.

## Who it serves

| Client | Uses |
|---|---|
| 8010 Star (OS 5.x) and 6085 ViewPoint 1.x/2.0 | Clearinghouse 2, Authentication 1, Filing 4/5, Printing 3, Mail Transport 4/5 and Inbasket 1/2, Time, Boot, GAP 2/3 (Remote System Administration, terminal emulation) |
| ViewPoint 3.x, GlobalView, GVWin, XDE | the same, with Filing 5/6 and Authentication 2 (strong credentials) |
| Interlisp-D, Mesa XDE, Cedar | Clearinghouse, Authentication, Filing, Printing, Mail; Pup FTP, Leaf and Grapevine |
| Alto, Dolphin, Dorado (Alto mode) | Pup FTP, Leaf, Grapevine mail, name and time lookup, EFTP and Pup boot |

Drongo is not yet tested end to end against all of these; that testing
is under way. What has been compared with real code is listed in
[docs/COVERAGE.md](docs/COVERAGE.md).

## Building

```
cargo build --release
```

This builds two programs, `drongo` (the server) and `drongo-executive`
(a client for its Executive). The only native dependency is optional: to
put the server on a real Ethernet, libpcap (Linux, macOS) or Npcap
(Windows) is loaded when it is first needed.

Prebuilt archives are on the
[Releases](https://github.com/iblowmymind/drongo/releases) page for
Windows x64, macOS (universal), Linux x64 and Linux arm64: the server
(`drongo-server-…`) and the Drongo Manager (`drongo-manager-…`, an app
on macOS). `nightly` is rebuilt from every commit to main that passes
CI; each `vX.Y.Z` tag is a release of its own. The Executive client is
not in them: any Telnet client reaches the Executive.

## First run: genesis

```
drongo <prefix>
```

`<prefix>` is a folder that holds everything the server is. A new or
empty prefix has no name and no network yet, so the server first runs
genesis, as a new Services server does at its first boot. At a terminal
it asks for:

- the **network number**, in any form Services or SDS take: decimal
  (`1510`), Xerox groups of three digits (`1-510`), hexadecimal (`5E6H`,
  `0x5e6`) or octal (`2746B`);
- the server's **name** (`Server:Domain:Organization`) and description;
- the **first administrator**: their name, password (shown as stars),
  description and "home" File Service.

Genesis makes the organization and domain, registers the administrator
on both administrator lists, and records their home File Service. It
makes nothing else: no volume, no printer, and every service is off. As
on a new Services server, an administrator logs on, enables, and sets up
each one (Create Volume and Online Volume in the File context, Add
Printer in Print, Start Service for each service). Without a terminal, `drongo` prints a one-time setup
token, and genesis is done over the management API (`genesis.run`), as
the Drongo Manager does.

After genesis the server starts. By default it

- hosts a NetHub at `localhost:3333` for emulated workstations to join;
- takes Services Executives over Telnet at `localhost:3334`;
- takes management API calls at `http://localhost:3335/rpc`;
- takes terminals for the Interactive Terminal Service at `telnet localhost 3336` (while that service is started);
- runs its own Executive on the terminal it was started from (Ctrl-\
  stops the server).

`drongo <prefix> --interrupt` starts with no service running, as
Interrupt before running services does on a Services server.

## The prefix

```
config.db         profile, active services, management tokens, server log
secret.key        the key that seals passwords and keys in chs/config.db
chs/config.db     the Clearinghouse: every object, property and key
fs/config.db      volumes, file drawers and their access lists
fs/<volume>/      each volume's drawers and files
print/config.db   printers and documents
print/<printer>/  fnt/ (Interpress fonts), spool/, hist/ (printed PDFs)
mail/             mailboxes and messages
ecs/config.db     RS-232-C ports
irs/config.db     Internetwork Routing Service circuits
sms/config.db     Server Monitor Service: monitored servers, who is told
its/config.db     Interactive Terminal Service: resources, name, profiles of users without an ITS User Profiles drawer
rbs/config.db     Remote Batch Service: name, RS-232-C port and communication partners
gws/config.db     850/860 Gateway Service: name, mail clerk and port
cms/config.db     Communications Monitoring Service: name and monitoring profile
lib/config.db     Librarian Service databases' settings and property atoms; lib/<database>.db their libjects
adobe/config.db   Adobe Service AR systems: descriptions, parameters, accelerators, update lists, default .user files
boot/             the Boot Service's working directory, BootService.profile
time/  log/       the Time Service's state, the server log files
trace/            trace control files (EXEC, COURIER) and the started traces' output, as SDS 14 keeps them
```

A file drawer is an ordinary folder: files put in it from the host show
up on the workstations, and files filed from a workstation can be opened
on the host. Xerox attributes the host cannot hold (names with `/`,
versions, types, access lists) are kept beside the files in
`.xns-attributes`. Passwords and strong keys are encrypted with the
prefix's `secret.key`.

## The services

| Service | What it does |
|---|---|
| Clearinghouse | Names of users, groups, servers, printers and every other object, with their properties; read-write and saved as it changes. Locates services for workstations by expanding-ring broadcast. |
| Authentication | Simple and strong credentials for every service. |
| File Service | Filing 4, 5 and 6: volumes, file drawers, folders, versions, access lists per file, serialize and deserialize, byte ranges; backup and restore. |
| Print Service | Printing 3: Interpress masters rendered through an emulated Xerox 4045 laser printer, or a Xerox 4850 highlight color printer with red, green or blue toner, kept as PDFs. Interpress printer fonts can be installed per printer. A printer can instead be a Formatting Print Service that forwards its documents to a Target Print Service on another server. |
| Mail Service | Mail Transport and Inbasket: posting, delivery, mailboxes, distribution lists. The External Mail Gateway carries mail for foreign domains to other gateways in calling intervals (a phone number is `host:port`). |
| External Communication Service | RS-232-C ports a workstation's terminal emulator reaches through GAP; a port can be a bridge to a TCP host (Telnet). Dial-in ports take Telnet callers at their own address and greet them with the Services Greeter (Interactive Terminal Service or Services Executive). Host emulation: IBM 3270 (SNA and BSC), Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50 hosts with their emulated controllers; a 3270 device session goes to the host's TN3270 server. |
| Remote System Administration | The Services Executive over GAP, from a workstation's terminal emulator. |
| Boot Service | Network booting and network installation for the 8010 and 6085 (Pilot boot files, microcode, germs; floppies read in place). |
| Time Service | The time, zone and daylight-saving days. |
| Server Monitor Service | Polls other servers and mails their administrators when one goes down or comes back. |
| Interactive Terminal Service | Mail, filing (with XModem) and printing for plain terminals, over Telnet at the ITS Address (default port 3336) or GAP. |
| Remote Batch Service | Jobs between file drawers and an IBM host as a 2770, 2780 or 3780 over bisync, the line a TCP connection as Hercules' 2703 BSC adapter carries it. |
| 850/860 Gateway Service | Dial-in mail for Xerox 850 and 860 word processors over bisync: documents go to a mail clerk, polls fetch a user's mail. |
| Communications Monitoring Service | Logs what crosses one RS-232-C line (ECS ports, the RBS/GWS local port) in HEX, octal, ASCII or EBCDIC, with auto-logging to a file drawer. |
| Librarian Service | Databases of libjects (the files XDE's Librarian checks out and in): readers, writers, authentication level, Clearinghouse registration, backup to and recovery from a file drawer; its Courier program (20) for LibrarianTool's query, check-out, check-in, create and destroy. |
| Adobe Service | Action-request databases for XDE's Adobe tools: system descriptions in the administrator's guide's syntax, submit numbers, accelerators rebuilt from the AR files on a File Service, field-list changes that edit every AR, backup and restore, Clearinghouse registration; its Courier program (75) with the XDE service's own layouts. |
| Internetwork Routing Service | Joins networks: circuits between Drongo servers over TCP, routing information every 30 seconds. |
| Pup | FTP, Leaf, Grapevine mail, name and time lookup, EFTP and Pup boot for the Alto, Dolphin and Dorado. |

Each service can be turned on or off (Activate Service, Deactivate
Service, Start Service, Stop Service).

## Attaching to a network

Change Profile, Network section:

- **Host NetHub** (the default): the server hosts a NetHub that
  emulators join.
- **Join NetHub**: the server joins another NetHub, such as Dunnock's.
- **Ethernet Adapter**: the server sends and receives real Ethernet
  frames through libpcap or Npcap, to reach real Xerox hardware.

The Internetwork Routing Service joins a server's network to others.
Add Circuit at one server with a line that answers (`:4100`) and at the
other with a line that calls it (`host:4100`); workstations on either
network then reach the services and workstations on the other.

## The Services Executive

The Executive takes the commands of the Xerox Services 10/11 Executive
with the same syntax and the same line editing: `?` lists what can be
typed next, SPACE completes a word, and every service has its context
(`CHS>`, `FS>`, `PS>`, `MS>`, `ECS>`, `BS>`, `IRS>`, `SMS>`, `ITS>`, `RBS>`, `GWS>`, `CMS>`, `LS>`). Logon, Enable,
List Services, Change Profile, Add User, List Volumes, Backup File
System and the rest work as their manuals describe. Commands Drongo adds
for an emulated server, such as Insert Floppy and Add Management Token,
are named and phrased in the same style. The server commands SDS 14
added (Start, Stop, List and Delete Trace, Show Server, Unregister
Server) are there with SDS's words.

```
drongo-executive host:port
```

connects to a server's Executive (any Telnet client works too). From a
workstation, Remote System Administration reaches it over GAP, and
Dunnock opens it in a console window.

## The management API

JSON-RPC 2.0 over HTTP, `POST /rpc`, with a bearer token:

```
curl -H "Authorization: Bearer drongo-…" \
     -d '{"jsonrpc":"2.0","id":1,"method":"services.list"}' \
     http://localhost:3335/rpc
```

Make a token with Add Management Token at the Executive, or with
`drongo <prefix> --add-token <name> <read|operate|admin>`. Its secret is
shown once; the prefix keeps only its hash. A token's scope bounds what
it may call: `read` sees everything, `operate` also runs, starts and
stops services and cancels print jobs, and `admin` also changes the
profile, the Clearinghouse, volumes, ports and tokens and runs Executive
commands. `system.methods` lists every method with the scope it needs.
Every change is written to the server log under the token's name.

The API speaks plain HTTP. Keep the Management Address on the loopback
interface (the default), or reach it through an SSH tunnel or a TLS
proxy.

## Drongo Manager

```
cd manager && cargo run --release
drongo-manager --connect localhost:3335 --token drongo-…
```

A management console for any number of Drongo servers, over the
management API (so it can manage servers on other machines and
versions). Add a server with its Management Address and a token; the
manager remembers both, in a settings file only you can read.

- **Dashboard**: every server's health, services by server, open alarms
  and trends (print queue, boot traffic, serial and routed traffic,
  mail, file pages) collected as the manager polls.
- **Alarms**: raised when a server is unreachable, an active service is
  not started, a printer or queue is stopped, a volume is off line, a
  drawer is nearly full or an automatic circuit is down; acknowledge
  them, see the ones that cleared, set the thresholds.
- **A server's pages**: Overview; Services (turn each on or off, start,
  stop); Clearinghouse (domains, objects, properties, groups, aliases,
  Add User, passwords); File Service (volumes, drawers, limits, access);
  Print Service (printers, queuing and printing, paper, the queue and
  history); Mail Service; Communication (RS-232-C ports); Internetwork
  Routing (circuits, routes, topology); Boot Service; Network & Sessions;
  Configuration (the whole profile, checked before it is sent);
  Executive; Event Log (followed live); Security (tokens and scopes).
- **Activity** lists every change made from the manager and how it
  went; **API Console** calls any method by hand. Ctrl+K goes anywhere.

What a token may not do shows as a disabled control that says which
scope it needs.

## How it is checked

Drongo's behaviour comes from the code of real Xerox servers wherever it
exists, and from the manuals and protocol specifications where it does
not:

1. **SDS 12 and SDS 14** (the GlobalView 1.0 and 2.1 CDs): the Filing 4/5
   server, GAP and the Services Executive, translated from SPARC with the
   gvx-port toolkit.
2. **Services 11.2** (the 8000 server floppies): the Clearinghouse,
   Authentication, Mail, External Communication, Time and Executive
   code, disassembled with mesatools.
3. The **Xerox PARC archive** for source code and internal documents,
   and the **Services 10/11 manuals** and **Courier specifications** on
   bitsavers.

[docs/COVERAGE.md](docs/COVERAGE.md) tracks every Executive command,
every Courier program and, per service, what each module or function of
that code does and whether Drongo matches it, with a test for each
difference fixed. [docs/audit/](docs/audit/) holds the detailed notes.

## Development

```
cargo test --lib --bins
cargo clippy --all-targets -- -D warnings
cd manager && cargo test && cargo clippy --all-targets -- -D warnings
```

The manager is a workspace of its own, with its own `Cargo.lock`, so
that Drongo declares no workspace and can be a path dependency of
another one (Dunnock takes it as a submodule). It has no version of its
own: `manager/build.rs` takes Drongo's from the top `Cargo.toml`.

### Releases

GitHub Actions run CI (`.github/workflows/ci.yml`) on every branch and
pull request: the tests and clippy on Linux, and builds on macOS, Windows
and Linux arm64. When CI passes on main, the Release workflow replaces
the `nightly` pre-release with archives of that commit. To make a
release, set the version in `Cargo.toml`, refresh both lock files
(`cargo update -p drongo`, and the same in `manager/`), commit, and push
a tag `vX.Y.Z` of it: the workflow checks that the two agree, runs CI on
the tagged commit and publishes it as the latest release, with the
commits since the previous tag. `scripts/package.sh` builds one
platform's archives by hand.

The tests are named for the behaviour they check. Everything read from a
file or the network is bounded and checked; parsers have robustness
cases in `src/robustness.rs`.

## Acknowledgements

The Print Service draws text the printer has no font for with the
Hershey fonts; see `src/print/interpress/hershey/ACKNOWLEDGEMENTS`.

## License

MIT; see [LICENSE](LICENSE).
