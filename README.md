<p align="center">
  <img src="scripts/icon.svg" alt="Drongo logo" width="128" height="128">
</p>

<h1 align="center">Drongo</h1>

<p align="center">
Drongo is a Xerox Network Services server for modern platforms targeting Pup-based and XNS-based services for every networking-capable software Xerox ever manufactured, from the Alto to GlobalView for Windows. It aims to be as accurate and "correct" as possible, while still benefiting from modernization of the underlying service layer.
</p>

## Support

| Client | Uses |
|---|---|
| Star OS 5.x, ViewPoint 1.x/2.0 | Clearinghouse 2, Authentication 1, Filing 4/5, Printing 3, Mail Transport 4/5 and Inbasket 1/2, Time, Boot, GAP 2/3 |
| ViewPoint/XWS 3.x, GlobalView for Windows/X | the same except with Filing 5/6 and Authentication 2 |
| Interlisp-D, Mesa XDE, Cedar | Clearinghouse, Authentication, Filing, Printing, Mail; Pup FTP, Leaf and Grapevine |
| Alto, Dolphin, Dorado (Alto mode) | Pup FTP, Leaf, Grapevine mail, name and time lookup, EFTP and Pup boot |

Drongo is tested with real Xerox software, from Star OS 5.2 to GVX 2.3.3: [docs/GUESTS.md](docs/GUESTS.md) lists every service tried with each, and what was not. ViewPoint 1.x was only started and logged on. Suggestions and feedback are welcome, especially on the older versions of software and non-ViewPoint software (ie. Interlisp)

## Features

- 

## Getting started

You may get a prebuilt release from the [Releases](https://github.com/iblowmymind/drongo/releases) page, or, assuming you have a Rust toolchain set up,

```
cargo build --release
cd manager
cargo build --release
```

to build the programs from source code.

### First run

```
drongo <prefix>
```

`<prefix>` is the primary data folder, it will hold all the data for this instance of Drongo.

On the first run you'll have to go through the Genesis process, that is the creation of the domain/organization, first clearinghouse server and the first objects. Drongo waits for it: connect the Drongo Manager to `localhost:3335` with the setup token in `<prefix>/setup-token`, or start Drongo with `--executive` to answer the questions on the terminal.
Every service is disabled by default.
Remember to create the File Service (Volume!) you named in the Administrator user!

By default, NetHub will be used at `localhost:3333`, and a Services Executive over Telnet will be available at `localhost:3334`.

The terminal shows the server log as it is written, in the same lines the Executive's Show Server Log gives; Ctrl-C stops the server. To have a Services Executive on the terminal instead:

```
drongo <prefix> --executive
```

### Running as a service

The Linux server archive has a sample systemd unit, `drongo.service` (in `packaging/` here). It runs Drongo as an unprivileged user of its own, with the prefix in `/var/lib/drongo`:

```
sudo cp drongo /usr/local/bin/
sudo cp drongo.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now drongo
journalctl -u drongo -f
```

A new prefix waits for Genesis: connect the Drongo Manager to `localhost:3335` with the token from `sudo cat /var/lib/drongo/setup-token`. To put Drongo on an Ethernet adapter instead of a NetHub, uncomment `AmbientCapabilities=CAP_NET_RAW` in the unit.

### Installing workstation software over the network

The network Installers (InstallerNSDove, Duke, DLion, TriDLion) look for their scripts in one fixed place. Set it up as the Services manuals say:

1. In the Clearinghouse Service, Add Alias `Installation Server` for your File Service, in the domain users log on to.
2. Add the file drawers `Installation Drawer` and `VP Applications`, readable by everyone who installs.
3. Copy the files in byte for byte. Scripts and `.list` files end their lines with CR; an Installer refuses one converted to LF with "Illegal script file".

An Installer shows `*.script` and the scripts of its own machine (`.Dovescript` on a 6085, `.Dukescript` on a 6085-2, `.Dlionscript` on an 8010). Without the alias it stops at a bare `>` prompt.

## Supported services

| Service | Purpose |
|---|---|
| Clearinghouse | Keeps objects (users, groups, services, workstations, locations...) |
| Authentication | Provides simple and strong credential authentication. |
| File Service | Implements Filing 4, 5 and 6. Provides volumes, file drawers, folders, versioning, access control/permissions, serialization, bulk transfers, backup/restore. |
| Print Service | Implements Printing 3. Prints as a Xerox 4045 or as a true color printer. Requires Interpress printing fonts to be installed and uses them. Prints out to PDFs or a real printer. |
| Mail Service | Implements Mail (X). All mailing related services. |
| External Communication Service | Implements GAP. Virtual RS232C ports can be created (over Telnet) to use Terminal emulators or Chat. Host emulation: IBM 3270 (SNA and BSC), Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50. TCP hosts from VP TCP terminals. |
| Remote System Administration | Implements the Services Executive over GAP. |
| Boot Service | Serves network boot files and addresses. |
| Time Service | Serves Time-of-Day information. |
| Pup | When paired with a service from above, hosts the relevant service's configuration over the Pup protocol suite (FTP/IFS, Leaf, Grapevine, EFTP, Pup boot) for the Alto, Dolphin and Dorado. |


### Interested, untested, secondary level

| Service | Purpose |
|---|---|
| Internetwork Routing Service | Joins networks, creates circuits between multiple Drongo instances. WIP. |
| Server Monitor Service | Polls other servers and mails their administrators when one goes down or comes back. WIP. |
| Interactive Terminal Service | Mail, filing (XModem) and printing access over Telnet on port 3336. WIP. |
| Remote Batch Service | Jobs between file drawers and an IBM host as a 2770, 2780 or 3780 over bisync. WIP. |
| 850/860 Gateway Service | Dial-in mail for Xerox 850 and 860 word processors over bisync. WIP. |
| Communications Monitoring Service | Logs what crosses one RS-232-C line (ECS ports, the RBS/GWS local port) in HEX, octal, ASCII or EBCDIC, with auto-logging to a file drawer. |
| Librarian Service | XDE librarian service. WIP. |
| Adobe Service | XDE adobe service. WIP. |

## Features

### Drongo Manager

Graphical manager console for Drongo.

### Executive

The executive management interface is preserved, simulated and extended for accuracy.

GlobalView can also show it as forms, in a Service Executive window. Copy *Blank Service Executive* from Basic Icons to the desktop and enter the server's name in its properties. To have the server's own icon in the Directory open the forms instead of a terminal, turn on *Advertise as Salient* for that workstation, with Change Workstation or in Drongo Manager.

## Behavior

Drongo's behavior comes from analyzing Services 11 / SDS 12-14 software + the manuals and technical documentation. See `docs` for implementation details.

## License

Drongo is licensed under the MIT license, see [LICENSE](LICENSE). 

"Xerox", "XSoft", "ViewPoint" and "GlobalView" are trademarks of Xerox Corporation, © Xerox Corporation and XSoft. This project is not affiliated with or endorsed by Xerox.

Special thanks to [dodo](https://github.com/devhawala/dodo) for providing baseline references and the NetHub implementation, [mesa-archive](https://github.com/yokwe/mesa-archive) and [xns-server-unix](https://github.com/yokwe/xns-server-unix) for providing secondary references, 

and [Bitsavers](https://bitsavers.org) and the [Computer History Museum](https://computerhistory.org) for providing software and documentation
for all the networking programs, this would not be possible without them!
