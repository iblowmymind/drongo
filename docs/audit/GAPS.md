# What Drongo does not have

Everything of the original services that Drongo leaves out or does differently without meaning to. How
much of the original code has been compared is counted in [functions/](functions/README.md); what was
found, and every deliberate difference with its reason, is in [../COVERAGE.md](../COVERAGE.md).

## Not served

| What | State |
|---|---|
| Program 16, Clearinghouse internal | served and used while `Allow Xerox Servers` is on (COVERAGE.md, Xerox's servers beside Drongo's); seen with Services 11.2 only, never with SDS |
| Program 142, Clearinghouse network management | remote control of the Clearinghouse's policy; decoded |
| Program 49, remote line monitor | decoded |
| Program 35, TomP | decoded |
| Program 30, network management | procedures 10 to 17, 31 and 32 |
| Programs 50 and 51, diagnostics | echo tests and counters are served (`src/xns/diagnostics.rs`); the RS-232-C and dialer tests are not |
| Program 140, event reports | Drongo takes them as a Server Monitor and sends none of its own: the meaning of the fields is not settled |
| Validate Desktops | the Services 11.2 profile entry, and "Validating User Desktops ..." at Online Volume |
| Executive broadcasts | SDS tells every Executive when a backup or a printer starts or ends; Drongo tells the one who asked, and the server log |
| Help for each Executive command | GVX's form Executives have it for the server, Clearinghouse, Mail and Print commands (`src/exec/salient/about.rs`), not for other services'; the terminal Executive shows only the list of commands |
| "Total Pages" of a print job in progress | stays 0 until the job is done |
| X.400 | see below |

Left out by choice: SNA (a TN3270 server answers in its place), and a printer's trays, manual feed, jam
counts and 400 dots to the inch.

## Different from the originals

- The Pup file servers read their folders as they start. When a drawer or volume changes while they run,
  the services go back on the network and open transport connections drop; Filing sessions and open files
  stay. Without Pup nothing drops.
- Starting, stopping, enabling or disabling any service, adding or deleting a printer, restoring a volume,
  joining a network, or changing the ITS address or the boot profile puts all services back on the network
  and drops open connections.

**Accented, Greek and Cyrillic letters.** Names, passwords and patterns compare as XChar does
(`xns::xchar`). File names (Filing), mail and the other databases fold ASCII only. Accented text typed at
the Executive or in the Manager is not turned into Xerox character codes, so such a name or password does
not match the one a workstation sends.

**Registering in a Clearinghouse Xerox made.** A Services server enters itself and its services in the
Clearinghouse that serves its domain, wherever that runs, with the administrator's credentials
(`SelfRegImpl`). Drongo servers of one system know each other's entries, keys and groups. One of
Xerox's servers can join a Drongo's system (`Allow Xerox Servers`); a Drongo cannot join a system only
Xerox's servers are in. There it must be entered by hand, strong credentials issued there for it do not
work, as it does not know the key, and groups kept there are not looked into.

**X.400.** The Services 11.2 Mail Gateway also carries mail to X.400 partners (P1 and P2 over a reliable
transfer, OSI transport and X.25) and has the operator commands for it: Add, Change, Delete, List and Show
Partner, Add, Delete and Show Message Domain, Add, Change, Delete and Show Mail Gateway Info, Change Code
Name and Observe Gateway Log. Drongo has the Mail Service 10.0 booklet's Foreign Gateway and Foreign Domain
commands and only gateways between Xerox networks.
