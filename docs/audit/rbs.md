# Remote Batch Service (RBS): what the manuals say, and Drongo's plan

No RBS code survives in Services 11.2, SDS 12 or SDS 14. Sources (text
layers of the bitsavers PDFs in `pdf/xerox/xns_services`):

- Services Maintenance Guide May 1988 (610E09050), chapter 13: commands,
  procedures and full example screens (Change Partner, Change Port,
  Delete Partner/Port, List Contents, Show Partner, Show Port,
  Set/Show Interpretation, Rename Service, Show Statistics).
- Services Installation and Setup Guide May 1988 (610E09040), chapter 13:
  first run (service name, description, Confirm), Add Port, Add Partner.
- Guide to System Administration Activities May 1988 (610E09020), chapter
  14: tasks, instructions documents, file names, statistics meanings.

## Commands (RBS context)

Add Partner, Add Port, Change Partner, Change Port, Delete Partner, Delete
Port, List Contents, Rename Service, Set Interpretation, Show
Interpretation, Show Partner, Show Port, Show Statistics, plus Start
Service / Stop Service. Every "Done" is printed as `RBS: ... Done`.

### Add/Change Partner prompts, in order

- `Use existing partners to supply default values? (Y/N):` (Add only)
- `Enter name of communication partner:`, `Enter descriptive comment:`
- `Enter name of file service:`, `Enter name of file drawer for job
  submission:`, `Enter minutes between checks of job submission file drawer
  (1 .. 59):`, `Enter name of file drawer for output retrieval:`
- `Select line usage` 1 dedicated, 2 automatic dialing, 3 manual dialing, 4
  answer only
- `Restrict hours of operation? (Y/N):` then `Enter time of day when service
  begins operation (hh:mm):`, `Enter time of day when service ends
  operation (hh:mm):`
- dialing lines: `Re-create connection when how many jobs are waiting (1 ..
  32767):`, `Re-create connection after how many minutes (1 .. 59):`
- `Terminate connection if inactive for specified period? (Y/N):` then
  `Enter number of seconds of inactivity (15-32767):`
- automatic dialing: `Enter phone number to dial:`
- `Specify terminal and user security identification? (Y/N):` then `Enter
  terminal identification:`, `Enter user security identification:`
- `Select station type` 1 primary, 2 secondary
- `Select device being emulated` 1 2770, 2 2780, 3 3780
- `Select device with which we are communicating` 1 mainframe, 2 word
  processor, 3 IBM 5520 Processor
- mainframe: `Select mainframe spooling program` 1 JES (MVS), 2 POWER
  (DOS/VSE), 3 RSCS (VM/370), 4 Other; `Send SIGNON and SIGNOFF? (Y/N):`,
  `Enter SIGNON statement:`, `Enter SIGNOFF statement:`; `Select initial bid
  response` 1 NAK/ACK, 2 WACK/ACK
- 2770 with a mainframe: `Select maximum block size` 1 128, 2 256, 3 512
- `Select default interpretation of data received` 1 interpret as DP, 2
  interpret as WP, 3 interpret as XNS, 4 uninterpreted (unknown format)
- if 4: `Select File Type for file received` 1 Text (tText), 2 Unspecified
  (tUnspecified), 3 User defined (numeric value); 3: `Enter Numeric value
  for file Type: (0 .. 2147483647):`
- `Expect component selection code (DCn) to precede data received? (Y/N):`
  then `Select interpretation of print (DC1) data`, `Select interpretation
  of punch (DC2) data` (same four choices)
- `Allow to insert ETX at end of each sending file? (Y/N):`
- `Default partner option? (Y/N):`

Change Partner first lists partners: `More than one communication partner
exists. Select one of them.` numbered, `Enter choice number:`.

### Add/Change Port

