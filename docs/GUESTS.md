# Real Xerox software against Drongo

Drongo's services were tried from the workstation software itself, as a user
would, with the machine in Dunnock (GVWin and GVX in their own ports) on a NetHub and
Drongo running separately. A cell says what was seen on the guest's screen.

- **passed**: done from the guest, with the result seen there
- **n/a**: this software has no such thing
- **not tried**: nothing is known either way

## XNS workstations

| | Star OS 5.2 | ViewPoint 2.0 | XWS 3.2 | GVWin 2.2 | GVX 2.3.3 | XDE 5.0 | Medley 1.1 | Harmony |
|---|---|---|---|---|---|---|---|---|
| Machine | 8010 | 6085 | 6085-2 | gvwin-port | gvx-port | 8010 | 6085 | 8010 |
| Time | passed | passed | passed | n/a, uses the host's | n/a, uses the host's | passed | passed | passed |
| Logon (Authentication) | passed | passed | passed | passed | passed | passed | passed | passed |
| Clearinghouse look-ups | passed | passed | passed | passed | passed | passed | passed | passed |
| Files: store, list, retrieve | passed | passed | passed | passed | passed | passed | passed, and loads its fonts from a drawer | passed, 31,744 bytes there and back |
| Desktop saved and restored | passed | passed | passed | passed | passed | n/a | n/a | n/a |
| Mail: send, list, open | passed | passed | passed, with Star users | passed | passed | passed | passed, with Lafite | not tried |
| Internet mail: letters, attachments, answers | passed, an address typed with % | passed | passed | passed, with documents and books | not tried | not tried | not tried | not tried |
| Print | passed | passed | passed | passed | passed | passed | passed, with its completion status | not tried |
| Remote System Administration | passed | passed | passed | passed | passed, and the form-based Service Executive | passed | passed | not tried |
| TTY through an RS-232-C port | passed | passed | passed | not tried | not tried | passed | passed | not tried |
| VT100 | passed | passed | not tried | not tried | not tried | n/a | passed | not tried |
| IBM 3270 | passed | passed | passed | not tried | not tried | n/a | the host connects; Medley has no 3270 screen | n/a |
| Interactive Terminal Service | not tried | not tried | not tried | not tried | not tried | passed | passed | not tried |
| Drongo commit | 6d60f4b | c004bdc | 6d60f4b | 42965ba | 42965ba, c004bdc for the forms | 6d60f4b and later | b9fb240 | b9fb240 |
| Logon, files, mail and print once more | 6799705 | 6799705 | 6799705 | 6799705 | 6799705 | not repeated | not repeated | not repeated |

The Xerox 860 with Ethernet Network Services 10.0 (1987, in Dunnock, clock
1997) logs on, lists drawers, files a document and copies it back, prints it,
and posts, lists and retrieves mail. It has no desktop, terminals or time
service of its own.

ViewPoint 1.0 starts, takes the time and logs on. The rest was not tested,
because its NetCom disks are not at hand.

The repeated run had two printers on each Drongo. All five guests listed both
in the Directory. Star, XWS and GVX printed on each of them, ViewPoint and
GVWin on the second. The break page and the error page came out with
the documents.

**Services 10.0.** Xerox's own server, with ITS 10.0, runs on an 8010 in
Dunnock beside Drongo, as a second server of the same domain. It takes the time
and its network number from Drongo, registers itself and its ITS in Drongo's
Clearinghouse. Its ITS, called from a port of
Drongo's External Communication Service, logs users on, and reads, sends, answers
and forwards mail, keeps files and prints, all on Drongo's services. Its other
services were not started.

**The web client.** Letters written in its Mail Manager were read in ViewPoint
2.0, XWS 3.2 and GVX 2.3.3, accents, dashes, quotes and fractions with them,
and it read the answers of the first two. It opened the desktops those
three had stored, each icon in its place.

**Floppies.** GVWin 2.2 and the Manager's file manager copied the same three
ViewPoint 2.0 sets to a drawer (130p26463, 130p26509, and 130p26480 with
130p26481, one folder split over two floppies): 81 entries, their contents,
types, creation dates and application attributes identical. GVWin sets Modified
to the time of the copy; the file manager keeps the floppy's.

