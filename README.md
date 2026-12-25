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

to build the server, Drongo Manager and Drongo Client from source code. The web versions are built first (they need clang), if you want them in the server:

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

`<prefix>` is the primary data folder, it will hold all the data for this instance of Drongo.

On the first run you'll have to go through the Genesis process, that is the creation of the domain/organization, first clearinghouse server and the first objects.
Open `http://localhost:3337` in a browser, or connect the Drongo Manager to `localhost:3335`, and log on with the temporary user and password Drongo prints. Or start Drongo with `--executive` to answer the questions on the terminal.
Once that is done, log on as the administrator you made.
Every service is disabled by default.

Remember to create the File Service (Volume!) you named in the Administrator user!

By default, NetHub will be used at `localhost:3333`, and a Services Executive over Telnet will be available at `localhost:3334`.

## Features

### Drongo Manager

Graphical manager console for Drongo: a program for Windows, macOS and Linux, and the same in a browser at `http://localhost:3337`.

### Executive

The executive management interface is preserved, simulated and extended for accuracy. Can be used with Remote System Adminstration, telnet to `localhost:3334`, from the Drongo Manager, or via the Salient SE Executive's (form-based adminstration) in GVX. (See "Advertise as Salient" in CHS)

### Running as a service

The Linux server archive has a sample systemd unit, `drongo.service`. It runs Drongo with the prefix in `/var/lib/drongo`:

```
sudo cp drongo /usr/local/bin/
sudo cp drongo.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now drongo
journalctl -u drongo -f
```

To put this Drongo service on an Ethernet adapter instead of a NetHub, uncomment `AmbientCapabilities=CAP_NET_RAW` in the unit.

### Installing workstation software over the network

The network Installers (InstallerNSDove, Duke, DLion, TriDLion) look for their scripts in one fixed place. Set it up as the Services manuals say:

1. In the Clearinghouse Service, Add Alias `Installation Server` for your File Service, in the domain users log on to.
2. Add the file drawers `Installation Drawer` and `VP Applications`, and make them readable to `*:*:*`.
3. Grab the floppies from Services 11.2's etherboot files (from [Bitsavers](https://bitsavers.org/bits/Xerox/Services/)), mount them in an emulator and put the boot files somewhere. 
4. Import the BootService.profile and adjust the server prefix to where you put the files.
5. Copy over a software's (ie. VP2.0, XWS3.2) network installation scripts and its files into `Installation Drawer` and `VP Applications`. 

### Files from the Xerox PARC archive

`scripts/parc-mirror.py` (Python 3.9 or later) fetches files of the Computer History Museum's [Xerox PARC archive](https://xeroxparcarchive.computerhistory.org/) as archives that the File Service restores, with their types, dates, authors, versions and names:

```
python3 scripts/parc-mirror.py -o archives cyan/cedar6.1    # a file drawer
python3 scripts/parc-mirror.py -o archives cyan             # a volume
python3 scripts/parc-mirror.py -o archives --everything     # all 18 volumes
```

Restore an archive on the Drongo Manager's Backup page, or with Restore File System. Everything is 203,394 files, 4.7 GB before compression. An interrupted run goes on where it stopped when you repeat the command. `--plain-dir` writes folders instead, and `--help` lists the other choices.

## Supported services

| Service | Purpose |
|---|---|
| Clearinghouse | Keeps objects (users, groups, services, workstations, locations...) |
| Authentication | Provides simple and strong credential authentication. |
| File Service | Implements Filing 4, 5 and 6. Provides volumes, file drawers, folders, versioning, access control/permissions, serialization, bulk transfers, backup/restore. |
| Print Service | Implements Printing 3. Prints as a true color printer (the default) or as a Xerox 4045. Requires Interpress printing fonts to be installed and uses them. Prints out to PDFs or a real printer. |
| Mail Service | Implements Mail Transport 4, 5 and Inbasket 1, 2.|
| External Communication Service | Implements GAP. Virtual RS232C ports can be created (over Telnet) to use Terminal emulators or Chat. A TCP/IP port can be created for use with VP TCP. Host emulation: IBM 3270 (SNA and BSC), Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50. |
| Remote System Administration | Implements the Services Executive over GAP. |
| Boot Service | Serves network boot files and addresses. |
| Time Service | Serves Time-of-Day information. |
| Pup | When paired with a service from above, hosts the relevant service's configuration over the Pup protocol suite (FTP/IFS, Leaf, Grapevine, EFTP, Pup boot) for the Alto, Dolphin and Dorado. |
| Web Service | File Manager, Desktop, Mail Manager and Print Manager in a browser, for people without Xerox software, at `http://localhost:3338`. |
| Manager Service | Serves the Drongo Manager, as a program and in a browser. |

### Untested/less important services

| Service | Purpose |
|---|---|
| Internetwork Routing Service | Joins networks, creates circuits between multiple Drongo instances. WIP. |
| Server Monitor Service | Polls other servers and mails their administrators when one goes down or comes back. WIP. |
| Interactive Terminal Service | Mail, filing (XModem) and printing access over Telnet on port 3336. WIP. |
| Remote Batch Service | Jobs between file drawers and an IBM host as a 2770, 2780 or 3780 over bisync. WIP. |
| 850/860 Gateway Service | Dial-in mail for Xerox 850 and 860 word processors over bisync. WIP. |
| Communications Monitoring Service | Logs what crosses one RS-232-C line (ECS ports, the RBS/GWS local port) in HEX, octal, ASCII or EBCDIC, with auto-logging to a file drawer. WIP. |
| Librarian Service | XDE librarian service. WIP. |
| Adobe Service | XDE adobe service. WIP. |

## Behavior

Drongo's behavior comes from analyzing Services 11 / SDS 12-14 software + the manuals and technical documentation. See `docs` for implementation details.

## Changelog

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
