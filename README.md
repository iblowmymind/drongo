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
```

to build the programs from source code.

### First run

```
drongo <prefix>
```

`<prefix>` is the primary data folder, it will hold all the data for this instance of Drongo.

On the first run you'll have to go through the Genesis process, that is the creation of the domain/organization, first clearinghouse server and the first objects.
Connect the Drongo Manager to `localhost:3335` with the setup token in `<prefix>/setup-token`, or start Drongo with `--executive` to answer the questions on the terminal.
Every service is disabled by default.

Remember to create the File Service (Volume!) you named in the Administrator user!

By default, NetHub will be used at `localhost:3333`, and a Services Executive over Telnet will be available at `localhost:3334`.

## Features 

### Several servers

Drongo servers on one NetHub work together as Xerox's did. Some layouts:

- Two domains, each on its own server, in one organization or in two (`PARC:Xerox` and `KSP:Fuji Xerox`)
- One domain with its services on several servers, for example one for the Clearinghouse, one for files and one for booting
- One domain with its Clearinghouse on two servers, so that users can log on while one of them is down

Users, groups and access lists are known on all of them, and mail goes from server to server.

1. Set up the first server as above, and start its Clearinghouse Service. It hosts the NetHub, so everyone is off the network when it stops.
2. Start Drongo on another prefix. In the Manager choose `Joining an existing network` (with `--executive`, answer `N` to the first question), and give the NetHub's address, a new server name and an administrator of the first server. A second Drongo on the same machine takes the next free ports, for example `localhost:3345` for the Manager; its log says which.
3. Start the services you want on each. A server with a new domain runs its own Clearinghouse Service for it. A Boot Service's files are in a volume on its own server, which needs no File Service for them.
4. To keep a second copy of a domain, use `Add Domain` with its name on another server that runs the Clearinghouse Service.

A server that is already set up joins with `Join Network` in the Clearinghouse Service's commands or in the Manager. Server names must differ even between domains.

Real Xerox Services servers can join too: set `Allow Xerox Servers` to `Yes` in the server's configuration (section `Clearinghouse Service`), then use `Add Domain` on the Xerox server. Anyone who knows the keys built into Xerox's servers can then pose as any user, so do it only on a network you trust. Users who are logged on have to log off and on again. It has been tried with Services 11.2.

The NetHub has no password. To let other computers in, set `NetHub Address` to `0.0.0.0:3333` on the first server, on a network you trust.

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

### Database backups

Every night, Drongo backs up its own databases (accounts, settings, drawers, mailboxes) to the prefix's `backup` folder. If one gets damaged, the Drongo Manager raises an alarm, and the last good copy can be put back from there. Files in drawers and mail contents are not in it: back those up with the File Service's and Mail Service's own backups.

### Installing workstation software over the network

The network Installers (InstallerNSDove, Duke, DLion, TriDLion) look for their scripts in one fixed place. Set it up as the Services manuals say:

1. In the Clearinghouse Service, Add Alias `Installation Server` for your File Service, in the domain users log on to.
2. Add the file drawers `Installation Drawer` and `VP Applications`, and make them readable to `*:*:*`.
3. Grab the floppies from Services 11.2's etherboot files (from [Bitsavers](https://bitsavers.org/bits/Xerox/Services/)), mount them in an emulator and put the boot files somewhere. 
4. Import the BootService.profile and adjust the server prefix to where you put the files.
5. Copy over a software's (ie. VP2.0, XWS3.2) network installation scripts and its files into `Installation Drawer` and `VP Applications`. 

## Supported services

| Service | Purpose |
|---|---|
| Clearinghouse | Keeps objects (users, groups, services, workstations, locations...) |
| Authentication | Provides simple and strong credential authentication. |
| File Service | Implements Filing 4, 5 and 6. Provides volumes, file drawers, folders, versioning, access control/permissions, serialization, bulk transfers, backup/restore. |
| Print Service | Implements Printing 3. Prints as a Xerox 4045 or as a true color printer. Requires Interpress printing fonts to be installed and uses them. Prints out to PDFs or a real printer. |
| Mail Service | Implements Mail Transport 4, 5 and Inbasket 1, 2.|
| External Communication Service | Implements GAP. Virtual RS232C ports can be created (over Telnet) to use Terminal emulators or Chat. A TCP/IP port can be created for use with VP TCP. Host emulation: IBM 3270 (SNA and BSC), Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50. |
| Remote System Administration | Implements the Services Executive over GAP. |
| Boot Service | Serves network boot files and addresses. |
| Time Service | Serves Time-of-Day information. |
| Pup | When paired with a service from above, hosts the relevant service's configuration over the Pup protocol suite (FTP/IFS, Leaf, Grapevine, EFTP, Pup boot) for the Alto, Dolphin and Dorado. |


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

## Features

### Drongo Manager

Graphical manager console for Drongo.

### Executive

The executive management interface is preserved, simulated and extended for accuracy. Can be used with Remote System Adminstration, telnet to `localhost:3334`, from the Drongo Manager, or via the Salient SE Executive's (form-based adminstration) in GVX. (See "Advertise as Salient" in CHS)

## Behavior

Drongo's behavior comes from analyzing Services 11 / SDS 12-14 software + the manuals and technical documentation. See `docs` for implementation details.

## License

Drongo is licensed under the MIT license, see [LICENSE](LICENSE). 

"Xerox", "XSoft", "ViewPoint" and "GlobalView" are trademarks of Xerox Corporation, © Xerox Corporation and XSoft. This project is not affiliated with or endorsed by Xerox.

Special thanks to [dodo](https://github.com/devhawala/dodo) for providing baseline references and the NetHub implementation, [mesa-archive](https://github.com/yokwe/mesa-archive) and [xns-server-unix](https://github.com/yokwe/xns-server-unix) for providing secondary references, 

and [Bitsavers](https://bitsavers.org) and the [Computer History Museum](https://computerhistory.org) for providing software and documentation
for all the networking programs, this would not be possible without them!