`Enter RS-232-C port name:`, `Description:`, `The equipment connected to
this port is` 1 full duplex, 2 half duplex; `Does this equipment have
autodialer hardware (Y/N):`; `Select line speed` 1200, 2400, 3600, 4800,
7200, 9600 bps; `Should this line be autostarted (Y/N):`. Show Port:

    Name: RBSport
        Description: ...
              Port Use: RBS, Autostarted: No.
              Port duplex: half duplex, Line speed: 4800 bps.
              Autodialer: RS366.

### Start Service

    Starting Remote Batch Service.
    Validating Clearinghouse entry for: <name>
    Done
    RBS: <n> disk pages of scratch file space was available.
    Default partner option:NO
    More than one communication partner exists. Select one of them. ...
    Communication partner: <name>
    Communicating with IBM mainframe in 3780 mode.
    RBS: Remote Batch Service is started.

Without a port: `RBS: Failed: no RS232C port entry in profile file.`,
`RBS: Remote Batch Service needs profile information.`, `RBS: Remote Batch
Service is idle.` A non-autostarted port: `WARNING - The port is not
dedicated to RBS, conflicts may arise`.

### Show Partner, Show/Set Interpretation, List Contents, Rename Service,

Show Statistics: see the Maintenance Guide screens (13-29 to 13-40); the
texts are copied word for word into `src/exec/rbs.rs`.

## Tasks

- A task is a folder in the partner's job submission drawer holding an
  instructions document whose name begins "Instructions", data objects, and
  for mainframes a JCL document. Each instructions line is `<transmission
  type>: <document or folder name>`, types DP (EBCDIC DP), WP (EBCDIC WP),
  Foreign (uninterpreted), XNS (archive: the serialized file).
- Done tasks are deleted from the drawer; a failed one is copied to an
  error folder in the drawer and its submitter mailed an error summary.
- Received files go to the output drawer named `<time of day> (<file type>)
  <partner name>`, unless the first 100 lines hold
  `RBSRECEIVEDFILENAME:(<bytes>) <name>` or the JCL a comment
  `//*RBSRECEIVEDFILENAME:...`.

## Drongo's plan

- The RS-232-C line is a TCP connection carrying the bisync byte stream as
  a 2703 BSC line of the Hercules emulator does, so an emulated MVS/JES2
  RJE line (2780/3780) is the partner. Line usage maps: dedicated and
  automatic dialing connect out (the "phone number" is host:port), answer
  only listens, manual dialing waits for Start.
- BSC per IBM GA27-3004: ENQ bid, ACK0/ACK1 alternation, WACK, NAK and
  retransmit, EOT, DLE transparency (XNS and Foreign), ETB/ETX blocks,
  CRC-16 BCC for EBCDIC, the 2780 IRS/record limits and 3780 IGS/IRS
  compression.
- The 860 instructions/JCL documents: an 860 parser is not known to exist;
  Drongo reads text documents (and the text of a ViewPoint document when
  that can be got) and says so in COVERAGE.md.

## The line, as Hercules carries it

Hercules' 2703 BSC adapter (`commadpt.c`, `README.COMMADPT`, copies in
the container at /home/user/ref/hercules) passes the guest's bytes over a
TCP connection untouched: no SYN padding needed (SYNs, 0x32, are dropped
on read), no BCC (a read ends at ETB/ETX/ENQ/NAK or a DLE 0x6x/0x7x
sequence, with nothing after it), DLE doubled inside DLE STX transparent
text. `dial=IN` waits for a call at `lport`; `dial=OUT` calls with dial
digits giving `ip*ip*ip*ip*port`. So Drongo's RBS line is: TCP, raw EBCDIC
BSC characters, no BCC. Characters: SOH 01, STX 02, ETX 03, DLE 10, IGS
1D, IRS 1E, ITB 1F, ETB 26, ESC 27, ENQ 2D, SYN 32, EOT 37, NAK 3D; DLE
70 ACK0, DLE 61 ACK1, DLE 6B WACK, DLE 7C RVI.