Star 5.2 and the file manager copied the Star OS 5.0 floppy Help and Training #1
(130S04204), one Star wrote with Copy to Floppy, to a drawer: 31 files and
folders, the same but for one count of Star's own on the top folder, which Star
raises by one. The file manager also opened a document that Star 5.2 copied to a
floppy. All nine help, training and sample floppies of Star OS 5.0 are read
whole, 802 files and folders.

**Large files.** GVX 2.3.3 (a0cb9c8) and GVWin 2.2 (6799705) each copied an
80 MB file from a drawer to the workspace and back, unchanged. GVX mailed that
file to itself, and the copy taken from the mail was the same too (6799705). GVWin 2.2 can't
mail it: it stops answering before it connects to the Mail Service, though it
mails small documents. Printing over 64 MB is tested in Drongo's own tests only.

**Echo.** `Echo` in the Executive's Test context got its answers from all five
guests on their own network, and from all but XWS (not tried) when they were
named on a network no router knows (6799705).

**A guest that goes away.** Star 5.2 stopped with a drawer connection open was
dropped after 45 seconds. Started again, it read the drawer as if nothing had
happened (6799705).

## Booting from the network

| Machine | Reached | Drongo |
|---|---|---|
| Alto II XM, no disk | Net Executive | 0133723 |
| Dorado, no disk | Net Executive | 0133723 |
| Dolphin | Net Executive; Othello 11 with the AlphaMesa boot | 0133723 |
| 6085 | Network Executive | bb600d5 |
| 8010 | Network Executive | bb600d5 |
| 6085 | ViewPoint 2.0 Installer, installing from an Installation Drawer | c004bdc |
| 8010, SA4000 and Trident | Installer, listing the scripts of an Installation Drawer | 711eeb7 |

Cedar 6.1 on a Dorado and Tajo 11 on a Dolphin start from their own disks and
use Drongo for the time, their names and logging in (711eeb7). Tajo 11 calls its
debugger when a Clearinghouse answers it, a fault between Pilot 11 and the
Dolphin's microcode: turn on "Hide Clearinghouse" for that workstation.

## Several Drongos on one NetHub

Seen with GVWin 2.2 and a 6085, with the NetHub and each Drongo in a process of
its own. How it works is in COVERAGE.md, Several servers.

| Layout | Seen |
|---|---|
| Two domains in two organizations, a Drongo each | View Tester of `Home:Chaos` logs on, the Directory shows both organizations, a drawer on the other server opens as a group from the first domain allows, a document is copied there and printed there, and a mail note arrives for a user of each domain |
| One domain, its Clearinghouse on two Drongos, the first one stopped | Logon and the Directory work from the second. A desktop already open did nothing the first time, waited about 25 seconds, then went on |
| One domain, three Drongos: only the Clearinghouse, only files, only booting | View Tester logs on, finds the file server in the Directory and copies a document there. A 6085 without a disk boots the Network Executive from the third, whose File Service is off |
| Two domains, each Drongo on a network of its own, joined by a circuit | The second joins the first over the circuit. View Tester logs on, the Directory shows both organizations, and a drawer on the far server opens and takes a document. With the circuit stopped GVWin says "Courier error; noRouteToSystemElement"; started again, the drawer opens. Mail went across in Drongo's own test only |

