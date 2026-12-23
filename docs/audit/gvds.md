# Reading the SDS GVDS applications

SDS 12 and 14 carry the Services Mesa ported to GlobalView (`installdir*/docsvs/GVDS:_*`):
Clearinghouse and Authentication, Distributed Services Common Software (MailTransport,
Inbasket, Mail Service, Mail Gateway, file system), Print, Time, Network Initialization Utility
and SE Core. SDS 14's objects are SPARC ELF relocatables with every procedure named
(`Module.Procedure`), so they say what the nameless Services 11.2 BCDs do.

## Pipeline

1. `tools/gvds-carve.py` carves the objects out of a GVDS file (`<svc>/elfN.o`).
2. `tools/gvds/decomp-all.sh CARVED OUT` runs Ghidra headless (`GHIDRA=` its folder; 11.4.2
   was used) with `DecompAll.java` on each object, after `gfname.py` gives each module's
   `globalframe` symbol a unique name (`GF_<Module>`). `DecompAll.java` also recovers the
   hashed switch tables GVX emits (pairs of value and label, indexed by `x + 8 & mask`),
   which Ghidra leaves unrecovered, and writes `OUT.ptrs` (data words that point at code).
3. `tools/gvds/resolve.py OUT` rewrites each `elfN.c` into `elfN.r.c` with interface calls
   named: a module imports an interface with `XR_ImportInterface(name, type, n)` and keeps
   the record in its frame; a call through `record + 16 + 4k` is item k (records have four
   header words: checked, each module's `XR_ImportProcS` items are exactly the offsets it
   calls). The exporter's `XR_ExportProcS(rec, desc, code)` gives item `(code >> 8) & 0xff`
   and `desc` points at the procedure.
4. `tools/gvds/fn.sh FILE NAME...` prints named functions.
5. SDS 12's objects are SunOS a.out: `tools/gvds/aoutrel2elf.py` makes ELF relocatables of them
   before step 2; the procedures keep their names. `resolve.py` reads their form of the
   interface records too.
6. `tools/gvds/compare.py` compares the functions the ledgers list as `name@sds12` with SDS 14's:
   the calls, the numbers tested, call arguments and constants, in order. What it lists as different
   is read by hand; a row it calls alike is marked with SDS 14's finding and the number of steps
   compared. It does not see field offsets, nor which text or atom an address stands for. Message keys
   moved between the releases: `tools/gvds/messages12.py` lists the texts SDS 12 has inside its
   programs, and `--messages` pairs the keys by text.

The GVX base (the client side: CHStubInternal, XName, DESFace, Courier) is
`installdir.Solaris/sharedxws/GVXPackage`, an unstripped SPARC executable; Ghidra reads it the
same way.

## What is where (SDS 14)

- Clearinghouse elf0: Authentication server (`AuthRemoteProgramImpl`, `AuthServerOpsImpl`,
  `KeyStoreImpl`) and Clearinghouse server (`CHServerDispatcher`, `CHADC`, `CHReader`,
  `CHEntryConvertImpl`, `CHPolicyImpl`, `CHAntiEntropyImpl`, `CHMailer`, Executive `ChSvc*`).
- Common Software elf0: RName, MailTransport, Inbasket, MailFormat stubs; elf2: Mail Service
  (`MS*`) and Mail Gateway (`MGW*`); elf3: file system, VM, stable storage.
- Print elf2 `NSPrintImpl`; elf3 `PSExec*`, `PSCommand*`; elf6 `StatusQueueImpl`.
- SE Core elf1 `NSExecImpl`, `SelfRegImpl`, `LogWatch`, `SendMsg`. Time elf0 `TimeServer*`.
  Network Initialization Utility elf0 `GenesisUtil*`.
- Outside the GVDS folder: GVX's own printing (queue, spooler, Interpress interpreter, desktop windows), in
  [functions/gvx-printing.tsv](functions/gvx-printing.tsv).

## Clearinghouse dispatcher

`CHServerDispatcher.RealDispatch` cases are the Courier procedure numbers (0 RetrieveAddresses,
1 ListDomainsServed, 2 CreateObject, 3 DeleteObject, 4 LookupObject, 5-8 ListOrganizations,
ListDomain, ListObjects, ListAliases, 9 ListAliasesOf, 10 CreateAlias, 11 DeleteAlias,
12 AddGroupProperty, 13 AddItemProperty, 14 DeleteProperty, 15 ListProperties,
16 RetrieveItem, 17 ChangeItem, 18 RetrieveMembers, 19 AddMember, 20 AddSelf,
21 DeleteMember, 22 DeleteSelf, 23 IsMember; 30-41 the access list program 127). Internal
return codes are Courier problem numbers by range (see COVERAGE, Clearinghouse).
