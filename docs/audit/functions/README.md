# Every function of the real Services code, compared with Drongo

Every decompiled function of Services 11.0, Services 11.2, SDS 12 and SDS 14 has been compared with Drongo, one by one; only the
run-time glue is left out. These ledgers give the verdict on each.

- `match`: Drongo does the same (the note says where, or with which test).
- `fixed`: it did not, and now does; the note names the test.
- `differs`: a deliberate difference, with its reason (organization passwords and MakePermanent
  among them).
- `glue`: run-time only: PARC's C run-time under GVX, the Pilot and Mesa kernel, the C library, processor and
  device heads. Nothing with service behaviour in it may be glue.
- `scope`: not compared: software options and their keys, and code
  that nothing in its program calls (`FS_marshal_*`, Filing's marshalling linked a second time into SDS 12's fsadmin5);
  the drivers of the SPARCprinter and of the 8000's own laser printers (Dunnock's 8010 has one of the two); and the windows of a GlobalView desktop for a printer attached to
  it, which are the workstation's and no service's (what they check or say of a printer is compared); and
  the drivers of floppy, tape and Write-Once disks, for which Drongo writes archive files.
- `todo`: not compared yet.

One line is one distinct function. `copies` are the programs or releases that hold the same code;
`~` marks a copy made by another compiler (the same calls, branches and constants). A function whose
SDS 12 code differs from SDS 14's has its own line, `name@sds12`. In the GVDS applications, enable
bodies and catch phrases (`NoName_*`) count with their procedure, and the compiler's `XR_*` module code is
left out. Services 11.2 procedures have no names: `Module.N` is entry N.

A line counts as compared only when that function was compared by itself with the code named in its note. Lines that
share a note with others of their ledger were judged together; the table counts them apart ("In groups", now none) and
`grouped FILE` lists them. `set` takes one function at a time.

The functions the Courier compiler made to write and read a type (`externalize_*`, `internalize_*`, `BDTread_*`,
`BDTwrite_*` in unix-filing) were compared by the layout each one's own code gives, taken out of the decompile by a
script and set against the other directions, the other release and Drongo's reader or writer; the note says the layout.

