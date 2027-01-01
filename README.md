<p align="center">
  <img src="scripts/icon.svg" alt="Drongo logo" width="128" height="128">
</p>

<h1 align="center">Drongo</h1>

<p align="center">
Drongo is a Xerox Network Services server for modern platforms targeting Pup-based and XNS-based services for every networking-capable software Xerox ever manufactured, from the Alto to GlobalView for Windows. It aims to be as accurate and "correct" as possible, while still benefiting from modernization of the underlying service layer.
</p>

## Screenshots

<details>
<summary>Click to expand</summary>
<p align="center">

Drongo Manager: Overview
![Drongo Manager: Overview](docs/screenshots/manager-overview.png)

Drongo Manager: Print Service
![Drongo Manager: Print Service](docs/screenshots/manager-print.png)

Drongo Manager: Clearinghouse
![Drongo Manager: Clearinghouse](docs/screenshots/manager-chs.png)

Drongo Manager: File Manager
![Drongo Manager: File Manager](docs/screenshots/manager-fm.png)

</p>
</details>

## Support

| Client | Uses |
|---|---|
| Star OS 5.x, ViewPoint 1.x/2.0 | Clearinghouse 2, Authentication 1, Filing 4/5, Printing 3, Mail Transport 4/5 and Inbasket 1/2, Time, Boot, GAP 2/3 |
| ViewPoint/XWS 3.x, GlobalView for Windows/X | the same except with Filing 5/6 and Authentication 2 |
| Interlisp-D, Mesa XDE, Cedar | Clearinghouse, Authentication, Filing, Printing, Mail; Pup FTP, Leaf and Grapevine |
| Alto, Dolphin, Dorado (Alto mode) | Pup FTP, Leaf, Grapevine mail, name and time lookup, EFTP and Pup boot |

Drongo is tested with real Xerox software, from Star OS 5.2 to GVWin 2.2, 2.3 and GVX 2.3.3. Suggestions and feedback are welcome, especially on the older versions of software and non-ViewPoint software (ie. Interlisp)

## Getting started

