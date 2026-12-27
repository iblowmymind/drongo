# Running a server

Settings named here are in the Manager's Configuration page and in the
Executive's Change Profile.

## Letting other computers onto the NetHub

A NetHub listens at `localhost:3333`, which only programs on the same computer
reach. To let others in, set `NetHub Address` (section `Network`) on the server
that hosts it to `0.0.0.0:3333`. Emulators and other Drongos then connect to
that computer's own address, port 3333.

The NetHub has no password: whoever reaches the port is on the network. Do this
only on a network you trust.

## On an Ethernet adapter

Instead of a NetHub, a server can be on a real Ethernet, with Xerox machines and
other Drongos. Choose Ethernet and the adapter at the first setup, or later
`Attachment` and `Ethernet Adapter` (section `Network`). Drongo needs:

- **Linux:** libpcap, and `CAP_NET_RAW`:
  `sudo setcap cap_net_raw+ep /usr/local/bin/drongo`, or the line for it in
  `drongo.service`.
- **macOS:** read and write access to `/dev/bpf*`. Wireshark's ChmodBPF gives it.
- **Windows:** [Npcap](https://npcap.com).

Wi-Fi adapters are not listed: an access point does not pass on frames for the
server's own Ethernet address.

## Who can use the Manager

Log on with a name and password of the Clearinghouse. Administrators of the
server's domain can do everything. `Management Operators` and
`Management Viewers` (section `Server`) each name a user or a group: operators
can also start and stop services and cancel print jobs, viewers only look.

The Security page shows who is logged on and logs them off.
A log on ends 12 hours after it was last used, when the password changes, or when
the server starts again. One to the web client lasts 7 days.

## The Manager from another computer

The Manager Service answers at `localhost:3336`, which is reached only from the
server's own computer. It serves the Manager as a program and in a browser. Its
page in the Manager, or Set Addresses in the Executive's Manager Service context,
changes the address at once. `0.0.0.0:3336` is every address of
the computer.

It speaks plain HTTP, so on another address anyone on the network between could
read the passwords. An SSH tunnel is safe:

```
ssh -L 3336:localhost:3336 user@server
```

and open `http://localhost:3336`. For regular use, put a web server with HTTPS in
front, passing requests on to `localhost:3336` with the `Host` header unchanged.

## The Manager is not reached

If the Manager Service was stopped, disabled or given an address you can't reach,
use the Executive: `telnet localhost 3334` on the server's computer, or start
Drongo with `--executive`. Log on, then Enable.

- After Stop Service: Start Service.
- After it was disabled: Activate Service, then Run Service.
- For its addresses: Manager Service, then Set Addresses.

## Files, mail and printing in a browser

The Web Service serves the web client. Enable it on the Drongo Manager's Web
Service page, and log on at `http://localhost:3337` with a Clearinghouse name
and password.

It is reached only from the server's own computer until it is given another
address, on its page or with Set Addresses. `0.0.0.0:3337` is every address of
the computer. It speaks plain HTTP too, so on a network others can listen to,
keep it on `localhost` behind a web server with HTTPS.

Drongo Client is the same as a program for Windows, macOS and Linux. It asks for
the server's address, such as `server:3337`.

The name, pictures, colors, screen fonts and icons set on the Web Service page are in
`<prefix>/web`.

## The Interactive Terminal Service from another computer

Terminals call it with Telnet, at `localhost:3335` until it is given another
address, on its page or with Set Addresses. Telnet is not encrypted either.

## Ports of a second Drongo on one computer

| | First | Second | Third |
|---|---|---|---|
| Executive (Telnet) | 3334 | 3344 | 3354 |
| Interactive Terminal Service | 3335 | 3345 | 3355 |
| Manager Service | 3336 | 3346 | 3356 |
| Web Service | 3337 | 3347 | 3357 |

A new Drongo looks for these when it starts on a prefix that is not set up yet.
If any of the usual four is taken, all four move up by ten, until none is
taken, up to ten servers. What it found is kept in its profile, and its log says
where to connect the Manager. If one of the four addresses was changed by hand,
none of them moves.

The NetHub's port does not move. A second Drongo joins the first one's NetHub;
to host one of its own, give it another `NetHub Address`.

## The nightly database backup

Every night at 3:00 by the computer's clock, or a few minutes after the next
start if Drongo was not running then, it copies its databases to a folder named
by date and time in `<prefix>/backup`. The last seven are kept.

- **In it:** the databases of the server and all its services: settings, the
  Clearinghouse with its users and passwords, the lists of volumes, drawers and
  mailboxes, printers, and Librarian databases.
- **Not in it:** the files in drawers and the contents of mail. Back those up
  with the File Service's and the Mail Service's own backups.

If a database is damaged, the Manager shows an alarm, and its last good copy can
be put back from there. If the damage keeps Drongo from starting, it puts the
copy back by itself.