The other UNIX programs link many of the same functions. A note that begins "The same code as in p10.v5" means that a
script set this function's own decompile against the one compared there and found the same calls, tested numbers,
constants and texts in the same order ("The same layout": the same fields, for the Courier compiler's functions).
Only those with no difference at all are recorded so; the others are read one by one.

The `services110-*` ledgers hold what Services 11.0's own disks have and 11.2 lacks or has otherwise. A note that begins
"As ProcName of 11.2" means the two decompiles were set side by side: it says what is otherwise in 11.0, then what the
11.2 function's own note says. Functions whose code is equal word for word in both are not listed again.
The two disk diagnostics ledgers are the Rigid Disk Diagnostics 8.0 and 7.0, stand-alone programs for the 8000's own
disks. They are compared with Dunnock's 8010 instead: `match` there means that its disk controller, drives or floppy
drive behave as the function expects.
The two boot loader ledgers are Pilot's germs of the 8000, for its own disks and network, and the few functions that
the germs without a network or with the Trident controller have otherwise.

SDS 12's administration program `fsadmin5` is stripped. `tools/fsadmin5-sds12.names` gives its procedures' names,
found by order, instructions, calls and texts from SDS 12's p10.v5 and SDS 14's fsadm5; a few helpers without a
counterpart have names of our own.

Not listed, because they are no part of the Services: the CD's document filters, database access, help
viewer, installer and the GlobalView workstation software.

The object store under the SDS mail and Clearinghouse servers (page cache, heap file, compactor, locks) was
read for its texts, limits, errors and restart, not line by line: SQLite takes its place, so its rows are
`differs`.

`tools/mesa-pseudo.py ALL.dis MODULE [ENTRY...]` turns a `mesatools dis` listing of the Services 11.2 code,
which has no symbols, into readable pseudo-code; read the modules with it.

`tools/audit-ledger.py` keeps the lists: `next FILE` gives the next functions, `set FILE STATUS
FUNCTION... -- NOTE` records them, `count` rewrites the table below.

<!-- count -->
**19605 of 19605 functions compared by themselves. 0 more were judged in groups and are to be gone back over, 0 are left; 19210 are glue and 2576 out of scope.**

| Ledger | Functions | Left | In groups | Match | Fixed | Differs | Glue | Out of scope |
|---|---|---|---|---|---|---|---|---|
| [gvds-clearinghouse-service](gvds-clearinghouse-service.tsv) | 1391 | 0 | 0 | 390 | 29 | 447 | 525 | 0 |
| [gvds-common-software](gvds-common-software.tsv) | 2807 | 0 | 0 | 1002 | 210 | 773 | 822 | 0 |
| [gvds-mail-service](gvds-mail-service.tsv) | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 |
| [gvds-network-initialization-utility](gvds-network-initialization-utility.tsv) | 41 | 0 | 0 | 10 | 0 | 7 | 24 | 0 |
| [gvds-print-service](gvds-print-service.tsv) | 715 | 0 | 0 | 216 | 56 | 77 | 365 | 1 |
| [gvds-se-core](gvds-se-core.tsv) | 789 | 0 | 0 | 303 | 4 | 176 | 306 | 0 |
| [gvds-time-service-adjust-time-tool](gvds-time-service-adjust-time-tool.tsv) | 23 | 0 | 0 | 2 | 0 | 5 | 16 | 0 |
| [gvds-time-service](gvds-time-service.tsv) | 115 | 0 | 0 | 9 | 2 | 60 | 44 | 0 |
| [gvx-printing](gvx-printing.tsv) | 1742 | 0 | 0 | 246 | 26 | 158 | 682 | 630 |
| [services11-authentication](services11-authentication.tsv) | 83 | 0 | 0 | 47 | 0 | 21 | 15 | 0 |
| [services11-boot](services11-boot.tsv) | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 100 |
| [services11-clearinghouse](services11-clearinghouse.tsv) | 1444 | 0 | 0 | 309 | 42 | 611 | 482 | 0 |
| [services11-clients](services11-clients.tsv) | 1515 | 0 | 0 | 522 | 94 | 547 | 352 | 0 |
| [services11-esr](services11-esr.tsv) | 121 | 0 | 0 | 47 | 7 | 15 | 52 | 0 |
| [services11-executive](services11-executive.tsv) | 831 | 0 | 0 | 266 | 32 | 37 | 493 | 3 |
| [services11-external-communication](services11-external-communication.tsv) | 2192 | 0 | 0 | 436 | 59 | 237 | 1455 | 5 |
| [services11-file-service](services11-file-service.tsv) | 414 | 0 | 0 | 162 | 1 | 174 | 77 | 0 |
| [services11-internetwork-routing](services11-internetwork-routing.tsv) | 121 | 0 | 0 | 25 | 1 | 7 | 88 | 0 |
| [services11-librarian](services11-librarian.tsv) | 400 | 0 | 0 | 181 | 37 | 10 | 172 | 0 |
| [services11-mail-gateway](services11-mail-gateway.tsv) | 1117 | 0 | 0 | 241 | 23 | 297 | 556 | 0 |
| [services11-mail](services11-mail.tsv) | 1454 | 0 | 0 | 639 | 99 | 240 | 476 | 0 |
| [services11-pilot](services11-pilot.tsv) | 2443 | 0 | 0 | 177 | 10 | 51 | 2205 | 0 |
| [services11-remote-system-administration](services11-remote-system-administration.tsv) | 137 | 0 | 0 | 47 | 18 | 3 | 69 | 0 |
| [services11-server-monitor](services11-server-monitor.tsv) | 226 | 0 | 0 | 74 | 37 | 9 | 90 | 16 |
| [services11-server](services11-server.tsv) | 1822 | 0 | 0 | 436 | 53 | 700 | 481 | 152 |
| [services11-test](services11-test.tsv) | 314 | 0 | 0 | 44 | 53 | 77 | 53 | 87 |
| [services11-time](services11-time.tsv) | 61 | 0 | 0 | 3 | 2 | 41 | 15 | 0 |
| [services110-boot-loader](services110-boot-loader.tsv) | 132 | 0 | 0 | 8 | 0 | 0 | 124 | 0 |
| [services110-clearinghouse-and-mail](services110-clearinghouse-and-mail.tsv) | 1130 | 0 | 0 | 367 | 67 | 318 | 378 | 0 |
| [services110-communication](services110-communication.tsv) | 88 | 0 | 0 | 6 | 1 | 14 | 67 | 0 |
| [services110-disk-diagnostics](services110-disk-diagnostics.tsv) | 1381 | 0 | 0 | 101 | 0 | 0 | 1097 | 183 |
| [services110-earlier-boot-loader](services110-earlier-boot-loader.tsv) | 139 | 0 | 0 | 8 | 0 | 0 | 131 | 0 |
| [services110-earlier-disk-diagnostics](services110-earlier-disk-diagnostics.tsv) | 1521 | 0 | 0 | 101 | 0 | 0 | 1241 | 179 |
| [services110-esr](services110-esr.tsv) | 12 | 0 | 0 | 6 | 1 | 3 | 2 | 0 |
| [services110-file-service](services110-file-service.tsv) | 1065 | 0 | 0 | 198 | 35 | 74 | 297 | 461 |
| [services110-foreign-gateway](services110-foreign-gateway.tsv) | 174 | 0 | 0 | 0 | 0 | 70 | 104 | 0 |
| [services110-interpress](services110-interpress.tsv) | 585 | 0 | 0 | 251 | 1 | 52 | 244 | 37 |
| [services110-mail-service](services110-mail-service.tsv) | 144 | 0 | 0 | 71 | 3 | 7 | 63 | 0 |
| [services110-pc-file-service](services110-pc-file-service.tsv) | 378 | 0 | 0 | 137 | 0 | 49 | 192 | 0 |
| [services110-print-service](services110-print-service.tsv) | 686 | 0 | 0 | 201 | 0 | 62 | 274 | 149 |
| [services110-printer-engines](services110-printer-engines.tsv) | 202 | 0 | 0 | 0 | 0 | 0 | 10 | 192 |
| [services110-system](services110-system.tsv) | 178 | 0 | 0 | 0 | 0 | 0 | 178 | 0 |
| [unix-clearinghouse-client](unix-clearinghouse-client.tsv) | 2138 | 0 | 0 | 984 | 5 | 191 | 955 | 3 |
| [unix-executive](unix-executive.tsv) | 1353 | 0 | 0 | 435 | 1 | 215 | 702 | 0 |
| [unix-filing](unix-filing.tsv) | 4719 | 0 | 0 | 2367 | 46 | 582 | 1348 | 376 |
| [unix-gap](unix-gap.tsv) | 219 | 0 | 0 | 110 | 0 | 8 | 101 | 0 |
| [unix-genesis](unix-genesis.tsv) | 66 | 0 | 0 | 0 | 0 | 39 | 27 | 0 |
| [unix-logwatch](unix-logwatch.tsv) | 283 | 0 | 0 | 85 | 0 | 33 | 165 | 0 |
| [unix-mail](unix-mail.tsv) | 189 | 0 | 0 | 0 | 0 | 40 | 149 | 0 |
| [unix-time](unix-time.tsv) | 54 | 0 | 0 | 11 | 0 | 1 | 42 | 0 |
| [unix-transport](unix-transport.tsv) | 1577 | 0 | 0 | 355 | 3 | 48 | 1171 | 0 |
| [xde5-adobe](xde5-adobe.tsv) | 559 | 0 | 0 | 263 | 43 | 18 | 233 | 2 |
| Total | 41391 | 0 | 0 | 11899 | 1101 | 6605 | 19210 | 2576 |