You may get a prebuilt release from the [Releases](https://github.com/iblowmymind/drongo/releases) page, or, assuming you have a Rust toolchain set up,

```
cargo build --release
cd manager
cargo build --release
cd ../client
cargo build --release
```

to build the server, Drongo Manager and Drongo Client from source code. To include the web versions in the server, build them first (needs clang):

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-web.sh manager
scripts/build-web.sh client
```

### First run

```
drongo <prefix>
```

`<prefix>` is the folder for this server's data.

The first run is Genesis, which creates the domain, the server and its administrator:

1. Open `http://localhost:3336` in a browser, or connect the Drongo Manager to `localhost:3336`. To use the terminal instead, start Drongo with `--executive`.
2. Log on with the temporary user and password Drongo prints, and set up the server.
3. Log on as the new administrator.
4. Enable the services you want. Only the Clearinghouse Service and the Manager Service are enabled at first.
5. Create the File Service (volume) you named for the administrator.

| Address | |
|---|---|
| `localhost:3333` | NetHub |
| `localhost:3334` | Executive (Telnet) |
| `localhost:3335` | Interactive Terminal Service (Telnet), when it is enabled |
| `localhost:3336` | Drongo Manager, also in a browser |
| `localhost:3337` | Drongo Client, when the Web Service is enabled |

## Features

### Drongo Manager

Drongo management client for Windows, macOS, Linux and the browser.

### Drongo Client

Drongo web client, also a program for Windows, macOS and Linux.

### Executive

The Services Executive, from Remote System Administration, Telnet, the Drongo Manager or GVX's form-based SE Executives (see "Advertise as Salient" in the Clearinghouse).

### Running as a service

The Linux server archive has a systemd unit, `drongo.service`, with the prefix in `/var/lib/drongo`:

```
sudo cp drongo /usr/local/bin/
sudo cp drongo.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now drongo
journalctl -u drongo -f
```

For an Ethernet adapter instead of a NetHub, uncomment `AmbientCapabilities=CAP_NET_RAW` in the unit.

### Installing workstation software over the network

For the network Installers (InstallerNSDove, Duke, DLion, TriDLion):

1. In the Clearinghouse Service, Add Alias `Installation Server` for your File Service, in the domain users log on to; or right-click the volume on the Drongo Manager's File Service page and choose Aliases….
2. Add the file drawers `Installation Drawer` and `VP Applications`, and make them readable to `*:*:*`.
3. Copy the boot files of the Services 11.2 etherboot floppies ([Bitsavers](https://bitsavers.org/bits/Xerox/Services/)) to a volume.
4. On the Boot Service page, add the mappings from their BootService.profile.
5. Copy the software's (e.g. VP 2.0, XWS 3.2) installation scripts and files into `Installation Drawer` and `VP Applications`.

### Files from the Xerox PARC archive

In the Drongo Manager, File Service → Backup & Restore → Mirror from PARC Archive… downloads files of the Computer History Museum's [Xerox PARC archive](https://xeroxparcarchive.computerhistory.org/) and restores them. Its paths are separated by commas:

| Path | Files |
|---|---|
| `*` | Everything (203,394 files, 4.7 GB) |
| `[IO]` | A volume |
| `[IO]<Murray>` | A file drawer, or a folder, with everything in it |
| `[IO]<Murray>DMT.boot` | A file |
| `[Cyan]<Cedar6.1>Top>*.germ` | The files of a folder whose names match |

They go to the volume chosen in To volume, or without one to the volumes of the same names. Missing volumes are created.

## Supported services

| Service | Purpose |
|---|---|
| Clearinghouse | Serves the directory of users, groups, workstations and services. |
| Authentication | Serves simple and strong authentication. |
| File Service | Serves volumes, file drawers and folders over Filing 4, 5 and 6, with access control, versions and backup. |
| Print Service | Serves a true color printer or a Xerox 4045 over Printing 3. Prints to PDF or a real printer. Needs Interpress printer fonts. |
| Mail Service | Serves mail over Mail Transport 1 to 5 and Inbasket 1, 2. Users can link an internet mail account (IMAP and SMTP). |
| External Communication Service | Serves RS-232-C ports (over raw TCP, Telnet or SSH) for terminal emulators and Chat, and a TCP/IP port for VP TCP, over GAP. Emulates IBM 3270 (SNA and BSC), Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50 hosts. |
| Remote System Administration | Serves the Services Executive over GAP. |
| Boot Service | Serves network boot files and addresses. |
| Time Service | Serves the time of day. |
| Pup | Serves the services above to the Alto, Dolphin and Dorado over Pup (FTP/IFS, Leaf, Grapevine, EFTP, Pup boot). |
| Web Service | Serves the Drongo Services web client for access to File, Mail and Print from a browser. |
| Manager Service | Serves the Drongo Manager and its web version. |

### Untested/less important services

| Service | Purpose |
|---|---|
| Internetwork Routing Service | Serves circuits between networks. WIP. |
| Server Monitor Service | Polls other servers and mails their administrators when one goes down or comes back. WIP. |
| Interactive Terminal Service | Serves mail, filing (XModem) and printing over Telnet. WIP. |
| Remote Batch Service | Sends jobs between file drawers and an IBM host as a 2770, 2780 or 3780 over bisync. WIP. |
| 850/860 Gateway Service | Serves mail to Xerox 850 and 860 word processors over bisync. WIP. |
| Communications Monitoring Service | Logs the traffic of an RS-232-C line in hexadecimal, octal, ASCII or EBCDIC. WIP. |
| PC File Service | Serves drawers and folders as network drives to MS-DOS PCs with Xerox's XNS network software. WIP. |
| Librarian Service | Serves Librarian databases to XDE. WIP. |
| Adobe Service | Serves Adobe action requests to XDE. WIP. |

## Behavior

Drongo's behavior comes from analyzing Services 11 / SDS 12-14 software + the manuals and technical documentation. See `docs` for implementation details.

## Changelog

**v1.2.0 (01/01/2027)**
- Add SSH to External Communication Service ports, choose the protocol and terminal type of each
- Add IBM 3270 hosts to Drongo Manager, change ports and hosts without stopping the service
- Open Star's Copy to Floppy disks in File Manager, keep folders and versions in floppy file names
- Open applications as folders in File Manager, keep odd characters in Xerox file names
- Add right-click menus for volumes and file drawers (state, aliases, rename)
- Show plain text over the whole window in a monospaced font
- Fix Delete File in Interactive Terminal Service deleting directories

**v1.1.1 (12/27/2026)**
- Open and print Star 5 documents, ViewCards and books
- Rework Interactive Terminal Service to match ITS 10.0, set its addresses in the Manager
- Add clock offsets for individual workstations
- Support servers and clients of Services 5.0
- Create missing volumes when mirroring from PARC Archive
- Move default ports to 3335 for ITS and 3336 for the Manager (existing servers keep theirs)
- Fix file dates and overwriting from PCs in PC File Service

**v1.1.0 (12/26/2026)**
- Add Drongo Client for files, mail, documents and printing (Windows, macOS, Linux and web)
- Open and print ViewPoint, XWS and GlobalView documents, spreadsheets, record files and canvases
- Add web version of Drongo Manager, log on with a password instead of a token
- Add internet mail accounts, Xerox mail gateways, X.400 and PC File Service (WIP)
- Add previews of files and prints, Xerox floppies and Mirror from PARC Archive to Drongo Manager
- Set up new servers on an Ethernet adapter, join networks of real Xerox servers
- Fix files lost when copying, workstation time zones, printer fonts, boot presets and slow first start on Windows

**v1.0.1 (12/24/2026)**
- Add app icon to Drongo Manager (on macOS and Windows)
- Fix console window opening with Drongo Manager on Windows

**v1.0.0 (12/23/2026)**
- Initial release

## License

Drongo is licensed under the MIT license, see [LICENSE](LICENSE). 

"Xerox", "XSoft", "ViewPoint" and "GlobalView" are trademarks of Xerox Corporation, © Xerox Corporation and XSoft. This project is not affiliated with or endorsed by Xerox.

Special thanks to [dodo](https://github.com/devhawala/dodo) for providing baseline references and the NetHub implementation, [mesa-archive](https://github.com/yokwe/mesa-archive) and [xns-server-unix](https://github.com/yokwe/xns-server-unix) for providing secondary references, 

and [Bitsavers](https://bitsavers.org) and the [Computer History Museum](https://computerhistory.org) for providing software and documentation
for all the networking programs, this would not be possible without them!