Not tried: other guests, and mail to a second mailbox while the first server is
down (Drongo's own tests only).

## A real Services 11.2 server beside a Drongo

Seen on an emulated 8010 with the standard Services 11.2 floppies, on the
NetHub, with `Allow Xerox Servers` on:

- It installs, takes the time and its network number from Drongo, and is
  registered in Drongo's Clearinghouse. This works with the setting off too.
- Its Clearinghouse Service registers beside Drongo's, and `Add Domain`
  copies the organization and `PARC:Xerox` from Drongo.
- From Drongo to it: a new user, a group with its member, a new password (the
  user logs on at the real server with it), a deletion.
- From it to Drongo: a new user, a deletion, a group's new member.
- Stopped and started again, it is logged as down and up, and catches up.

A Drongo can also join a network whose only Clearinghouses are Xerox's, in
genesis or with Join Network, with the name and password of an administrator
there. Seen with a Services 11.2 server alone on its network:

- A new Drongo takes the network's number and time from it, reads all it knows,
  and enters itself there. The real server lists it, UP, as a server of
  `PARC:Xerox` after `Add Domain` on the Drongo.
- A user added at either logs on at the other, also with the first one stopped.
- A group made on Drongo and given access on the real server lets its member
  Enable on Drongo.
- A user added at Drongo and a domain added at the real server while its
  Clearinghouse was stopped are at both after it started.
- A Drongo with a domain of its own joins, and its users log on at the real
  server.

With the Services 11.0 File, Print and Mail Services on that server, a Drongo
with its own, and a ViewPoint 2.0 workstation:

- Files stored, listed, shown and retrieved with the Executive's remote
  commands, from the Drongo at the real File Service and from the real server
  at the Drongo's, come out the same, by a user who has the drawer through a
  group. The real File Service takes about 16 KB/s and gives about 50 KB/s.
- ViewPoint lists both servers' volumes and printers. A user added at the
  Drongo logs on with a home File Service on the real server, and opens a
  drawer there.
- A mail note posted at the Drongo reaches mailboxes on both servers, and so
  does one posted at the real Mail Service. New mail is read from the real one.
  Mail it could not deliver while the Drongo's Mail Service was stopped waits
  there as pending: a Xerox server asks a server that was down again after
  45 minutes.
- ViewPoint prints on both, and a Drongo printer whose target is the real
  print service passes its documents on. The real one's pages came out of
  Dunnock's 8010 laser printer, banner included.
- With a second real server in the domain, the Drongo learns of it from the
  first. A user added at the Drongo was at the second one within 15 seconds.
  Xerox servers mail each other their changes: one that runs without a Mail
  Service had not passed a new user on after two and a half minutes, and did
  when told to `Compare Databases`.

Not tried: a desktop stored at the real File Service, a mailbox moved from one
to the other, SDS servers.

Run it with `--realtime` and Drongo's Clock Offset at -29y. `Install Service`
is offered only after a start that is not the normal one (interrupt point 3).
The Mail Service's first run needs a start that is not normal, too, and
`Initialize new database`: with a normal one it stops the server. The Print
Service prints nothing until its fonts are installed (the Required Fonts
floppy) and `Start Printing` is given.

## A real Services 11.0 Mail Gateway calling Drongo's

Seen with Services 11.0 on an emulated 8010 whose RS-232-C port reaches
Drongo's gateway over TCP. The real server has the domain `PARC:Xerox`, with a
Drongo beside it that holds the mailbox; the other Drongo has `Home:Chaos`.

- Each calls the other. A note, a 7 KB note, one for two recipients and one
  with a 60 KB file arrive whole in the mailboxes on both sides.
- Of a recipient that does not exist the sender hears, also when it is the real
  server that says so.

To set it up:

1. On the 8010, a Dunnock with the synchronous serial port, a q2040 disk, and
   `serial.rs232=connect:localhost:4072`. The clock is as for Services 11.2.
2. On the server, `Add Foreign Gateway` with any number and a calling interval,
   and `Add Foreign Domain`.
3. In Drongo's Mail Service the same, with `0.0.0.0:4072` as the local gateway number.
   For Drongo to call the server, give the port `listen:4071` instead, and that
   address as the foreign gateway's number.

The server calls when mail waits, at most every 15 minutes.

## X.400 with ISODE and PP

No Xerox X.400 gateway could be run, so the partner is ISODE 8.0, whose reliable
transfer, session and transport of the time answer and call Drongo's gateway,
and PP 6.0, the X.400 mail system made for it, whose programs read what arrived.

- Drongo's message and both its delivery reports arrive, and PP reads each
  without a fault.
- What ISODE sends reaches the mailbox: notes, teletex pages, a forwarded
  message, 111 KB of text, attached files, and a report as returned mail. Of two
  recipients the one that does not exist is reported back.
- Wireshark decodes the transport, session and bind of both sides without a
  fault. It does not show the message in them.

Between two Drongos, with GVWin 2.2 at one end: New Mail brings a message from
X.400, Answer addresses its sender (`Ann Lee:Xerox%Drongo:US%%ACME`), and the
answer arrives, with a second recipient typed by hand. The one that does not
exist comes back as returned mail. No other workstation was tried.

## A ViewPoint 2.0 workstation over a serial line

VP RemoteCom is ViewPoint for a workstation away from the network: it keeps its
own users and desktop, and reaches the servers over its RS-232-C port. Seen
with ViewPoint 2.0 on a 6085 in Dunnock, no Ethernet, and one Drongo:

- The line comes up by itself, and the workstation finds the servers.
- View Tester logs on, a drawer opens, a document is copied there and back.
- A mail note is sent, and New Mail fetches it.
- With the line cut, local documents still open, and a drawer says "Cannot
  reach the Authentication Service". When the line is back the drawer opens,
  without logging on again.

To set it up:

1. In Drongo's Executive, in the Internetwork Routing Service's context, give
   `Add Circuit`. Choose a dedicated or a manually dialed circuit, `:4070` for
   where the line goes, and Yes to "Is this circuit part of a clusternet?".
   The clusternet number is a network number that nothing else uses.
2. Start the service and the circuit.
3. Install ViewPoint with the VP RemoteCom option on, and give the 6085 no
   Ethernet and `serial.rs232=connect:localhost:4070`. It needs a Dunnock whose
   6085 serial port sends synchronous frames, which 1.2.0 does not.
4. At its first start ViewPoint opens Workstation Administration, as nobody is
   registered there yet: create a desktop for each user, with the password the
   user has in the Clearinghouse.

Mail needs the workstation's clock right, as everywhere: use `--realtime`.

## A PC on the network

The PC File Service, seen with two PCs in QEMU (with a WD8003E Ethernet board) and
one Drongo, 2026-12-25. Each PC ran Xerox MS-DOS 3.1 and the PC LAN programs of
Xerox XNS PC Plus 2.0 (1989).

- `NET USE D: \\DRONGO\FILES password` connects a drive; a wrong password is
  refused.
- `DIR`, `COPY`, `TYPE`, `REN`, `DEL`, `MD`, `RD` and running a program work on
  it, and `FC /B` finds no difference between a file and its copy.
- A document with a Xerox name shows under its translated name and is read.
- Two PCs open one file: bytes one has locked are refused to the other.
- A read-only net share refuses writing. Removing one ends the drive.
- A PC cannot take the service's name, nor the service a PC's.

The PC goes on the network with `NET START RDR name` once its drivers are
loaded. The drivers are for boards of the time, none of which QEMU has: the one
used here had the WD8003E added to it.

## What the guests need

- **Clock.** Authentication refuses credentials when the guest's clock and
  Drongo's are more than 10 minutes apart. ViewPoint then says "Credentials are
  invalid". A headless Dunnock runs fast: give it `--realtime`.
- **Clock Offset** (profile section Time Service) puts the network in the
  years the software knows. Used here: Star OS 5.2 -28y, ViewPoint
  2.0 and XWS 3.2 -29y, XDE 5.0 and Harmony -40y, GVWin and GVX none. Start
  Dunnock with the same `--tod`. Guests that need different years share one
  Drongo with the workaround Clock Offset on each one's workstation entry
  instead ([audit/workstation-clock.md](audit/workstation-clock.md)).
- **Software options.** ViewPoint and XWS take their option passwords only
  while the clock is in December 1997. Type the password in Set Software
  Options, choose Set Options, turn on the options of each Product Group and
  choose Store Options for each; the SSN changes when they are stored. In
  XWS leave XWS Standalone and XWS RemoteCom off, and turn on XWS NetCom: the
  Directory has no Network without it. Star OS 5.2 takes them from the Customer
  Configuration Utility and stops at MP 7505 without them.
- **Services 10.0** needs its option passwords too, in December 1997: Clock
  Offset -29y and Dunnock with `--tod -29y --realtime`. Leave the 8010 its
  default memory, or it stops at MP 0900. For its ITS, give users the right to
  read, write, add and remove in the "ITS User Profiles" drawer.
- **Never set the clock back after that.** Star and XWS delete their options
  when the clock is earlier than the day they were stored.
- Remote System Administration, TTY and 3270 are in the Directory only while
  their applications run. Set AUTO RUN to Yes in the Loader to keep them.
- GVWin does not come back to the NetHub after Drongo restarts: restart it too.
