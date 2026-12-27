# Services 5.0

Services 5.0 (1984 and 1985) for the 8000, from `compu85.net/stuff/xerox/8000/SVCS/5`, five floppies. Disk 1 has 11
unreadable sectors: they are in the initial microcode's database and in two pieces of the installer, not in any service.
Read with mesatools: `unboot` for the base services, `decompile` for them and for the Clearinghouse, Mail, File, Print,
External Communication and Server Monitor Services. Each module was set beside the one of the same name in Services 11.0.
The Interactive Terminal Service 5.0 is in [its.md](its.md).

The question was whether a Services 5.0 server or client gets along with Drongo, not whether Drongo works like it: where
the two differ in what a person sees, Drongo follows SDS and Services 11.

No Services 5.0 server was started: it does not run its services without option passwords. All of this is from its code
and Drongo's own tests.

## What it exports

| Program | Services 5.0 | Services 11.2 | Drongo |
|---|---|---|---|
| 2 Clearinghouse | 2-3 | 2-3 | 2-3 |
| 16 Clearinghouse internal | 1, procedures 24-29 | 1, 24-29 and 43 | 1, all |
| 127 Clearinghouse access control | 1 | 1 | 1 |
| 14 Authentication | 2 | 2 | 1-3 |
| 17 MailTransport | 1-4 | 4-5 | 1-5 |
| 18 Inbasket | 1 | 1-2 | 1-2 |
| 126 Mail interserver | 1-2 | 2-3 | 1-3 |
| 135 Mail Service network management | 1 | 2 | 1-2 |
| 4 Printing | 3 | 3 | 3 |
| 10 Filing | 2-4 | 2-5 | 2-6 |
| 3 GAP | 2-3 | 2-3 | 2-3 |
| 30 Network Management | 0 | 0 | 0 |
| 32 LogWatch | 0-1, procedures 1-4 | 0-1, 1-6 | 0-1, all |
| 34 Asynchronous Messages | 0-1 | 0-1 | 0-1 |
| 50, 51 Diagnostics | 0 | 1 | 0-1 |
| 49 Remote line monitor | 0 | 0-1 | not served |
| 35 TomP | 2 | 2 | not served |

49 and 35 are not served to anyone; see [COVERAGE.md](../COVERAGE.md).

## The same in both

What goes over the wire is the same in the two releases for:

- **Clearinghouse:** the arguments and results of procedures 0-42 (the two tables in `CHMUXer` that say which has what are
  word for word the same), every error, every property number (10000-10036, 20000-20007, 20101-20104) and the layout of
  what they hold (`CHEntriesImpl`, `CHEntriesExtrasImpl`), the old property numbers (`CHEntryConvertImpl`), the form
  entries are stored and compared in (`CHObjectHandler`) and the keys built into the servers (`SharedKeysImpl`).
- **Authentication:** the nine procedures of version 2. It knows credentials of types 0 and 1 only; Drongo sends no others.
- **Mail:** MailTransport 1-4, Inbasket 1 and their errors, message attributes, and program 126's stream.
- **Filing:** versions 2, 3 and 4 (`NSFileCourierUtility*`), and the serialized file (`SerializedFile4Impl`,
  `SerializedFile5Impl`).
- **Printing, GAP, Network Management, Asynchronous Messages, the time protocol:** everything.

## What was missing

- **Diagnostics 0.** The caller names only the destination and whether it wants feedback; the server runs a plan of its
  own (any number of packets for a minute, 2 to 512 bytes, incrementing data, one at a time, checked), one per caller, and
  no call names a test (`DiagServer`, `DiagClient`). Drongo answers so, one test for each machine, and asks so when Echo's
  source has no version 1; the parameters typed do not reach it, and Echo says so.
- **Mail interserver 1**, of Services before 5.0: see [mail-interserver.md](mail-interserver.md).
- **Mail Service network management 1:** GetMailboxes without sizes and GetStatistics without the release.
- **EnumerateChecksumAndGts** (program 16, procedure 43) is newer than Services 5.0, which only lists names. Drongo then
  takes the entries whole to compare them.

## Nothing conflicts

Every difference is in a version number or in a procedure one side has not got, so old and new are served side by side
and no workstation needs a setting that says which Services it expects.

One thing is refused on purpose: Services 5.0 lets anyone manage its Mail Service by program 135 and its own client sends
no credentials. Drongo wants an administrator's in both versions. Nothing in Services calls that client.

No Services 5.0 machine has been tried: this is all read from the code.
