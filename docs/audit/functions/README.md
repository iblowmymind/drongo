# Every function of the real Services code, compared with Drongo

The owner's rule (2026-12-21): every decompiled function of Services 11.2, SDS 12 and SDS 14 is
compared with Drongo, one by one; only the run-time glue is left out. These ledgers say which are done.

- `match`: Drongo does the same (the note says where, or with which test).
- `fixed`: it did not, and now does; the note names the test.
- `differs`: a deliberate difference, with its reason (the owner's decisions among them:
  organization passwords, software options and licensing, no MakePermanent).
- `glue`: run-time only: PARC's C run-time under GVX, the Pilot and Mesa kernel, the C library, processor and
  device heads. Nothing with service behaviour in it may be glue.
- `todo`: not compared yet. "module read" or "was n/a" is what the earlier, coarser list said
  ([../../coverage](../../coverage)); it does not count.

One line is one distinct function. `copies` are the programs or releases that hold the same code;
`~` marks a copy made by another compiler (the same calls, branches and constants). A function whose
SDS 12 code differs from SDS 14's has its own line, `name@sds12`. In the GVDS applications, enable
bodies and catch phrases (`NoName_*`) count with their procedure, and the compiler's `XR_*` module code is
left out. Services 11.2 procedures have no names: `Module.N` is entry N.

A line counts as compared only when that function was compared by itself with the code named in its note. Many
lines have the same note as others of their ledger: they were read and judged together, and the note is about the
group. The table counts them apart ("In groups", part of Match, Fixed and Differs); `grouped FILE` lists them,
to be compared one by one. `set` takes one function at a time.

Not listed, because they are no part of the Services: the CD's document filters, database access, help
viewer, installer and the GlobalView workstation software.

The object store under the SDS mail and Clearinghouse servers (page cache, heap file, compactor, locks) was
read for its texts, limits, errors and restart, not line by line: SQLite takes its place, so its rows are
`differs`.

`tools/mesa-pseudo.py ALL.dis MODULE [ENTRY...]` turns a `mesatools dis` listing of the Services 11.2 code,
which has no symbols, into readable pseudo-code; read the modules with it.

`tools/audit-ledger.py` keeps the lists: `next FILE` gives the next functions, `set FILE STATUS
FUNCTION... -- NOTE` records them, `count` rewrites the table below. The order of work: Mail,
Clearinghouse and Authentication, Filing, Print, GAP, then the rest.

<!-- count -->
**3105 of 25540 functions compared by themselves. 5297 more were judged in groups and are to be gone back over, 17138 are left; 6264 are glue.**

| Ledger | Functions | Left | In groups | Match | Fixed | Differs | Glue |
|---|---|---|---|---|---|---|---|
| [gvds-clearinghouse-service](gvds-clearinghouse-service.tsv) | 1391 | 268 | 129 | 292 | 21 | 386 | 424 |
| [gvds-common-software](gvds-common-software.tsv) | 2807 | 741 | 1877 | 921 | 396 | 583 | 166 |
| [gvds-mail-service](gvds-mail-service.tsv) | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| [gvds-network-initialization-utility](gvds-network-initialization-utility.tsv) | 41 | 41 | 0 | 0 | 0 | 0 | 0 |
| [gvds-print-service](gvds-print-service.tsv) | 715 | 715 | 0 | 0 | 0 | 0 | 0 |
| [gvds-se-core](gvds-se-core.tsv) | 789 | 789 | 0 | 0 | 0 | 0 | 0 |
| [gvds-time-service-adjust-time-tool](gvds-time-service-adjust-time-tool.tsv) | 23 | 23 | 0 | 0 | 0 | 0 | 0 |
| [gvds-time-service](gvds-time-service.tsv) | 115 | 115 | 0 | 0 | 0 | 0 | 0 |
| [services11-authentication](services11-authentication.tsv) | 83 | 83 | 0 | 0 | 0 | 0 | 0 |
| [services11-boot](services11-boot.tsv) | 100 | 100 | 0 | 0 | 0 | 0 | 0 |
| [services11-clearinghouse](services11-clearinghouse.tsv) | 1444 | 359 | 0 | 296 | 34 | 338 | 417 |
| [services11-clients](services11-clients.tsv) | 1515 | 0 | 0 | 522 | 94 | 547 | 352 |
| [services11-esr](services11-esr.tsv) | 121 | 121 | 0 | 0 | 0 | 0 | 0 |
| [services11-executive](services11-executive.tsv) | 831 | 831 | 0 | 0 | 0 | 0 | 0 |
| [services11-external-communication](services11-external-communication.tsv) | 2192 | 2050 | 0 | 0 | 0 | 0 | 142 |
| [services11-file-service](services11-file-service.tsv) | 414 | 0 | 403 | 45 | 18 | 340 | 11 |
| [services11-internetwork-routing](services11-internetwork-routing.tsv) | 121 | 121 | 0 | 0 | 0 | 0 | 0 |
| [services11-librarian](services11-librarian.tsv) | 400 | 400 | 0 | 0 | 0 | 0 | 0 |
| [services11-mail-gateway](services11-mail-gateway.tsv) | 1117 | 1117 | 0 | 0 | 0 | 0 | 0 |
| [services11-mail](services11-mail.tsv) | 1454 | 1454 | 0 | 0 | 0 | 0 | 0 |
| [services11-pilot](services11-pilot.tsv) | 2443 | 659 | 0 | 0 | 0 | 0 | 1784 |
| [services11-remote-system-administration](services11-remote-system-administration.tsv) | 137 | 137 | 0 | 0 | 0 | 0 | 0 |
| [services11-server-monitor](services11-server-monitor.tsv) | 226 | 226 | 0 | 0 | 0 | 0 | 0 |
| [services11-server](services11-server.tsv) | 1822 | 869 | 152 | 205 | 1 | 591 | 156 |
| [services11-test](services11-test.tsv) | 314 | 314 | 0 | 0 | 0 | 0 | 0 |
| [services11-time](services11-time.tsv) | 61 | 61 | 0 | 0 | 0 | 0 | 0 |
| [unix-clearinghouse-client](unix-clearinghouse-client.tsv) | 2138 | 1469 | 2 | 3 | 0 | 0 | 666 |
| [unix-executive](unix-executive.tsv) | 1353 | 884 | 14 | 14 | 0 | 0 | 455 |
| [unix-filing](unix-filing.tsv) | 5261 | 1303 | 2720 | 2095 | 102 | 548 | 1213 |
| [unix-gap](unix-gap.tsv) | 206 | 165 | 0 | 8 | 0 | 0 | 33 |
| [unix-genesis](unix-genesis.tsv) | 66 | 50 | 0 | 0 | 0 | 0 | 16 |
| [unix-logwatch](unix-logwatch.tsv) | 283 | 262 | 0 | 0 | 0 | 0 | 21 |
| [unix-mail](unix-mail.tsv) | 189 | 173 | 0 | 0 | 0 | 0 | 16 |
| [unix-time](unix-time.tsv) | 54 | 38 | 0 | 0 | 0 | 0 | 16 |
| [unix-transport](unix-transport.tsv) | 1577 | 1200 | 0 | 1 | 0 | 0 | 376 |
| Total | 31804 | 17138 | 5297 | 4402 | 666 | 3334 | 6264 |
