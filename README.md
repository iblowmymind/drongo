# drongo

Xerox Network Services for modern platforms: the Clearinghouse,
Authentication, File, Print, Mail, Boot, Time, External Communication
and Internetwork Routing services, Remote System Administration, and the
Pup services (FTP, Leaf, Grapevine, EFTP boot) that Xerox workstations
from the Alto to GlobalView expect to find on their Ethernet.

## Running a server

```
drongo <prefix>
```

`<prefix>` is a folder that holds everything the server is: its profile,
its Clearinghouse, its volumes, printers, mailboxes and boot files. An
empty or missing folder is set up as a new server named
`Drongo:Drongo:Xerox`. The server then

- hosts a NetHub at `localhost:3333` for emulated workstations to join
  (Change Profile, Network section: join another NetHub or use a host
  Ethernet adapter instead);
- takes Services Executives over Telnet at `localhost:3334`;
- takes management API calls at `http://localhost:3335/rpc`.

On a terminal, the server's own Executive runs on it.

## The prefix

```
config.db        profile, active services, management tokens, server log
secret.key       the key that seals passwords and keys in chs/config.db
chs/config.db    the Clearinghouse: every object, property and key
fs/config.db     volumes, file drawers and their access lists
fs/<volume>/     each volume's drawers and files
print/config.db  printers and documents
print/<printer>/ fnt/ (Interpress fonts), spool/, hist/ (printed PDFs)
mail/            mailboxes and messages
ecs/config.db    RS-232-C ports
irs/config.db    Internetwork Routing Service circuits
boot/            the Boot Service's working directory, BootService.profile
```

## Joining networks

The Internetwork Routing Service joins a server's network to others.
Its circuits are TCP connections between Drongo servers: Add Circuit at
one server with a line that answers (`:4100`) and at the other with a
line that calls it (`host:4100`), and workstations on either network
reach the services and workstations on the other.

## The Services Executive

The Executive takes the commands and syntax of the Xerox Services 10/11
Executive (Logon, Enable, List Services, Change Profile, and each
service's context: CHS, FS, PS, MS, ECS, BS). Commands Drongo adds, such
as Insert Floppy and Add Management Token, follow the same style.

```
drongo-executive host:port
```

connects to a server's Executive; any Telnet client works too. From a
workstation, Remote System Administration reaches it over GAP.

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

## Acknowledgements

The Print Service draws text the printer has no font for with the
Hershey fonts; see `src/print/interpress/hershey/ACKNOWLEDGEMENTS`.
