# Drongo coverage ledger

This ledger shows, item by item, what Drongo has been checked against and what is still missing. It is kept with the code: a commit that adds or checks an item updates its row.

## Sources

| Source | Where it came from | Services whose code it holds |
|---|---|---|
| Services 11.2 | bitsavers `Services_11.2_imd.zip`; `ServicesTriDLion.boot` unbooted and every configuration BCD disassembled with mesatools (`mesatools info`, `mesatools dis`) | **ServicesBaseConfig** (215 modules: Executive, terminal, prompts, server commands, Filing/CH/Auth client stubs, time server, scavenger, Copy Volume, self registration, network management); **DistSvcConfig** (158: Clearinghouse server and its database, Authentication server, Mail Service with MailTransport, Inbasket and interserver forwarding, Mail Gateway with X.400 P1/P2 and Hayes dialing); **ECServiceConfig**, RS232CCommon, CIU heads (External Communication); **SMServiceConfig** (Server Monitor); **LibrarianService**; **ESRConfig**; **GreeterConfig** (TTY greeter); CommSvcComSoft (IRS utilities); DiagnosticsConfig (Test); the `.messages` files |
| SDS 14 (GlobalView 2.1 CD) | bitsavers `bits/Xerox/XSoft/GVX`, Solaris ELF, translated to C with the gvx-port translator | Filing 4/5 servers `p10.v4`/`p10.v5`, `fsadm5`, GAP 3 server `p3.v3`, Executive `scsx/58adm` and its scripts, genesis `init_genesis`, message catalogs |
| SDS 12 and 14 GlobalView Distributed Services (GVDS) | `installdir/docsvs/` on both CDs (GVX `newAppls`): NS-file containers of SPARC relocatables, carved with `tools/gvds-carve.py` (ELF with symbol names in SDS 14, SunOS a.out in SDS 12) and read with `llvm-objdump -d -r` | The Services Mesa code ported to GlobalView: **GVDS: Clearinghouse Service** (49 modules: CHServer, AuthServer, AuthRemoteProgramImpl, AuthServerOpsImpl, KeyStoreImpl …), **GVDS: Distributed Services Common Software** (86: Mail Service, MailTransport and Inbasket servers, Mail Gateway, MCH volume and file system), **GVDS: Mail Service**, **GVDS: Print Service** (43: NSPrintServerConfig, NSPrintImpl, NSPrintCourierServerImpl, NSPrintCourierUtilityImpl, PSExec status, profile and swap space, local printing), **GVDS: Time Service** (NSTimeServerImpl, TimeServerImpl, TimeServerClockImpl), **GVDS: Network Initialization Utility** (genesis), **GVDS: SE Core** (the Services Executive core, NSDevice, self registration), and the Adjust Time Tool; native `p32.v1` (Courier program 32, server log watch), `p2552.v1`, `setty` (SE TTY ports) |
| SDS 12 (GVX 1.0 CD) | bitsavers `300E45620_GVX_1.0.iso.gz`, SunOS a.out made ELF with `tools/aout2elf.py`, then the same translator | `p10.v4`, `p10.v5` (with symbols), `fsadmin5` and `p3.v3` (stripped), `scsx/58adm`, `init_genesis`, MailGV2Unix (`gvxsend`, `gvxdecode`), `xnshelper`, Interpress printer fonts |
| GlobalView 2.3 Mesa sources (Fuji Xerox, Japanese) | the owner's `fx_sources.zip` (66 folders, 1263 `.mesa`, 1678 `.bcd`) | Workstation side of the services, as source: **AServices** (Filing client `NSFileCourierClientImpl`, `NSFileDistImpl`, `DistributedSessionImpl`, `FilingSessionImpl`, `NSDataStreamImpl` bulk data, `NSFile`/`NSAssignedTypes` interfaces and errors, `NSName`, `NSPrint`, `Auth`, `PaperTypes`); **APilot** (Courier `CourierImplC`, `CourierProtocol`, newer `NSDataStreamImpl`, `NSConstants` sockets, `Stream`, `PacketExchange`, `TimeImpl`); **AMesa**/**WSTool** (`WSInfo` socket 24 protocol and its survey client); **Temp** `SetTimeImpl` (Time Protocol client); **RemotePrinting** (Printing 3 client back end); **ABWS** (`StarFileTypes`, `BWSFileTypes`, `DirectoryFileTypes`, `WSFujiTypesExtra20/22`, desktop code); **Cusp** `ProtoStarFileTypes`; **DFetch** (Courier program 70, an XDE Exec tool, not a Services service); **FTPServer** (GVWin host bridge to NSFile, not an XNS service). Every other folder was searched for service clients: `NSName` keeps names to 40/20/20 bytes with `:` and `*` as Drongo does; `Auth` is the client library's interface (its CallProblem numbering is the library's own, not the wire's; the wire follows Authentication 2 and the SDS server); **RemotePrinting** `BackEndAImpl` sends printObjectName, createDate and senderName, then all ten options (size, empty recipient, message = phone, copies, pages [1, 65535], medium, priority normal, release key 177777B, staple false, twoSided), retries busy and other errors 5 times 5 s apart, asks status by request ID and printer properties every 180 s: Drongo takes all of it; **UXPrint**/**PCPSPrint** are UNIX and PostScript print back ends, not XNS; **AMDI**/**CvPDF** mail coversheet attributes are the workstation's own file attributes for mail notes (MailFormat and the Mail Service interfaces are not in the set); **AMesa** `AddressTranslation` and **APilot** `PacketExchange` are interfaces only. There is no Clearinghouse, Mail Service, Gateway, GAP or External Communication protocol code in the sources |
| PARC archive | xeroxparcarchive.computerhistory.org | Courier `.cr` specs (Filing5, CHOps3, CHACLOps1, Authentication2, Printing3, MailTransport5, Inbasket2, Time2), the Cedar port of the Services Executive (NSExec, NSTTY, TextInput) |
| bitsavers manuals | `pdf/xerox/xns_services` | Services 10 library (every service booklet and the cumulative index), Services 11 release document, 1988 installation, maintenance and administration guides, 1983 System Administrator Handbook |
| XDE 5.0 (project management floppies) | bitsavers `bits/Xerox/8010/xde_5.0.zip`, DMK floppies converted and read with Drongo's floppy reader, BCDs disassembled with mesatools | **LibrarianService**, **AdobeService** (20 modules: AdobeServerControl, AdobeCourierServerImpl, AdobeServerInternals, ParseSystemDescriptionImpl, AdobeUpdaterImpl, AccessCHImpl, BackupImpl …, no symbols), the client tools LibrarianTool and Adobe; the Project Management Services System Administrator's Guide 610E00220 (`pdf/xerox/xde`) |
| PARC Cedar Adobe | `_cdcsl_93-16_/1/cedar/release/{adobe,xnsadobe,crrpc}` | Adobe2.cr, the Sirocco stubs (AdobeP75V2ClientImpl hand-edited to talk to the XDE service), CrRPCBuggy (the service reads no sink descriptor), ARAccessImpl (AR files) |
| devhawala/dodo | read only, last resort | only the network number parsing was looked at |

SDS 12's GVDS objects (SunOS a.out) carry module names but no procedure names, so the reading is done on SDS 14 and SDS 12 is compared by module. Every SDS 12 module is in SDS 14 (renamed only: `KCHSMessagesFileConfig` → `CHSMessagesFileConfig`, `Compactor` → `CompactorImpl`; `DAuthCHService` is the a.out's data part). SDS 14 adds: Common Software `LKAMImpl`, `LogDisplayImpl`, `MCHSupport`, `MSBucketsImpl`, `MSMessageFileConfig`, `MailServiceConfig`; Print `ForLocalPrinting`, `SEUIApplicationFolderImpl`, `StatusHandlerMsgConfig`, `StatusQueueImpl`; SE Core LogWatch (`LogWatch1*`, `SvsLogWatch1*`, `ServerCharWatchImpl`) and SendMsg 2 (`SendMsg2DescImpl`, `SendMsgClient2Impl`); Time `TimeServerMessagesImpl`; Network Initialization `GenesisUtil`. So what an SDS 12 server does is a subset of SDS 14's, and Drongo follows SDS 14 where they differ.

No code exists in these sources for the Internetwork Routing Service itself or the Remote Batch, Interactive Terminal and 850/860 Gateway Services: for those Drongo follows the manuals and the protocol specs, and says so in their rows. The Print Service does have code: SDS 12 and 14 carry it as GVDS: Print Service (an earlier version of this ledger missed the `docsvs` folder and said otherwise).

Missing pieces: Services 11 `ServicesCommonSoftware.messages` (the Executive's own message texts) is not on the partial floppy set, so messages printed by key in NSExec use the manuals' or SDS's words.

## How the check is tracked

Commands are only one part of it. For each service, every module (Services 11) and every function (SDS 12, SDS 14) is listed in an inventory with the Drongo code that answers for it, and read for its protocol handling, state machines, errors, timings, storage and server behaviour:

- [Services 11.2 modules](coverage/services11-modules.md), by service.
- [SDS 12 and 14 programs](coverage/sds-programs.md), by program, SDS 12 and 14 side by side.
- Statuses are kept in [coverage/status.tsv](coverage/status.tsv); `tools/coverage-inventory.py` writes both inventories from it.

What each reading found, and what Drongo changed for it, is written under the service's heading in "Behaviour by service" below.

## Status words

- **open**: not yet read in the sources' code.
- **read**: the code was read and what it does is written down here; Drongo not yet changed to match where it differs.
- **checked**: compared with the code of the named source, with a test that fails without the behaviour.
- **done**: implemented from the manuals and protocol specs, not yet compared with decompiled code.
- **missing**: not in Drongo yet.
- **n/a**: needs hardware Drongo does not have (a tape drive, a CIU line); said why in the row.
- **out of scope**: the owner chose not to have it (Services software options: product factoring, option passwords and licensing).

## Executive command line

| Item | Source | Status |
|---|---|---|
| Prompt `>`, `!` when enabled, context acronym first | Services 11 NSExecBImpl entry 29 | checked |
| `?` echoes, lists, then refills prompt and line | NSExecBImpl entries 29, 10, 7 | checked (9ef9afe) |
| Help layout: 8-space indent, `, ` joins, verbs-only when nothing typed, a line per verb otherwise, context group, blank line, server group, other contexts last, current context left out | NSExecBImpl entries 22, 26, 33, 34, 14, 20, 7; 1988 Guide to System Administration Activities p. 3-9 | checked (9ef9afe) |
| Nothing matches `?` | SDS 14 `58adm` list_selected_commands "No such command available" | checked (Services 11 key 59 text not available) |
| Flashing `?` (4 times) on what cannot be taken; line stays | NSExecBImpl entry 4; SDS `flash_qm` | checked (9ef9afe) |
| SPACE completes, extends to the common prefix, ignored with no word begun | NSExecBImpl entries 24, 12, 17, 16 | checked (9ef9afe) |
| ESC completes without running, RETURN completes and runs | NSExecBImpl entry 18; Handbook 1983 p. 1-17 | checked |
| BACKSPACE/DEL, Ctrl-W, Ctrl-X, Ctrl-C | NSExecBImpl entry 29; Handbook p. 1-19 | checked |
| "(more?)" at a full screen, any key goes on, Ctrl-C cancels | Handbook p. 1-19; NSTTY SetPagination | done (page length 23 assumed) |
| Passwords echo `*` | TextInput GetText echoStars; Handbook p. 1-20 | checked (4e42768) |
| Prompt defaults shown after the colon, first key replaces, editing keys keep | PARC TextInput.mesa | done |
| `?` inside a prompt calls the prompt's help | PARC TextInput.mesa helpProc; Services 11.2 TextInputImpl (status proc entry 56 raises on `?`; GetChoice entry 45 catch puts `?`, CR, helpProc, then the list and prompt again) | done (passwords keep `?` as a character: not read from code) |
| Question prompts end `:  ` (two spaces) | TextInputMessagesImpl "<1>:  ", "<1> (<2>):  " | done |
| Numbered choices: title and choices 8 blanks in, number padded to 5 columns, prompt `        Enter choice number: ` / `Enter one or more choices: ` | TextInputImpl entries 9, 23, 45, 40 (PutBlanks 8; 4/3/2 blanks after 1/2/3-digit numbers) | done |
| Choice out of range answered ` Enter a number between 1 and n`, prompt again without the list | TextInputImpl entry 45, message 3 | done |
| A choice's default is typed in after the prompt | TextInputImpl entry 45/19 (default + 1 as initial text) | done |
| Wrong multiple choices answered `Invalid Choices` | TextInputMessagesImpl text; which of "Invalid Choices"/"Invalid Range" GetChoices uses not traced | done (message choice inferred) |
| Wrap of long help lines | NSTTY line width | done (wraps at 80 under the indent; Services wrapping code not decoded) |
| SDS 14 Executive differences (3-space indent in its listings and command outputs) | `58adm`, scsx scripts | not followed: Drongo follows the Services Executive |

## Genesis and server identity

| Item | Source | Status |
|---|---|---|
| First boot asks network number, server name, description | Installation and Setup Guide 1988 step 7 | checked (4e42768) |
| Network number forms: decimal, `1-034` groups, hex `H`, octal `B` | PARC TextInput GetNetworkNumber; SDS `Convert`; SDS `init_genesis` | checked (4e42768) |
| First administrator and home File Service | SDS `init_genesis`, CHS genesis step 9 | done |
| Server registration texts | SDS `RegServer`, `58boot` | done |

## Courier programs

| Program | Version | Procedures | Drongo | SDS code | Status |
|---|---|---|---|---|---|
| Clearinghouse (2) | 2, 3 | 0 RetrieveAddresses … 23 IsMember (24) | all 24 | `Clearinghouse3_*` in scsx `Register`; PARC `CHOps3.cr`; SDS 14 `CHServerDispatcher.RealDispatch` | done; compared procedure by procedure 2026-12-20 (arguments, results and errors as CHOps3; dispatch as SDS, see Clearinghouse) |
| CHAccessControl (127) | 1 | 30 … 41 (12) | all 12 | `CHAccessControl1_*` | done |
| Authentication (14) | 1, 2, 3 | 0, 1 GetStrongCredentials … 8 DeleteSimpleKey | all 9 | `Authentication3_*` | done; version 3 differences to check |
| Filing (10) | 4, 5 | 0 Logon … 23 ReplaceBytes (24); 21 SetService v4 only | all; SetService on v4 only, as SDS p10.v5 has none | `FS_*`, `Filing5_*_Server` | done; procedure-by-procedure comparison with `p10.v5` open |
| Filing (10) | 6 | | not served | none in SDS 14 | n/a until a client needs it |
| Printing (4) | 3 | 0 Print … 3 GetPrinterStatus | all 4 | GVDS Print Service `NSPrintCourierServerImpl`, `NSPrintImpl` | done, see Print Service |
| MailTransport (17) | 4, 5 | 0 ServerPoll … 9 EndPost (5); 0 … 7 (4) | all | GVDS Common Software `MailTransportServerImpl`, `MTBCImpl` (4) | done, see Mail Service |
| Inbasket (18) | 1, 2 | 0 ChangeMessageStatus … 10 GetSize (2); 0 ChangeStatus … 8 Retrieve (1) | all (MakePermanent added) | GVDS Common Software `InbasketServerImpl`, `InbasketOld*` (1) | done, see Mail Service |
| GAP (3) | 2, 3 | Reset, Create, Delete | 0, 2, 3 | `gapbase/p3.v3` | done; compared with `p3.v3` (see Remote System Administration) |
| Librarian (20) | 1, 2 | 0 … 12 (13) | all 13 | none (Services 11.2 LibrarianService) | done, see Librarian |
| Adobe (75) | 2 | 0 GetNextSubmitNumber … 22 MakeAcceleratorFileForField (23) | all 23 | none (XDE 5.0 AdobeService.bcd; PARC Adobe2.cr and AdobeP75V2ClientImpl) | done, see Adobe |
| Network Management (30) | 0 | 1 … 32 (22 served by Services) | 1 (boot and current time), 2 (build time), 3 (memory), 4 (version), 5 (programs), 6-8 (drives, volumes, boot files, as a diskless server), 18 (console message), 21-24 (Executive sessions, services, service state, logged-on user) | none (Services 11.2 `NetMgtServiceImplA`-`E`) | done for every procedure a client in the sources calls; 10-17, 31, 32 not served (see Network Management) |
| Time (15) | 2 | broadcast request | served | — | done |
| Echo (IDP type 2, socket 2) | — | echo request → reply | served, counted for Show Ethernet Statistics | — | done |
| Boot (SPP/Simple) | — | | served | — | done; 8010 and 6085 boot to the Network Executive |

### Courier programs a Services 11.2 server exports

Every `Courier.ExportRemoteProgram` call in the Services 11.2 configurations (`mesatools dis`, the constants pushed before `Courier[6]`: program as a LONG, then the lowest and highest version). This is the full list of what a Services 11.2 server answers over Courier; Drongo must answer each one a client of an older or equal Services can call.

| Program | Versions | Exporter (configuration) | Drongo |
|---|---|---|---|
| 2 Clearinghouse | 2-3 (from globals) | `CHAdminAImpl` (DistSvcConfig) | served |
| 16 Clearinghouse internal | (from globals) | `CHAdminAImpl`, dispatched by `CHServerDispatcher` 19 | not served: interserver replication between clearinghouses, which Drongo does not do. Read (SDS 14): procedures 24 DumpObject, 25 EnumerateObjects, 28 NewDumpObject, 42 GetDomainSize and 43 EnumerateChecksumAndGts are `CHReader`'s, used by `CHAntiEntropyImpl` (DoItWithServer compares checksums and global timestamps with another replica and fetches what differs); updates also travel by mail (`CHMailer`, `CHIntentionImpl`). Drongo keeps one replica per domain |
| 127 CHAccessControl | (from globals) | `CHAdminAImpl` | served |
| 142 Clearinghouse network management | 1 (SDS 14 exports [1, 1]) | `CHNetMgtServerImpl` | not served. Read 2026-12-20 (SDS 14, named): remote control of the server's `CHPolicy` table: procedures 16-24 change a value, list values, operations and statistics (`GetVals`, `GetOps`, `GetStats`), set an operation allowed (`SetAllowed`), wait for no operation, make a value or operation permanent and list the permanent ones (`MakeVarPermanent`, `EnumeratePermanent`), set an instance limit (`SetInstanceLimit`); others NoSuchProcedure. The caller must give strong credentials (else error 1) and be the server itself or pass the Clearinghouse access check (error 2; 5 when the server's own entry cannot be read). Drongo has no `CHPolicy` table (see Clearinghouse), so there is nothing for it to read or set, and no client of it is in any source |
| 14 Authentication | (AuthInternal) | `AuthRemoteProgramImpl` | served |
| 17 MailTransport | 4-5 | `MailTransportServerImpl` | served |
| 18 Inbasket | 1-2 | `InbasketServerImpl` | served |
| 126 Mail interserver | 2-3 | `MSInterserverImpl`, `MSInterserverBCImpl` | served: QueryUp, SendCacheFlush (also expedited on socket 26), RemoteCreateMailbox, version 3 ForwardMessage (the forwarded stream delivered here); version 2 ForwardMessage refused after its name check; Drongo does not send to another Mail Service yet; see [audit/mail-interserver.md](audit/mail-interserver.md) |
| 135 Mail Service network management | 2 | `MSNetMgtCourierImpl` | not served. Read 2026-12-20 (SDS 14 Common Software, named): exported as versions [2, 2]; `GetProcInfo` keeps version 1's procedures (0x10-0x19) beside version 2's 0-12 (0x20-0x2c). Its workers are the Mail Service's own controls and counts: `GetMailboxes` (new and old forms), `GetDelays`, `GetMessageLengths`, `GetServers`, `GetStatistics` (new and old), `GetPolicyControls`, `SetPolicy`, `GetLogging`, `SetLogging`, `CreateMailbox`, `DeleteMailbox`, `NetMgtFlushCHUpdates`, `ForceActivation`; the caller must give strong credentials (error 9 otherwise) and pass an access check. Not decoded: each procedure's argument and result layout (the descriptions are frame slots not yet mapped to their `Describe` procedures). No client of it is in any source available here; Drongo's Mail Service is managed from its Executive and management API |
| 32 LogWatch | 0-1 | `CourierServerLogWatch` (DistSvcConfig); SDS 14 `docsvs/p32.v1` (LogWatch1, version 1, with symbols) | not served; see below |
| 139 Event Site Registration, 140 Event Site Notification | 0 | `ESRRegisterServer`, `ESRTransmitServer` (ESRConfig) | served: 139 procedures 0-4 with a kept recipient store, 140 procedure 0 for the Server Monitor's IRS phone-line event; Drongo sends no reports of its own yet (see Server Monitor) |
| 34 Asynchronous Messages | 0-1 | `AsynMessagesImpl` (SMServiceConfig) | served: procedure 0, the text and sender into the server log; Drongo does not send it yet (see Server Monitor) |
| 20 Librarian | 1-2 | `LibCourierServImpl` | served |
| 49 Remote line monitor | 0-1 | `RemoteLineMonitorServer` (RS232CCommon) | not served, not decoded |
| 50 Diagnostics server, 51 Diagnostics client | 1 | `DiagServer`, `DiagClient` (DiagnosticsConfig) | not served, not decoded |
| 35 TomP (`TomPImpl`) | 2 | ServicesBaseConfig | not served: decoded (a registry of measurement objects; Services registers only "Timer"), but no module or configuration in the sources calls it, Server Monitor included (see Network Management) |
| 30 Network Management | 0 | `NetMgtServiceImplA` | procedures 1-8, 18 and 21-24 served; 10-17, 31 and 32 not (see Network Management) |
| 3 GAP | 2-3 | `GateStreamService` | served |
| 10 Filing | (from a table) | `NSFileCourierServerImpl` | served (4, 5) |
| (from a record) | | `XStreamImpl` (MailStubConfig) | not read |

SendMsg: SDS 14 SE Core calls Courier program 1421 version 1 (`SendMsgClientImpl`: SendMessage [CARDINAL, XString, CARDINAL] and SendTextMessage [CARDINAL, XString, XString, CARDINAL], each returning a CARDINAL) and program 2552 version 1 (`SendMsgClient2Impl`, answered by the native `docsvs/p2552.v1`). Both are SDS plumbing between the GlobalView Services and the UNIX side ("SendDataToTool"); no Services 11.2 module exports either, so Drongo has nothing to answer.

LogWatch (32): SDS 14's `p32.v1` names the procedures: 1 CharsCallBack [LONG, BOOLEAN, BOOLEAN, SEQUENCE OF UNSPECIFIED] (the server calls the watcher back with log text), 2 CheckMyAddr [] , 3 StartWatcher [credentials, verifier, CARDINAL, enumeration, CARDINAL], 4 StopWatcher [enumeration, LONG], 5 CheckLogging and 6 SetLogging [credentials, verifier, CARDINAL, BOOLEAN]. Results: CheckMyAddr [BOOLEAN, BOOLEAN]; StartWatcher [enumeration, LONG]; CheckLogging [enumeration, BOOLEAN, CARDINAL]; CharsCallBack [BOOLEAN]. `p32.v1` is only a bridge: each call is passed to the GlobalView side (`SvsLogWatch1_*`, SE Core's `LogWatch` module, which keeps the Services log) and the watcher is called back with log text (`UnixLogWatcher` adds the UNIX logs). Drongo keeps its log in the Executive's Show Log; serving LogWatch would need the SE Core module read as well. SE Core read 2026-12-20: `SvsLogWatch1Impl` is the GlobalView side of the bridge (internal program `SvsLogWatch1`: PostEntry, StartWatcher, StopWatcher, CheckLogging, SetLogging, ChangeLogSize); StartWatcher takes log types 0 and 1 to two different watchers (type 0 also writes "Obsv started" to the log; which of the two is the UNIX logs' `UnixLogWatcher` was not settled), any other type answers 0; CheckLogging answers 4 when the log is not known, else whether logging is on and the log's start time; SetLogging turns `ServerLog.WriteLogEntry` on or off; `SendDataToTool` calls the watcher back with `LogWatch1.CharsCallBack` over Courier program 32 version 1 at the watcher's address. Open: `p32.v1`'s own code (the enumerations' values, how a watcher is numbered, how log text is cut into callbacks) is in the decompiled set this session could not fetch (`decomp-svc11-sds12-sds14.tgz`, 18 MB), so LogWatch is not served yet.

## Executive commands

Every command named by the Services 10 manuals (cumulative index), the Services 11.2 code (server command strings in the boot file, command names in the `.messages` files) and the SDS 14 Executive's command scripts, against Drongo. Drongo-only commands are its additions in Xerox style.

| Command | Services 10 manuals | Services 11.2 code | SDS 14 | Drongo |
|---|---|---|---|---|
| Activate Service | yes | yes |  | done |
| Add Alias | yes |  |  | done |
| Add Boot Preset |  |  |  | done |
| Add Circuit | yes |  |  | done |
| Add Communication Interface Unit | yes | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| Add Configuration | yes |  |  | done (850/860 Gateway Service, manual-sourced) |
| Add Domain | yes |  |  | done |
| Add File Drawer | yes |  |  | done |
| Add Foreign Domain | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Add Foreign Gateway | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Add Fujitsu 6650 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add Group | yes |  |  | done |
| Add Hitachi 560 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add Host File Drawer |  |  |  | done |
| Add IBM 3270 Host | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add Mailbox | yes |  |  | done |
| Add Management Token |  |  |  | done |
| Add Member | yes |  |  | done |
| Add Monitored Server | yes | yes |  | done |
| Add NEC 6300 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add Partner | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Add Port | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Add Print Service | yes |  |  | done (after Enable Manual Registration) |
| Add RS232C Port | yes | yes |  | done |
| Add Siemens 9750 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add Univac 50 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Add User | yes |  |  | done |
| Add User Notification | yes | yes |  | done |
| Add Workstation | yes |  |  | done |
| Add X.25 Network | yes |  |  | done (Internetwork Routing Service booklet's Form IRS1 screen, manual-sourced: no IRS code exists) |
| Assign Fujitsu 6650 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Assign Hitachi 560 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Assign IBM 3270 Default Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Assign IBM 3270 Host | yes |  |  | done (the 10.0 name; Services 11 calls it Assign IBM 3270 Default Host, which Drongo has) |
| Assign NEC 6300 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Assign Siemens 9750 Default Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Assign Univac 50 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Backup | yes |  |  | done (CHS: to any File Service's Clearinghouse drawer, two versions kept) |
| Backup Databases |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Backup File System | yes |  |  | done (increments to a rigid backup volume; Stop Backup ends one early) |
| Backup Server Monitor | yes | yes |  | done |
| Backup Systems |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Cancel Document | yes |  |  | done |
| Change Circuit | yes |  |  | done |
| Change Communication Interface Unit | yes | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| Change Configuration | yes |  |  | done (850/860 Gateway Service, manual-sourced) |
| Change Default | yes |  |  | done |
| Change Domain Access | yes |  |  | done |
| Change FieldList |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Change File Drawer | yes |  |  | done |
| Change Foreign Gateway | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Change Fujitsu 6650 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change Group Access | yes |  |  | done |
| Change Hitachi 560 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change IBM 3270 Host | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change Location of ARs |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Change NEC 6300 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change Organization Access | yes |  |  | done |
| Change Partner | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Change Password | yes |  |  | done |
| Change Port | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Change Print Service | yes |  |  | done (after Enable Manual Registration) |
| Change Profile | yes | yes | yes | done |
| Change RS232C Port | yes | yes |  | done |
| Change Sampling Rate | yes | yes |  | done |
| Change Siemens 9750 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change Univac 50 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Change User | yes |  |  | done |
| Change Volume | yes | yes |  | done |
| Change X.25 Network | yes |  |  | done (Internetwork Routing Service booklet's Form IRS1 screen, manual-sourced: no IRS code exists) |
| Checkin Libject |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| CIU | yes | yes |  | done (Test: waits for an 873 boot request; Drongo emulates no CIU) |
| Close Volume | yes | yes |  | done |
| Compare Databases | yes |  |  | done (both ways over the Clearinghouse protocol; see Clearinghouse below) |
| Copy Container | yes |  |  | n/a (copies a floppy increment; Drongo backs up to rigid volumes only: "No floppy drive can be found.") |
| Copy Volume | yes | yes |  | done (volume onto volume; neither online) |
| Create Database |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Create Volume | yes | yes |  | done |
| Deactivate | yes |  |  | n/a (Services 10 booklet's name for Deactivate Service) |
| Deactivate Service | yes | yes |  | done |
| Delete | yes |  |  | done |
| Delete Alias | yes |  |  | done |
| Delete Any RS232C Port |  | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| Delete Circuit | yes |  |  | done |
| Delete Communication Interface Unit | yes | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| Delete Configuration | yes |  |  | done (850/860 Gateway Service, manual-sourced) |
| Delete Desktop | yes |  |  | done |
| Delete Domain | yes |  |  | done |
| Delete File Drawer | yes |  |  | done |
| Delete Files | yes | yes |  | done |
| Delete Font | yes |  |  | done |
| Delete Foreign Domain | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Delete Foreign Gateway | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Delete Fujitsu 6650 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete Hitachi 560 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete IBM 3270 Host | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete Mailbox | yes |  |  | done |
| Delete Management Token |  |  |  | done |
| Delete Member | yes |  |  | done |
| Delete NEC 6300 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete Obsolete Backup Increments | yes |  |  | done |
| Delete Old Versions | yes |  |  | done |
| Delete Partner | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Delete Port | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Delete Remote Files | yes | yes |  | done (coresident File Service directly, another server's through Filing 5/4) |
| Delete Remote Server's Event Recipient |  | yes |  | done (procedures 4 and 1 of the monitored server's Event Site Registration, entity 2; see Server Monitor) |
| Delete RS232C Port | yes | yes |  | done |
| Delete Scavenger Log | yes | yes |  | done |
| Delete Siemens 9750 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete Target Print Service |  |  |  | done (Drongo: the printer prints its own documents again) |
| Delete Test Pattern | yes |  |  | done |
| Delete Trace |  |  | yes | checked, done (SDS 14 scsx DeleteTrace: removes NAME_* and NAME.*, keeps the control file) |
| Delete Univac 50 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Delete Volume |  |  |  | done |
| Delete X.25 Network | yes |  |  | done (Internetwork Routing Service booklet's Form IRS1 screen, manual-sourced: no IRS code exists) |
| Describe RS232C Port | yes | yes |  | done |
| Destroy AR System |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Destroy Database |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Disable | yes | yes |  | done |
| Display Bad Page Table | yes |  |  | n/a (offline disk diagnostics; Drongo has no disk packs) |
| Display Summary Log |  | yes |  | done (Test's Floppy) |
| Echo | yes | yes |  | done (Test: Services 11.2 SCS Echo Diagnostics strings) |
| Eject Floppy |  |  |  | done |
| Enable | yes | yes | yes | done |
| Enable Manual Registration | yes |  |  | done |
| Examine UpdateList |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Expunge Mail Gateway | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Expunge Service | yes | yes | yes | done (at `drongo <prefix> --interrupt`; deletes CH domains, printers, mailboxes, ports, circuits; FS keeps drawers as Services did) |
| Find DataBase/Service |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Floppy | yes | yes |  | done (Test: the inserted image, never written) |
| Force Backup | yes |  |  | done |
| Get Default User File |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Insert Floppy |  |  |  | done |
| Install Font |  |  |  | done |
| Install From Floppy | yes |  |  | done |
| Install Service | yes | yes | yes | done (no floppy: lists expunged services) |
| Install Test Pattern |  |  |  | done |
| List Aliases |  |  |  | done |
| List All RS232C Ports | yes | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| List Boot Files |  |  |  | done |
| List Boot Presets |  |  |  | done |
| List Boot Statistics | yes |  |  | done |
| List Circuits | yes |  |  | done |
| List Clearinghouse Services |  |  |  | done |
| List Communication Interface Units | yes | yes |  | done (Communication Services messages; CIU ports are TCP lines like the server's own) |
| List Configuration | yes |  |  | done (850/860 Gateway Service, manual-sourced) |
| List Contents | yes |  |  | done (Remote Batch Service, manual-sourced) |
| List Databases |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| List Desktops | yes |  |  | done |
| List Documents | yes |  |  | done |
| List Domains | yes |  |  | done |
| List Executives | yes | yes |  | done |
| List External Communication Services |  |  |  | done |
| List File Attributes | yes |  |  | done (Interactive Terminal Service user command) |
| List File Drawers | yes |  |  | done |
| List File Services |  |  |  | done |
| List Files | yes | yes |  | done |
| List Floppy Files | yes |  |  | done |
| List Fonts | yes |  |  | done |
| List Foreign Domains | yes |  |  | done (External Mail Gateway, manual-sourced) |
| List Foreign Gateways | yes |  |  | done (External Mail Gateway, manual-sourced) |
| List Fujitsu 6650 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List Groups | yes |  |  | done |
| List Hitachi 560 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List IBM 3270 Hosts | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List Interactive Terminal Services |  |  |  | done |
| List Internetwork Routing Services |  |  |  | done |
| List Local Domains |  |  |  | done |
| List Local Organizations |  |  |  | done |
| List Mail Services | yes |  |  | done |
| List Mailboxes | yes |  |  | done |
| List Management Tokens |  |  |  | done |
| List Members |  |  |  | done |
| List Monitored Servers |  | yes |  | done |
| List NEC 6300 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List Organizations |  |  |  | done |
| List Print Services |  |  |  | done |
| List Remote Files |  | yes |  | done (coresident or another server's) |
| List Remote Server's Event Recipients |  | yes |  | done (procedure 4 of the monitored server's Event Site Registration, entity 2; see Server Monitor) |
| List Routes |  |  |  | done |
| List RS232C Ports |  | yes |  | done |
| List Scavenger Logs |  | yes |  | done |
| List Servers |  | yes |  | done |
| List Services |  | yes | yes | done |
| List Siemens 9750 Hosts |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List Software Options |  | yes |  | out of scope (owner: no software options) |
| List Stations |  |  |  | done |
| List Systems |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| List Test Patterns |  |  |  | done |
| List Traces |  |  | yes | checked, done (SDS 14 scsx ListTraces) |
| List Univac 50 Host |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| List User Notifications |  | yes |  | done |
| List Users |  |  |  | done |
| List Volumes |  | yes |  | done |
| List Workstations |  |  |  | done |
| List X.25 Network | yes |  |  | done (Internetwork Routing Service booklet's Form IRS1 screen, manual-sourced: no IRS code exists) |
| Logoff | yes | yes | yes | done |
| Logon | yes | yes | yes | done |
| Make Accelerator File |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Offline Volume | yes |  |  | done |
| Online Volume | yes |  |  | done |
| Open Volume | yes | yes |  | done |
| Print Test Pattern | yes |  |  | done |
| Proceed | yes | yes |  | done |
| Put Default User File |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Put Submit Number |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Put System Description |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Query Target Print Service | yes |  |  | done (Formatting Print Service, manual-sourced) |
| Quit Connection |  | yes | yes | done |
| Recover Database |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Register Database |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Register Server |  | yes | yes | done |
| Register System |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Remove Monitored Server |  | yes |  | done |
| Remove User Notification |  | yes |  | done |
| Rename |  |  |  | done (ITS context, Maintenance Guide 1988 wording) |
| Release Job |  |  | yes | done (GVDS PS Executive `PSExecCImpl.ReleaseJob`; password hash comparison inferred) |
| Rename Print Service |  |  |  | done |
| Rename Service |  | yes |  | done (Remote Batch Service, manual-sourced) |
| Report Disk Usage |  |  |  | done |
| Reset Context |  | yes |  | done |
| Reset Statistics |  |  |  | done |
| Restore | yes |  |  | done (CHS: from the Clearinghouse drawer) |
| Restore AR System |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Restore Container | yes |  |  | done (one increment back onto its volume) |
| Restore File System | yes |  |  | done (every increment of the current cycle, oldest first) |
| Restore Mail Service |  |  |  | done |
| Retrieve Files | yes | yes |  | done (coresident or another server's) |
| Retrieve Floppy Files | yes |  |  | done |
| Retrieve Remote Files | yes |  |  | n/a (Services 10 name of Retrieve Files) |
| Run Files |  | yes |  | done (refuses: Drongo runs no Mesa programs) |
| Run Scavenger |  | yes |  | done (at the interrupt) |
| Run Service | yes | yes |  | done |
| Save Log | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Scavenge | yes | yes |  | done (Drongo volume checks; logs in fs/scavenger/) |
| Scavenge Volume | yes |  |  | n/a (Services 10 name of Scavenge) |
| Set Authentication Level |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Set Backup Parameters | yes |  |  | done (Mail and File Service) |
| Set Backup Path |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Set Banner | yes |  |  | done |
| Set Default Substitution Font |  |  |  | done |
| Set Flow Control | yes |  |  | done (Interactive Terminal Service user command) |
| Set Formatting Options | yes |  |  | done (Interactive Terminal Service user command) |
| Set Interpretation | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Set Log Attributes | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Set Log Name | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Set Monitoring Profile | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Set Parameters | yes |  |  | done |
| Set Printing Options | yes |  |  | done (Interactive Terminal Service user command) |
| Set Protocol | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Set Readers |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Set Remote Directory | yes | yes |  | done (coresident or another server's, found through the Clearinghouse) |
| Set Remote Log Handling | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Set Resources |  |  |  | done (Drongo, ITS context: the non-normal startup questions of Run Service) |
| Set Software Options | yes | yes |  | out of scope (owner: no software options) |
| Set Start Time |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Set Stop Time |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Set Target Print Service | yes |  |  | done (Formatting Print Service, manual-sourced) |
| Set Tracing | yes |  |  | done (ITS context) |
| Set Writers |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Show Accelerator Activity |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Show Active Log | yes |  |  | done (Communications Monitoring Service, Drongo's words) |
| Show Activity | yes |  |  | done |
| Show Backstop Log |  | yes |  | done |
| Show Backup Index | yes |  |  | done |
| Show Backup Parameters | yes |  |  | done (Mail and File Service) |
| Show Client Activity |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Show Connection Statistics | yes |  |  | done |
| Show Default | yes |  |  | done |
| Show Delays | yes |  |  | done |
| Show Domain | yes |  |  | done |
| Show Ethernet Statistics | yes | yes |  | done (Test) |
| Show File Service |  |  |  | done |
| Show Files | yes | yes |  | done |
| Show Foreign Gateway | yes |  |  | done (External Mail Gateway, manual-sourced) |
| Show Group Access | yes |  |  | done |
| Show History | yes |  |  | done |
| Show Interpretation | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Show Log | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Show Logged On User | yes | yes | yes | done |
| Show Mail Service |  |  |  | done |
| Show Message Lengths | yes |  |  | done |
| Show Monitored Server Statistics | yes | yes |  | done |
| Show Monitoring Profile | yes |  |  | done (Communications Monitoring Service, Drongo's layout) |
| Show Network |  |  |  | done |
| Show Organization | yes |  |  | done |
| Show Other Servers | yes |  |  | done |
| Show Partner | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Show Port | yes |  |  | done (Remote Batch Service, manual-sourced) |
| Show Print Service |  |  |  | done |
| Show Profile | yes | yes |  | done |
| Show RS232C Port Statistics | yes | yes |  | done |
| Show Scavenger Log | yes | yes |  | done |
| Show Server |  |  | yes | checked, done (SDS 14 scsx ShowServer and Register -s; the Network Number grouping follows Services, not read from Register) |
| Show Server Log |  |  |  | done |
| Show Server Monitor Configuration | yes | yes |  | done |
| Show Software Options | yes |  |  | out of scope (owner: no software options) |
| Show Statistics | yes |  |  | done |
| Show Status | yes |  |  | done |
| Show System Parameters |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Show Time | yes | yes | yes | done |
| Show Usage | yes |  |  | done |
| Show User | yes |  |  | done |
| Shutdown Mail Service | yes |  |  | done |
| Shutdown Printer | yes |  |  | done |
| Start | yes |  |  | done |
| Start Circuit | yes |  |  | done |
| Start Communication | yes |  |  | done (Start Communications Monitoring Service) |
| Start Diagnostic |  |  |  | done |
| Start Fujitsu 6650 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Start Hitachi 560 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Start IBM 3270 Emulation | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Start Logging | yes |  |  | done (Communications Monitoring Service, manual-sourced) |
| Start NEC 6300 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Start Printing | yes |  |  | done |
| Start Queuing | yes |  |  | done |
| Start Service | yes | yes | yes | done |
| Start Siemens 9750 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Start Trace |  |  | yes | checked, done (SDS 14 scsx StartTrace, GetChoiceSH layout; Drongo traces COURIER and EXEC) |
| Start Univac 50 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop | yes |  |  | done |
| Stop Backup | yes |  |  | done |
| Stop Circuit | yes |  |  | done |
| Stop Communication | yes |  |  | done (Stop Communications Monitoring Service) |
| Stop Fujitsu 6650 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop Hitachi 560 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop IBM 3270 Emulation | yes | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop NEC 6300 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop Printing |  |  |  | done |
| Stop Queuing |  |  |  | done |
| Stop Service |  | yes | yes | done |
| Stop Siemens 9750 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Stop Trace |  |  | yes | checked, done (SDS 14 scsx StopTrace, which offers names without comments) |
| Stop Univac 50 Emulation |  | yes |  | done (Services 11.2 ECServiceConfig words; order from the 10.0 booklet's IBM 3270 screens; procedures not yet read) |
| Store Files |  | yes |  | done (coresident or another server's) |
| Terminal | yes | yes |  | done (Test: Drongo's screen pattern and key echo) |
| Test |  | yes |  | done |
| Toggle Tracing |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Unload Service |  |  |  | done |
| Unregister Database |  | yes |  | done (Services 11.2 LibrarianService.messages words; texts per command read from LibServControl) |
| Unregister Server |  |  | yes | checked, done (SDS 14 scsx UnregServer, scsxmessages set 10; Drongo keeps the profile name, SDS empties it) |
| UnRegister System |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Update All ARs |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Update Specified ARs |  |  |  | done (Adobe Service: XDE 5.0 AdobeService.bcd command name and texts; questions in the order of 610E00220 chapter 2) |
| Verify Clearinghouse Entries |  | yes |  | done |
| Verify Monitored Server |  | yes |  | done |
| Wakeup Printer |  |  |  | done |

### Missing commands by service

- Test (diagnostics): none left. Echo, List Servers, Floppy (the inserted image), CIU and Terminal were added; Dialer and RS232C answer that the hardware is absent.
- Clearinghouse: none left. Deactivate is the Services 10 booklet's name for Deactivate Service (done).
- File Service: none left (List Contents is a Remote Batch Service command).
- Mail Service: none left (the X.400 Mail Gateway commands of Services 11 are listed below).
- Print Service: none left.
- External Communication Service: none left (IBM 3270, Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300 and Univac 50 hosts and emulation added).
- Internetwork Routing Service: none left (Add, Change, Delete X.25 Network added).
- Services not yet in Drongo: none. The Librarian Service (Courier program 20) and the Adobe Service (Courier program 75), XDE's project management services, are in; see Behaviour by service.
- SDS 14 only: none left (Start, Stop, List, Delete Trace, Show Server and Unregister Server added).

## Behaviour by service

Each service's findings from its code, with the modules or functions they came from. A service with no entry here has not been read yet; its inventory rows say **open**.

### Clearinghouse

Read from Services 11.2 (`CHServerDispatcher`, `CHADC`, `CHReader`; no symbols). Tools: `cases.py` lists each case of a jump table with the calls in it, `msum.py` gives an entry's calls, literals and branches in one line.

- `CHServerDispatcher` entry 5 switches on the Courier procedure number (44 cases: 0-23 are Clearinghouse 2/3, the rest internal). Updates go to `CHADC` (CreateObject 4, DeleteObject 5, DeleteProperty 7, AddGroupProperty 9, DeleteAlias 10, AddItemProperty 11, ChangeItem 14, CreateAlias 15; AddMember, AddSelf, DeleteMember and DeleteSelf through entry 2), reads to `CHReader` (LookupObject 6, ListOrganizations and ListDomain 18, ListAliasesOf 17, ListProperties 14, RetrieveItem 15).
- Every update checks its arguments and looks the names up before it checks the caller's rights (`CHReader.1`, the administrators or self-control list): a name that is illegal, missing (noSuchObject, noSuchDomain) or, for CreateObject and CreateAlias, already there (noChange) is reported to anyone. Drongo checked rights first; changed, with a test.
- Property 0 (all) and all-ones are illegalProperty, `which` first, in every property update, before the object is looked up. Drongo said `which` second and took all-ones; changed, with a test.
- SDS 14 GVDS (the same Mesa ported to GlobalView, with names; see [audit/gvds.md](audit/gvds.md)) gives the dispatcher's error mapping: an internal code is the Courier problem number of its class: 1-5 and 70 CallError (5 is other), 10-16 ArgumentError, 20-21 PropertyError, 30-33 UpdateError, 50 WrongServer, 60-65 AuthenticationError (problem = code - 60). So ChangeItem and DeleteProperty refuse properties 1 and 2 with CallError [other], and the group updates' 60 is AuthenticationError [credentialsInvalid]; Drongo already answered both so.
- ListObjects and RetrieveItem take a property by its number from before Services 10 (`CHEntryConvertImpl.OldToNewPropertyID`: 10 file, 11 print, 12 IRS, 14 user, 15 mail, 17 workstation, 20 ECS, 23 ITS, 24 gateway, 25 clearinghouse, 27 RS232C port, 28 CIU, 30 mailboxes, 54 IBM 3270 host). Older clients (Interlisp's CHPIDS still says FILESERVER 10, PRINTSERVER 11) list servers with them. ListObjects renumbers and RetrieveItem rebuilds the old value layout (next line).
- ListProperties hides properties 0, 1 and 2 (`CHReader.GetPropertiesCount`); Drongo hides the key property 6 instead. SDS keeps the strong key as property 6 too (`KeyStoreImpl.GetStrongKey`, sealed with the server's shared key) and does not hide it, nor refuse RetrieveItem of it. Drongo keeps hiding it (it would hand out sealed key material); asked of the live 11.2 server.
- Access lists (SDS 14 `CHReader.AuthenticateAndCheckAccessRights`): the caller is checked with IsMember on the list, through groups' members (secondary property 3), then again under the caller's distinguished name when the caller gave an alias. Objects and aliases are checked against the domain's list (level 2), property updates against the property's (level 1). Drongo matched names and patterns only; now groups and aliases count (test).
- Names (GVX base `StubImpl.CheckName`/`CheckString`): each part at most 20, 20 and 40 characters, a well-formed string, and no `*` unless a pattern is allowed. Nothing else is refused; Drongo refused `[ ] < > # , ; :` and control characters and now does not (test). Whether an empty organization or domain is filled from the server's defaults is not in this code (Drongo fills them).
- RetrieveItem of userPassword (20101) gives nothing unless a server debugging switch (`CHAdmin.#0`) is on (`CHReader.TheRHS`). Drongo keeps passwords only as keys and never stores 20101.
- RetrieveItem with an old property number (10-30, 54) rebuilds the old value from the new properties (`CHEntryConvertImpl.LookupOldValueProperty`, layouts in `OldCHEntriesImpl`). Done (tests `an_old_service_property_number_answers_address_then_description`, `an_old_user_property_number_answers_the_old_user_record`, `an_old_mailboxes_property_number_answers_the_first_mail_service`):
  - 10 file, 11 print, 12 IRS, 15 mail, 17 workstation, 20 ECS, 23 ITS, 24 gateway: [address (6 words), description STRING], the address being the first of the object's address list (4), zeros if it has none, and the description the new property's STRING.
  - 14 user (`UserDescribe`): [lastNameIndex CARDINAL from userData (20000, else 0), STRING, BOOLEAN, fileService Name, fileService Name again, description STRING (10003), STRING "", STRING "", BOOLEAN FALSE]. SDS fills the first STRING from userPassword (20101) when its debugging switch allows and the first BOOLEAN from a server flag (`CHDefs.#14`); Drongo keeps no 20101 and sends "" and FALSE.
  - 30 mailboxes: the first mail service Name of mailboxes (31) [time, SEQUENCE OF Name], an empty Name if none.
  - 25 clearinghouse: the new property's value as it is, as SDS does.
  - 27 RS232C port, 28 CIU, 54 IBM 3270 host have their own old layouts (`RS232CPortDescribe`, `CIUDescribe`, `IBMHostDescribe`); Drongo answers them with the new property's value. Open: nothing Drongo serves writes those properties in the old form, and no older client using them is known.
- Self-registration (SDS 14 SE Core `SelfRegImpl.UpdateCH`): each self-registered object gets the address list (4), salientServer (10066) whose item is the string "SalientServer", authenticationLevel (8) simple and strong, and its own property (10024 for the server) with the description string. Noted to the thread that owns `xns::register`.
- Read access lists are kept but not enforced: the Services 8.0 Programmer's Guide (3.10) says so, and Drongo does the same.

- Procedure by procedure (2026-12-20): every Clearinghouse 2/3 procedure's arguments, results and reported errors are as PARC `CHOps3.cr` (Drongo's `serve`, 0-23). SDS 14 `CHServerDispatcher.RealDispatch` sends them to `CHReader` (LookupObject `LookupDistinguishedName`, the List procedures `EnumerateGeneric`, ListAliasesOf as the members of property 2, ListProperties `EnumerateProperties`, RetrieveItem `LookupValueProperty`, RetrieveMembers `LookupGroupProperty`), `CHIsMemberClosureImpl` (IsMember) and `CHADC` (the updates), and maps any other procedure to CallError other.
- RetrieveItem of a group, and RetrieveMembers of an item, are PropertyError wrongType (`LookupValueProperty`, `LookupGroupProperty` set 0x15 when the hit is of the other kind), as Drongo.
- IsMember (`CHIsMemberClosure`): a member found anywhere answers TRUE whatever else failed; otherwise the group's own lookup reports noSuchObject or missing, a member group on a clearinghouse that is down or busy makes it CallError serverDown or tooBusy, and anything else, wrongType included, is FALSE. Members with a wildcard are matched but not looked into. Drongo answered wrongType for an item property; now FALSE (test `items_are_added_retrieved_changed_and_deleted`). Not done: other clearinghouses' groups (Drongo looks only in its own database, so serverDown and tooBusy never arise), and the result cache.
- Reads check the caller's read access only when a `CHReader` switch (frame word 9) is on; it starts off and nothing in SDS 14 sets it, so reads are not checked, as Drongo (the read access list line above).
- `CHPolicyImpl` is a table of named operations with an allowed flag and a limit on instances at once, used for the server's controls and statistics. `CHServerDispatcher.RegisterControls` registers "courier calls" (limit 3), "IsMemberClosure calls" (2, for IsMember and the access-list IsMember procedures) and "AntiEntropy calls" (2); `CourierMUXer` asks before each call and refuses one over the limit with CallError tooBusy (`LogRejectedTooBusy`). Drongo's choice: no such limits, every call is served (a refusal here buys an old client only a retry).

- Compare Databases (Services 10 Clearinghouse booklet; texts from ClearinghouseService.messages 187-192): the warning, "Remote CHS name" or, on RETURN, "Enter Remote CHS address", "Comparing Databases.", then "Done. Databases are consistent." or "Database Compare Aborted.". Services reconciles replicas with the interserver protocol and update stamps, which Drongo does not have (no domain replication yet); Drongo compares every domain both serve over the public protocol (ListDomainsServed, ListObjects, ListProperties, RetrieveItem, RetrieveMembers), copies an object or property one side lacks to it (CreateObject, AddItemProperty, AddGroupProperty with the enabled user's credentials), and counts but leaves values that differ, saying how many. Passwords are not copied (the protocol does not give out keys).

### Authentication

Read from Services 11.2 (`AuthRecipientImpl`, `AuthServerOpsImpl`, `AuthInternalImpl`; no symbols, so names below are module entries and globals):

- A strong verifier's time may be ten minutes either way of the server's clock (`AuthRecipientImpl` main body sets a global of 600 s). Further ahead is verifierInvalid; further behind is verifierExpired, unless more than two days (0x2A300 s) behind, which is verifierInvalid again. Drongo had 15 minutes and always said verifierExpired; changed, with a test. The SDS File Service is looser (see File Service).
- Strong credentials expire a day after they are made: `AuthServerOpsImpl` entry 10 adds AuthInternal's lifetime to now, and `AuthInternalImpl`'s main body sets that global to 86400 s (read from the code; the link from the export to the global is inferred). Drongo had 12 hours; changed.

- A password's strong key encrypts each 64-bit block of the password with the value so far as the key (SDS 14 fsadmin `Create_Strong_Key_From_Pas`: `ATH_BUILD_KEY` of the running value, `ATH_ENCRYPT_ECB` of the block; PARC Cedar `XNSAuthImpl.StrongKeyFromPassword`: `EncryptBlock[key~ki, from~bi]`). Drongo had it the other way round, which is what XSIS 098404's worked example for "Cat" gives; ViewPoint 2.0's Installer said "Invalid Password" until it was changed. Keys made the old way still check at Logon and are replaced (test).
- Well-known names: ViewPoint 2.0's Installer asks for strong credentials to itself (to check the password), then CheckSimpleCredentials, then strong credentials to `Clearinghouse Service:CHServers:CHServers`, and calls the Clearinghouse with them. Drongo registers the Authentication, Clearinghouse and (with mail) Mail Service well-known names and answers for them with the server's key (observed from the real client; dodo also knows the first two).

Key procedures (Create/Change/Delete Strong/Simple Key), from SDS 14 GVDS `AuthServerOpsImpl`, `KeyStoreImpl.RaiseCallError` and `AuthRemoteProgramImpl.GenerateCallError`, rebuilt to match (tests):

- Creating or deleting any key, and changing a strong one, takes strong credentials: simple ones are AuthenticationError [inappropriateCredentials] before anything else. A simple key may be changed with simple credentials. Change is always of the caller's own key.
- Create: a malformed name or unknown object is CallError [badName, 0]; an unknown domain [domainForNewKeyUnknown]; a caller who does not administer the domain [other]; a key already there [strongKeyAlreadyRegistered / simpleKeyAlreadyRegistered].
- Delete: an unknown name is [other]; the caller may delete their own key, else must administer the domain ([accessRightsInsufficient, 0]); no key is [...KeyDoesNotExist, 1]. Change with no key is the same.
- Drongo's earlier rules (any administrator or the owner, simple credentials accepted) are gone. A strong key to Create or Change with any byte of even parity is badKey [notApplicable] before anything else: SDS 14 `KeyStoreImpl` calls DESFace's CheckKeyParity first, and its internal code 5 is badKey in `GenerateCallError` (PARC `DESFace.mesa`, Authentication2 `CallProblem`).
- The real Services 11.2 server answers Authentication versions 2 only (noSuchVersion [2,2] for 1); Drongo serves 1 to 3 so older clients keep working.

### File Service (Filing 4/5)

- Deserialize checked attribute by attribute against SDS p10.v5 `deserialize_main_file` and `deserialize_file` (docs/audit/filing.md, "Deserialize, attribute by attribute"): defaults, then the serialized attributes, then the call's, as Drongo did; every file SDS makes is filed by the caller and now (attributes 24, 25) unless given, which Drongo now does for every created file (test `files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept`). Each file inside a deserialized tree takes its index + 1 as its position unless it carries one (SDS's position goes beneath every other attribute), and a data file's children are read through and none is made (`deserialize_data_file`); Drongo numbered them from its own sequence (0 first) and made the children: both as SDS now (test `files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children`).
- A drawer's type is fileDrawer (4098) and a volume's Desktops directory 4352, as SDS 14 fsadmin CreateFileDrawer and CreateDesktopsDirAttributes set them. GlobalView lists a volume's root with type = 4098, so drawers typed as plain directories (1) left GVWin's volume window empty (test).
- A version relation in a List filter whose value is highestVersion (177777B) compares with the highest version of the file's name in its directory (SDS 14 p10.v5 `evalue_version_filter` calls `HighestVersion` first). ViewPoint 2.0's Installer lists `*.script` / `*.Dovescript` with version = highestVersion; Drongo compared with 177777B literally and the Installer said "No menus available" (test).

Read from SDS 12 and 14 `p10.v5` and `p10.v4` (one code base); the full notes are in [audit/filing.md](audit/filing.md). Changed to match, each with a test:

- Every procedure refuses the attributes `check_for_forbidden_attributes` lists for it with AttributeTypeError [disallowed, first such]; Open passes over attributes it has no use for instead of refusing them.
- Sessions are known by token alone (the verifier is never checked after Logon) and end after 3000 s without a call. Logon to an unknown volume is ServiceError [serviceUnavailable] in Filing 4 and 5; a strong verifier may be up to 36000 s old or from the future, and the one returned is the client's time plus one, sealed.
- Access is per file: a file's own access list, else its directory's default, up to the drawer's list; an administrator of the server's domain has every right. Defaulted lists are shown expanded and marked defaulted. Delete needs write and remove on the directory, GetAttributes read on the file or its directory, Copy and Serialize read on the whole subtree, Move read, write, remove and add, Find and List read (List passes over subdirectories the caller may not read), ChangeAttributes the rights each change needs. GetControls gives the caller's rights as its access control.
- A file another handle has open is AccessError [fileInUse] for Delete, Move and renames; locks conflict the same way.
- Close deletes a temporary file. Replace and ReplaceBytes make the file created and modified now by the caller. A copy keeps its created time but not its version or position, and is unread and not temporary.
- Only immediate bulk data is taken: a null or third-party source or sink is TransferError [aborted].
- Store and Replace write their bulk data to disk as it arrives, with no limit but the disk's (SDS FS_Store reads the stream 10000 bytes at a time into the file and drops dataSize); space is checked once it has all landed, and a transfer given up leaves nothing. A source that goes back to Courier packets before its end of message, or sends an attention, has given up (GlobalView NSDataStreamImpl): TransferError [aborted]. Nothing the File Service reads or writes has a size limit but the disk's: Retrieve, RetrieveBytes and Serialize send the file from the disk a piece at a time as the connection takes it (SDS FS_Retrieve reads the file 10000 bytes at a time into the stream; Serialize writes the tree to a spool beside it first), Deserialize reads the serialized tree from its spool, once through to check its form so a malformed one makes nothing, then again writing each file's content to disk, and ReplaceBytes spools the bytes and writes them into the file in place. Retrieve answered a file over 64 MiB with SpaceError [mediumFull]; restoring a 66.8 MB workspace that Store had taken, GVWin showed "Not enough space left on the reserved disk to transfer your Workspace from the File Service" (inferred to be that error: the workstation code that picks the message was not read) (tests for a file past 64 MiB: Retrieve through a Courier session; Serialize, Deserialize, RetrieveBytes, ReplaceBytes).
- Filing 4 clients give and get access entries as one set word and storedSize, subtreeSize and subtreeSizeLimit in pages.

- A file whose stored type is text is retrieved (and serialized) with each LF as CR (`IsXnsAsciiFile`); Store keeps what it is given.
- The drawer's subtreeSizeLimit bounds what goes in it (`CheckLimit` looks at the drawer alone); subtreeSize counts whole pages; a directory whose children are uniquely named takes no second file of a name (InsertionError [fileNotUnique]). A drawer keeps its own attributes now (they were dropped).

Filing 4 (`p10.v4`, the same code base as `p10.v5`), read procedure by procedure against `p10.v5`: List, Find, GetAttributes, ChangeAttributes and Copy differ only in Filing 4's marshalling. Its dispatch table serves 0-20, 22 and 23 and leaves 21 (SetService) empty, so SDS answers NoSuchProcedure there; Drongo keeps SetService in Filing 4 for older clients. Checked: RetrieveBytes and ReplaceBytes in Filing 4, whose "to the end of the file" is 0x1FFFFFFF where Filing 5's is 0xFFFFFFFF (test). Read, not copied: Filing 4's ChangeControls ignores a timeout (it only logs it) and, like Filing 5's, leaves the handle's access as it was; Drongo sets the timeout in both. Filing 4's Serialize writes serialized-file version 2 with the version 2 attribute set (backedUpOn, accessList, checksum, createdBy, createdOn, isDirectory, dataSize, storedSize, name, type; directories add childrenUniquelyNamed, defaultAccessList, ordering, subtreeSizeLimit); Drongo still writes version 3 for both, held back while a GVWin workspace store over Deserialize is being traced.

What GlobalView 2.3's Filing client sends and expects (`NSFileCourierClientImpl`, `NSFileDistImpl`, `DistributedSessionImpl`, `NSDataStreamImpl`):
- Create, Store and Replace turn a sizeInPages the caller gives into dataSize ("Be nice to the Filing 5 servers"). SDS `FS_Replace` takes dataSize and checksum and drops dataSize; Drongo refused them with AttributeTypeError [disallowed]. Checked: Replace now takes them (test).
- Bulk data always uses the immediate ticket; the sender writes in subsequence type 1 and ends with end of message; either side aborts with subsequence type 1 and attention byte 1; a receiver takes any other subsequence type before the end as an abort. Drongo's Courier does the same.
- Moving or copying between services (for example a desktop from the workstation to a File Service) runs the source's Serialize straight into the destination's Deserialize, after a GetControls [access] on the source. A Filing error raised during the transfer reaches the user as transfer [aborted].
- A session is probed (Continue) only after 540 s idle and only while files are open; the probe interval is half the continuance Continue returns. Logon's verifier reply is checked; a Logon that fails with a Courier error or a Filing error is retried once after resolving the service again; sessionInvalid on Logon is shown as credentialsInvalid. Authentication errors verifierInvalid, verifierExpired, verifierReused and credentialsExpired become sessionInvalid at the client.
- Calls that carry no bulk data are retried on transportTimeout.

- A host error becomes what SDS `unix_raise` raises for its errno: permission denied is AccessError [accessRightsInsufficient], no space SpaceError [mediumFull], a name too long AttributeValueError [unreasonable, pathname], anything else UndefinedError with the errno.
- SDS 12 (GVX 1.0) and SDS 14 `p10.v5` hold the same Filing messages and procedures; they differ only in libraries (allocator, licensing, Clearinghouse cache, bulk data abort texts).

SDS `FS_Store` writes the bulk data to the file 10000 bytes at a time as it arrives, with no size or time limit; it drops dataSize unread and checks space only once the data is in (IsMediumFull is SpaceError [mediumFull], the drawer's limit SpaceError [allocationExceeded], and the file is deleted). Drongo does the same, and every other File Service transfer too: `courier::MAX_BULK` now bounds only bulk data other services take into memory.

- Filing 4 Serialize writes serialized-file version 2 (p10.v4 FS_Serialize), whose attribute list adds storedSize and subtreeSize (GetSerInterpretedAttributes: accessList, 23, checksum, createdBy, createdOn, isDirectory, name, dataSize, storedSize, subtreeSize, type) in Filing 4's form; Filing 5 and 6 write version 3. Deserialize reads a version 2 file's attributes as Filing 4's (convert_attributes_4to5).

Still to do: the serialized-file format against `deserialize_*`. `fsadm5` Add File Drawer matches.

### Mail Service

Read from SDS 14 GVDS Common Software (named; `MailServerDispatcherImpl`, `MailTransportServerImpl`, `MTBCImpl`, `InbasketServerImpl`, `InbasketOld*`, `MSPolicyImpl`):

- Programs: MailTransport (17) versions 4 and 5, Inbasket (18) versions 1 and 2 (`Courier.ExportRemoteProgram(0x11, 0x40005)`, `(0x12, 0x10002)`). MailTransport 4 is turned into 5 by `MTBCImpl` (procedures 0 ServerPoll, 1 Post with one content and the old envelope, 2 BeginRetrieval, 3-6 on a session, 7 MailPoll); Inbasket 1 by `InbasketOld*` (ChangeStatus 0, Delete 1, List 2, Locate 3, Logoff 4, Logon 5, MailCheck 6, MailPoll 7, Retrieve 8; old envelope items Postmark 0, MessageID 1, ContentsType 2, ContentsSize 3, Originator 4 as a plain name, TransportProblem 6, ReturnToName 7, PreviousRecipients 8, Status 1000, BodyType 17). Interlisp's Lafite (PARC `[phylum]<LispLibrary>Lyric>NSMAIL`) speaks only these older versions. Drongo serves all four (`src/xns/mail/old.rs`, tests):
  - MailTransport 4: arguments start with the credentials; Post takes plain names, answers invalid names as [reason, name] with the old reasons (`MapNewToOldReason`: no mailbox is noSuchRecipient 0, lists not allowed 6) and the message ID; ServerPoll's one willingness is 11 less version 5's fourth (`ConvertToOldRes`); MailPoll answers [mailPresent, TRUE]; AbortRetrieval carries a word SDS drops; RetrieveContent takes the session first. Errors keep version 5's numbers (`GetErrorInfo`).
  - Inbasket 1: the session comes first; Logon answers cacheStatus 2 and Logoff a zero cache verifier, as SDS does; MailCheck's state says new count 0 (SDS never counts; Lafite's comment agrees), primary and up, and a continuance (Drongo's 3000 s: SDS takes it from its session timer, whose figure was not read); status NEW/KNOWN/RECEIVED from known and the received bit 0x4000 of the user status (`ConvertToOldStatus`); a backwards range is InvalidIndex with the last index; List is a stream with one message per segment (`SerializeListStream`); Retrieve checks the contents type (ContentsTypeMismatch with the message's).
  - Messages (`crate::mail::old`, after `MSFormatConversion`): an old standard message is one serialized file. Posting, From becomes authorizingUsers, To primaryRecipients, cc copyRecipients, Reply-to replyToUsers, Subject (the file name, 9) subject, In-Reply-to an inReplyTo with no originator, BodySize and BodyType user-defined 116 and 117, the Note a multinational note, and a body a serialized-file body part of `OldBodyTypeToNew`'s type holding the other attributes. Reading, the reverse; From is the authorizing users or else the originator. Reading a new message as an old one follows SDS 14 `ConvertBodyParts`, `NewToOldAttributes`, `AppendForwardedMessagesToNote` and `FormatForwardedHeader` (`MSFormatConversionImplB`, `C`), checked 2026-12-20 (tests `every_note_goes_into_the_old_note_a_blank_line_apart`, `notes_an_old_client_cannot_show_put_the_too_complex_line_first_once_per_cause`, `a_heading_attribute_with_no_old_place_puts_the_too_complex_line_first`, `forwarded_headings_and_their_notes_follow_the_note_between_dashes`): every multinational or IA5 note that is not a forwarded message's own (`IsForwardedBodyPart`) goes into the Note, two CRs between notes, while the Note stays within 8000 characters; the first folder, text file, document, NS file or 860 part is the body. `PrependTooComplexMessage` puts "[text]." and two CRs before the Note once for each of: a second body, a part of any other type or a heading attribute that is neither MailFormat's (0-20) nor an old one (100-199); an ISO 6937 note (11); a JP1 note (0x1b80001); a note left out for length. Forwarded headings (attribute 20) follow the Note: each forwarded message is a CR, a line of 60 dashes (five fewer for each level a message was forwarded in, `IndentDashes`), its envelope's originator and postmark time, a blank line, then subject, from (the originator if none), to, cc, in-reply-to and reply-to each on a line when present, a blank line, and its own notes; a CR and 60 dashes end the list. Names in a forwarded heading drop a domain and, on its own, an organization equal to the forwarded message's originator's (`UnqualifyNameList`); a name prints object, then each non-empty part after a colon, names separated by key 0x112. Drongo's own words where SDS takes text from the Mail Service message file (`MSMsgsImpl` loads MessageFile1-4 from the application folder, which is not on the SDS CDs): message 253 (the too-complex text), keys 0x10a-0x113 (the field labels and separators) and 302/303 (an inReplyTo with an originator reads "unique (name)"); the time is Drongo's local date, SDS's `XFormat` format 2 was not read. A message with no subject reads to an old client with the subject "Undeliverable Mail" (`NewToOldAttributes` does so when its caller gives no extra text; `ConvertMailFormat`'s fourth argument is NIL from both of `InbasketOldServerImpl`'s readers and from `MailTransportServerInternalImpl`, and text only from `MSInterserverBCImpl`, which appends it to the note): done 2026-12-20 (test `a_message_with_no_subject_reads_as_undeliverable_mail_to_an_old_client`). A forwarded list whose parent indexes skip a level makes SDS signal and lose that entry; Drongo stops that level there.
- ServerPoll's willingness (`MSPolicy.ComputeWillingness`): three entries plus one per size class (1, 8, 64, ... bytes up to the free space), each 10 less the load (queue lengths and space), at least 1; an empty list when the service is full or closed, which ServerPoll turns into ServiceError. Drongo answers twelve entries of 10: the formula at no load with Drongo's 32 MB message limit (size classes up to 8^8), which is also MailTransport5.cr's limit of 12. Load is not measured.
- A mailbox's access (`Mailbox.ActOnACL`, checked at Logon and BeginRetrieval): its owner, an alias of the owner, or a member (closure) of the mailbox's name as a group, so a group's mailbox is read by its members. Drongo opened a mailbox to its owner only; now as SDS (test). MailPoll asks only whether the slot is here (noSuchDeliverySlot 3), not who asks; Drongo refused other users, now answers them (test).
- Where a workstation finds a mailbox (GVX 2.1 Mail, carved from `gvxdsa/Mail`): MailStubConfig `MailTransportImpl.GetLocations` does Clearinghouse RetrieveItem of the user's mailboxes (31), wants at least one mail service in it and an address for each (`CHCommonLookups`); InbasketConfig `MailboxExists` calls it, and `AddPrototype` puts the Inbasket ("user:domain:organization") beside the Outbasket in the Directory's Workspace divider only when it succeeds. The management API's `mail.mailbox.add` put the mailbox in the store without that property, so GlobalView showed only the Outbasket; it now does what Add Mailbox does (the user must be registered, property 31 names this server; a store-only mailbox gets the property), and `mail.mailbox.delete` removes the property (test). Checked by reading the SPARC code, not by running GlobalView.
- Expedited calls on the mail socket (26): GlobalView's mail client finds a Mail Service to post to by MailTransport ServerPoll over the Packet Exchange (MailStubConfig `MailCommonCourier.GetSocket` is 26; `MailTransportImpl.ServerPollBroadcast`, `DirectServerPoll`), and SDS's `MailTransportServerImpl.ExpeditedCheck` takes procedures 0 and 7 there, `InbasketServerImpl.ExpeditedCheck` 6 and 7. Drongo answered expedited calls only on the Clearinghouse and Authentication sockets, so GlobalView said it could not contact any mail server; now the mail socket answers those four while a Mail Service runs and rejects other procedures as noSuchProcedure (test). SDS's reject value there was not decoded.
- Retrieving (SDS 14 `InbasketServerImpl.RetrieveEnvelope`, `ChangeBodyPartsStatus`; GlobalView's New Mail traced against Drongo: Logon, RetrieveEnvelopes next, RetrieveBodyParts, ChangeBodyPartsStatus, RetrieveEnvelopes next): RetrieveEnvelopes with no such message returns normally (an empty envelope, index 0), which ends the workstation's loop; Drongo raised IndexError, so GlobalView stopped with "Nonvalid message index" and never logged off. ChangeBodyPartsStatus takes [bodyPart, keep] pairs: keep FALSE deletes the part, a part past the last is IndexError invalidBodyPartIndex, and when every part is deleted the message leaves the mailbox and the answer is TRUE; Drongo ignored the changes and answered FALSE, so every New Mail fetched the same message again. Both as SDS now (test). Deletions, by Delete or by ChangeBodyPartsStatus, are the session's until MakePermanent or Logoff, as Inbasket 2 has it: the session stops seeing the messages at once, the mailbox loses them then, and a session that is dropped (Drongo drops the oldest past its session limit) keeps none; Drongo deleted at once, so a retrieval broken off partway lost mail (test). Status changes are still kept as they are made. Not done: a part deleted while others are kept is not remembered (SDS keeps per-part deleted bits in the message and counts them at the next change); GlobalView deletes every part at once.

### Mail Gateway

The XNS External Mail Gateway. Services 11.2 has its code in `DistSvcConfig` (no symbols; not read) and its texts in the MailGateway message file; this follows the Mail Service 10.0 booklet (610E02820) and those texts. Code check: the texts only; recorded as manual-sourced.

- Commands (MS>): Add Foreign Gateway ("Phone number", "Start time of calling interval", "Stop time of calling interval", the Services 11 start and stop rather than the 10.0 booklet's length), Change Foreign Gateway ("Select one of the following": Add, Change, Delete calling interval, Change foreign gateway phone number; "Start time of new/existing calling interval", "Delete final calling interval.  Confirm", "New number"), Delete Foreign Gateway (a second confirmation when domains are attached; the warning's words are Drongo's), Add and Delete Foreign Domain ("Foreign Domain name", "Must be of the form Domain:Organization", "Foreign Gateway (phone number)", "Message domain is served locally.", "Message domain already served by some mail service.", "No such message domain is known to this mail service."), List Foreign Domains ("Foreign Domains:", eight in, with the gateway's number), List Foreign Gateways, Show Foreign Gateway (intervals as "Start time: hh:mm;  Stop time: hh:mm", domains, "Transfer in progress.", "Last attempted transfer:", " Last attempted transfer failed:", "Failure reason:", "Last successful transfer:"), Change RS232C Port ("Local gateway phone number", "Select dialer type" RS366 or Hayes command set, "Confirm the above changes"), Show RS232C Port Statistics ("Select type of statistics": Mail Gateway Statistics, HDLC Statistics), Expunge Mail Gateway (Mail Service stopped; "The local gateway has been expunged."). Show Status adds the gateway queue and "Gateway Status:". Intervals that run past midnight are split ("Interval had to be split in two at midnight."); overlapping ones are refused.
- Routing: a recipient whose domain is a foreign domain of this Mail Service is accepted by MailTransport Post and put on the gateway queue; during one of the foreign gateway's calling intervals the gateway calls about every 15 minutes while mail waits (booklet). Inbound calls are answered at the local gateway number while the Mail Service runs, and each message goes to the recipients' mailboxes here.
- Drongo's, not Services': a phone number is `host:port` (or Hercules dial digits), and two Drongo gateways speak Drongo's framing ("XNS-MGW1", then length-prefixed messages each acknowledged), not the Services gateway protocol (X.25 over the dial-up line, which was not read). Foreign domains are kept in the Mail Service's database only; how Services registered them in the Clearinghouse for other Mail Services of the internetwork is not known, so only mail posted to the gateway Mail Service itself is routed. HDLC statistics show only what a TCP line has.
- Not done: the Services 11 X.400 Mail Gateway (Add/Change/Delete/List/Show Partner, Message Domain, Mail Gateway Info, Change Code Name, Observe Gateway Log): no command rows for them yet.

### External Communication Service

- 873 Communication Interface Units (Add/Change/Delete/List Communication Interface Unit(s)) with the Communication Services prompts: name, description, one or two boards, processor number, and on change whether it and its ports are inactive. A port is on the server or on a CIU ("Port is connected to", then the CIU and its port A1-B4); a CIU port is registered with cIUPort true and listed under "Ports on CIU: <name>". Drongo's CIU ports are TCP lines like the server's own, so no 873 is booted. List All RS232C Ports and Delete Any RS232C Port work on every port registered in the server's domain; a CIU port is not deleted while the service is started. "No Communication Interface Units found." is Drongo's wording.
- Lines are TCP: a port's host address is where its line goes. A host that sends Telnet commands is a Telnet server: its option requests are answered (it may echo and suppress go-ahead, nothing else), and from then on what is typed goes as Telnet data (IAC doubled, a lone CR followed by NUL, RFC 854). A host that never sends one gets the characters as typed.
- Host emulation (IBM 3270, Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300, Univac 50): the port uses are the ten of the Communication Services messages ("IBM 3270 SNA Emulation", "IBM 3270 BSC Emulation", "Siemens 9750 MSV1 Emulation", ...), listed as IBM3270, Siemens9750 and so on. A synchronous port asks the booklet's SNA screen questions instead of the asynchronous ones: autodialer, "The equipment connected to this port encodes data using" (nrz, nrzi), "... idles using" (marks, flags; Services 11), duplex (not asked for an SNA port on a CIU, which is full duplex only) and speed; a BSC port asks only duplex and speed. Its rs232CData says ibm3270Host (5).
- Add ... Host asks, as the booklet's IBM 3270 BSC and SNA screens do: Name, Description, the port ("Choose the RS232C port name through which the Host is accessed", the family's ports only), then for SDLC lines "Is this a dial-up line?" and the number (digits and `# * = < >`, "Illegal phone number." otherwise); per controller the XID (IBM and Fujitsu, switched lines only; hex digits), the address (BSC 0-31, SDLC 1-255), the buffer size (60-512; the BSC screen's "Size of buffers to ..." and the SNA screen's "Enter the size of buffers to ..."), the ports (1-8), access control (the same group for all ports, or one per port), the language (the 27 of Services 11.2, Japanese (Kanji) last), "Is all the ... information correct?", and "Add another ... Controller"; then "Confirm this ... Host information?", "Clearinghouse update complete", "Done.  <name> (<family> Host) added." The later families keep their own words ("Emurated", "is already exists", "List ... Host", no period after "has been deleted").
- IBM 3270 and Siemens 9750 hosts are registered under ibm3270Host (10010) and siemens9750Host (10012) with their description and this server's address. CHEntries gives no layout for ibm3270HostData (20002) or siemens9750HostData (20003), so neither is written; Fujitsu, Hitachi, NEC and Univac hosts have no CHEntries property and are kept only in ecs/config.db.
- Assign ... Default Host keeps a port's default host per family (Delete warns "is the default host for a port"); List shows "Name", "Description", "Domain name", "Organization name", the port, "Link Type" (BSC or SDLC/SNA), "Phone Number", "Default Host for port", and each controller's "Controller Address", "XID", "Buffer Size", "Number of Ports on Controller", "Language".
- Each family's emulation is started and stopped on its own (kept across restarts) and runs only while the service does; a family's hosts are changed only while its emulation is not running. Stop asks "Disconnect active users?": yes ends the sessions, no lets them finish ("... Emulation is quiescing."); new sessions are refused at once either way.
- Sessions: a GAP Create whose transport is a polledBSCTerminal, sdlcTerminal or printer (4, 6, 9, 10) names the host controller and a device; devices are numbered across the host's controllers. The answers are GAP's: controllerDoesNotExist (14) for an unknown host, terminalAddressInvalid (16), terminalAddressInUse (15), userNotAuthorized (19) when the device's access group does not list the user the credentials name, transmissionMediumUnavailable when the service or the family's emulation is not running. A controller transport (3, 5) is an illegal transport. Drongo's way out is an IBM 3270 host's TN3270 server (RFC 1576: terminal type IBM-3278-2, binary and end-of-record agreed); each 3270 data stream record goes as one GAP message each way, unchanged. What a workstation's 3270 emulation puts in a GAP message is undocumented, so this pass-through is Drongo's reading, not yet tried with a real workstation; the other families have no way out and answer noCommunicationHardware.
- Not done: reading ECServiceConfig's host procedures (no symbols); SNA/BSC statistics in Show RS232C Port Statistics.
- Dial-in (Drongo's dial-in address, asked for ports used for dial-in): while the service is started each such port listens there; a Telnet client calling it is the dial-in terminal, one at a time (a second caller finds the line busy and counts as a denied request). The call goes to the Greeter, or straight to the local ITS when the port says so.

### Remote System Administration (GAP, Greeter)

- SDS 14 `gapbase/p3.v3` (`Gap3_Create`, read with Ghidra) is GAP to a UNIX login (pty, `/bin/login`), not a Services gateway, so most of Drongo's GAP has nothing to compare there. What it does check agrees with Drongo: session parameters other than 11, 12, 21, 22 are unimplemented (0); a transport list must be two long, the second a teletype (illegalTransport 2 otherwise); a service transport (7) other than 0-3 is serviceNotFound (20); a pty it cannot get is serviceTooBusy (17); a refused login start is userNotAuthorized (19). Delete and Reset do nothing there. Its Create results are two words (a session handle), as Drongo's.

- Greeter (dial-in ports): the Services 11.0 TTYGreeter messages, in GreeterConfig (Services 11.2 floppies): "Services 11.0 Greeter. Type CR to begin.", the choice of service type (Interactive Terminal Service, Services Executive, Quit; the Mesa Executive is not offered), "Please specify name of <type>: ", "Locating <name>...", "Making connection...", "failed." with "Name is not registered in Clearinghouse.", "Name is registered in Clearinghouse, but not as specified service type.", "Name specified contains an invalid organization or domain name.", "Service is not available at this time.", "Service did not respond to connection request." and their follow-ups, "Invalid choice.  Reenter.", "Input too long.  Reenter.", "  ...cancelled." and "Greeter disconnecting.". Code check: GreeterUserImpl and GreeterImpl have no symbols and were not read line by line; the order of the screens is Drongo's reading of the messages. Not done: the name pattern listing ("<name> -- <description>", "No matches found.") and connections to another server's ITS or Executive (Drongo opens no GAP connections to other servers; such a name gets "Service did not respond to connection request.").

- SDS 14 `p3.v3` (GAP 3) is a different service, a login gateway to a UNIX shell (`/bin/login` on a pty), but its Create shows how GAP requests are checked: the session parameters must be one of the terminal kinds (oldTtyHost 11 to tty 22), else unimplemented (0); the transport list must be two long, a service (7) then a teletype, else illegalTransport (2); a service type it does not offer is serviceNotFound (20); no pty is serviceTooBusy (17). Drongo checks the transports and service the same way. It takes any session parameters; the Services 11 Greeter (GreeterImpl, no symbols) has not been read to say whether Services refuses the non-terminal ones.

### Time Service

- Services 11.2 `TimeServerImpl` answers with version 2, type 2 (response), the time, then the zone direction, hours and minutes, the daylight-time start and end days (masked to 11 and 9 bits), whether the tolerance is known, and the tolerance as a long. Drongo's answer has the same fields in the same order. GlobalView 2.3's client (`Temp/SetTimeImpl`) broadcasts version 2, PEX client type 1, three times 700 ms apart, and takes the first reply of client type 1 at least as long as a response (12 words): the same layout.
- SDS 14 GVDS `TimeServerImpl` (named) answers only version 2; Drongo also answers the old Pilot form (packet type 173B), for older clients. Its packet types: 1 time request (2 reply), 3 statistics (4), 5 reset (6), 7 stop (8), 9 start (10), 11 internal time request (12, between time servers), 13 note new version. Reset, stop and start are taken only when sent to the server, not broadcast, and carry no credentials; they and the surveyor (`TimeServerClockImpl.SurveyorProcess`, which sets the clock from other time servers) are how Time Servers keep each other right. Drongo's clock is the host's, so it serves only the time request; the others are not answered.
- A server whose clock reads before 1968 (0x7E059280 seconds from 1901) is wedged (`ReadValidTime`, admin message 4) and answers only requests sent to it, not broadcasts, until the clock is right again (message 5). Drongo does the same (test); only a large Clock Offset can bring it about.
- The tolerance: `TimeServerClockImpl.ErrorInternal` gives the error when the clock was last set plus a drift of 1000 ms a day and a wobble of up to 1000 ms over the first hour; a server whose clock has never been set by reset or survey says the tolerance is unknown. Drongo's clock is the host's (kept by the host), so it says known, 10 ms: a deliberate difference.

### Interactive Terminal Service

No ITS code exists in any source (Services 11.2 floppies, SDS 12, SDS 14), so this follows the ITS User Guide 10.0 (610E0290), the ITS booklet (610E02890) and the Services Maintenance Guide (610E09050, chapter 12); the notes are in `docs/audit/its.md`. Code check: none possible; recorded as manual-sourced.

- Reached at the ITS Address (Telnet, default localhost:3336) or by GAP service 3 (`SERVICE_ITS`); registered in the Clearinghouse (interactiveTerminalService 10008) on the server's object, or under its own name after Rename.
- User side: Logon/Logoff/Quit, Set Height/Width/Padding/Terminal/Flow Control, Help (15 topics), teletype line editing (BACKSPACE echoes `\c`, CTRL-W the word in parentheses), the field editor (CTRL-F find, CTRL-W, CTRL-R, ESC), "More text? (Y/N):" paging. Mail: List Mailbox, Display/Delete/Undelete Message, Create Message, Answer, Forward with the deliver menu and number lists (Current, Next, All, Deleted, Undeleted, `*`, Old, `x`, `ntom`, commas); messages are MailFormat 3 notes on this server's Mail Service; deletions at logoff. Filing: every directory and file command on coresident or remote File Services, XModem (checksum or CRC) Store/Retrieve. Printing: Interpress and text (converted with the formatting options' font, orientation and line formatting) to this server's printers.
- Sessions: at most 8 (Set Resources), numbered 0-7 for tracing; idle warning at 9 minutes ("Command timed out. Type any character to maintain connection."), disconnect at 10 (booklet); Stop Service ends sessions ("Connection terminated by operator.").
- Profile: a file named for the user in the "ITS User Profiles" drawer of their home File Service (booklet), else `its/config.db`.
- Executive (ITS>): List Users, Rename, Set Tracing with the Maintenance Guide's texts; Set Resources (Drongo).
- Not done: Xerox 860 and Memorywriter files (no file type numbers or formats in the sources); "Send as Xerox 860"; mail to mailboxes on other servers (needs interserver mail); printing to another server's Print Service (needs a Printing client); the note of a text file is asked for but not kept; the CTRL-F CTRL-F pattern key is a guess (the guide names the pattern prompt but not its key).

### Remote Batch Service

No RBS code exists in any source (Services 11.2 floppies, SDS 12, SDS 14), so this follows the Services Maintenance Guide and Installation and Setup Guide (May 1988, chapter 13) and the Guide to System Administration Activities (chapter 14); the notes are in `docs/audit/rbs.md`. Code check: none possible; recorded as manual-sourced.

- The line: the RS-232-C port is a TCP connection carrying BSC characters as Hercules' 2703 BSC adapter does (no SYN fill, no BCC; DLE doubled in transparent text), so an emulated MVS/JES2 or VM/RSCS RJE line is the partner. Dedicated lines call the port's line address (Drongo's question), automatic dialing calls the phone number (`host:port`, or Hercules' `ip*ip*ip*ip*port`), answer-only and manual-dialing lines listen at the line address.
- BSC (IBM GA27-3004): ENQ bid with primary/secondary contention, ACK0/ACK1 alternation, NAK resend, WACK then ENQ, ENQ for a lost answer, EOT; non-transparent records split at IRS, 3780 IGS blank compression on send and expansion on receive, DC1/DC2 component selection; transparent DLE STX for XNS and Foreign data. Waits are 3 s for an answer and 20 s for the next block, the usual BSC timeouts; the retry counts are Drongo's.
- Tasks: a folder in the job submission drawer, checked every N minutes; its "Instructions..." document's lines `DP:`, `WP:`, `XNS:` (Filing Serialize), `Foreign:`; sent tasks are deleted, failed ones are copied to "Error Folder" in the drawer and their creator gets a mail note. ETX after each file or only after the last (Allow to insert ETX). SIGNON/SIGNOFF records for mainframes. Received files go to the output drawer as `<hh:mm:ss> (<DP|WP|XNS|Foreign>) <partner>` unless `RBSRECEIVEDFILENAME:(n) name` is in the first 100 lines or a `//*RBSRECEIVEDFILENAME:` comment was sent in JCL; XNS data is Filing Deserialize.
- Executive (RBS>): Add/Change/Delete Partner, Add/Change/Delete/Show Port, List Contents, Rename Service, Set/Show Interpretation, Show Partner, Show Statistics (every section of the guide's report), and the start screens (initializing, validating, scratch space, port and partner checks, the default partner, the partner choice) with the guides' words. Set Interpretation lasts until the service stops, as the guide says.
- Not done: 860 document conversion (Tables 14-1 and 14-2 of the Activities Guide; no 860 format in any source): DP and WP send text files only; the "answer within 30 sec." timeout (the question waits); the initial bid response (Drongo always answers a bid with ACK0, never WACK); hardware line speed and duplex are recorded but mean nothing over TCP.

### 850/860 Gateway Service

No GWS code exists in any source (Services 11.2 floppies, SDS 12, SDS 14), so this follows the 850/860 Gateway Service 10.0 booklet (610E02830), the 1988 Maintenance Guide (chapter 14) and Guide to System Administration Activities (chapter 15). Code check: none possible; recorded as manual-sourced.

- The line: one caller at a time, answered at the configuration's line address (Drongo's question; the port is TCP carrying BSC characters as for the Remote Batch Service).
- Documents the 850/860 sends are delivered as mail to the mail clerk (the booklet: the 850/860 protocols can't address recipients). A block whose text is `name/password` is a poll: the user's messages are sent to the caller, each deleted once sent (booklet: "Invalid file polls occur when the format differs from this: name/password"). Two-minute get, put and control timeouts; DLE EOT is a remote disconnect; statistics with the booklet's words, those other than sessions, blocks sent and good blocks received listed only when not zero.
- Executive (GWS>): Add, Change, Delete and List Configuration (mail clerk name, domain and organization defaulting to the GWS's, duplex, the eight line speeds of the Maintenance Guide's menu), Start (initializing the name and description the first time, then "Validating Clearinghouse entry for", gatewayService 10009) and Stop ("Disconnect active users?"). Add Configuration refuses when the Remote Batch Service holds the local port, and Add Port refuses the other way.
- Drongo's reading, not documented: the 860's identification is taken as an ID sequence before its ENQ containing "850" or "860"; a call that never bids counts as an invalid terminal ID. Documents are delivered as text notes (EBCDIC records converted, transparent data as bytes); 850 to 860 conversion and the 860 document format are not known, so 850 translation and format statistics stay at zero.

### Print Service

Read from SDS 14 GVDS: Print Service (named; `NSPrintCourierServerImpl` serves Printing 3, `NSPrintImpl` does the work) and PARC Cedar `Printing3.cr`:

- Errors: `NSPrintImpl`'s internal codes map to Printing 3's: 1 InsufficientSpoolSpace (1), 2 MediumUnavailable (4), 3 SpoolingQueueFull (7), 4 Busy (0), 6 SpoolingDisabled (6), 0xf and 0x13 ServiceUnavailable (5), 0x16 TooManyClients (9), anything else SystemError (8). Drongo answered a printer it does not have with 4, which is MediumUnavailable; it now answers ServiceUnavailable 5 (test).
- GetPrintRequestStatus: the status and a message. Pending says "Service Status: started.  " or "Service Status: stopped.  " (printing on or off, two blanks as in the code), in progress "Total Pages: n", a finished request (completed, with warning, rejected, aborted, canceled) "Completion Date: " and when it finished. Drongo now keeps when a request finished and says so (tests). The date's form is Drongo's own (`exec::format::local_date`): the code fills it from a template that is not in the carved data.
- Print options honoured as `NSPrintImpl` does: copyCount, recipientName (named on the banner page instead of the sender), pagesToPrint (first and last page counted from 1, clipped to the master; test), priorityHint (low 0, normal 1, high 2; a high request prints before older normal ones, test; another value is InvalidPrintParameters). printObjectSize, message, staple and twoSided are taken and not acted on. mediumHint: a known paper size that is not the printer's (a Formatting Print Service's: its target's papers) is MediumUnavailable (4), before the master is taken (test `a_medium_hint_for_paper_the_printer_lacks_is_medium_unavailable`); `NSPrintImpl.ConvertMediaAndAppend` only puts the medium on the job, and the Print Service's check behind its code 2 was not read, so the comparison is Drongo's; another size (dimensions) is taken. releaseKey (Printing3.cr: an Authentication HashedPassword, 177777B none): `NSPrintImpl.Print` puts any other key on the job; Drongo holds such a request (status held, in the queue, not printed) until the PS Executive's Release Job lets it go (tests `a_release_key_option_other_than_177777b_holds_the_request`, `a_request_with_a_release_key_is_held_until_released_with_its_password`).
- Commands: SDS's PS Executive (`PSExecutive*.messages`: jobs, priority, password release, data files) differs from Services 10; Drongo keeps Services 10's and adds Release Job (`PSExecCImpl.ReleaseJob`, texts 74, 94, 146-148, 153, 192 of `PSExecutive.3.3hS`): refused in a remote Executive ("Jobs may only be released at the Print Server"), a held job picked from "Jobs which require a password", confirmed, and released when the password hashes (Authentication's simple hash) to its key. The comparison inside `PSExecCImpl` (its interface calls through `TransactionRequest`) was not read; the hash is inferred from releaseKey's type. Printing instructions (`PSCommandEImpl`) are not read yet.

Font lookup, read from SDS 14's Interpress decomposer (the GVX 2.1 CD's `gvxworkspace/Imaging:_Basics`, carved with `tools/gvds-carve.py` and read with `llvm-objdump -d -r`: `ImagerTypefaceImpl`, `ImagerTypefaceJDExtrasImpl`, `ImagerCDTypefaceImpl`), and the CD's `Printer Font Options` data file:
- `ImagerTypefaceImpl.Create` looks for a font name in this order: each font creator with the name as it is; each creator again allowing another character code version (`ImagerCDTypefaceImpl.XCCreate` matches `xerox/xc*/<face>` and takes the face in any XC version, a Kanji set only for Kanji); a PostScript-compatible face of the same design (`ImagerTypefaceJDExtras.GetComparableFont`: 16 CG-CS faces, each with its AD/BS/LT twins, the table's last entry tried first); the substitution font, `Xerox/XC1-3-3/` and the family set by Change Interpress Parameters (Modern by default), with `-Bold` added when the name holds `-Bold` and `-Italic` when it holds `-Italic` (`SetSubstitutionFont`, case ignored); else "Unable to find substitute for font". Drongo looked for the name alone and drew anything else with a built-in face, so `xerox/xc1-1-1/modern` printed with a built-in face though XC1-3-3 Modern was installed. Checked: the same order (tests); XC1-3-3 is tried before XC1-2-2 and XC1-1-1 (Drongo's choice: how `XCCreate` ranks several versions was not read to the end). Only when not even the substitution font is installed does Drongo still use a built-in face, with its warning; a PostScript twin or the substitution font is named in a job warning.
- `GetCharMappingProc` maps codes between the version a name asks for and the version found: XC1-1-1 against XC1-3-3 (with XC1-2-2, XC1 and XC2) changes only the hyphen, 55B to 167055B and back (`MapXC111ToXC133`, `MapXC133ToXC111`). Checked (tests). The XC82 and Kanji maps are not done.
- The Xerox print fonts keep characterMasks and characterMetrics as property vectors of code and value (`Xerox.XC1-3-3.Modern`: 783 characters, codes 41B to 176772B); Drongo read them only as vectors indexed by code, so an installed Xerox font drew nothing or the wrong characters. It now reads both forms (test).
- The CD names its font files three ways: `Xerox.XC1-3-3.Modern-Bold-Italic` (the standard sets), `Xerox.XC1-3-3.Optima.Bold.Italic` (the licensed sets: Optima, Times, Helvetica, Univers, Quartz, Classic Thin, the Printwheel and Terminal faces) and `Xerox.XC2.LT-Univers-55`; a master asks for `xerox/xc1-1-1/optima-bold`. Drongo kept the second form as `xerox/xc1-3-3/optima/bold`, which no name matched, so every licensed face printed with a built-in face. A font is now known by its name with the face's parts joined by hyphens (test over all three forms).
- An installed font that Drongo cannot draw is passed over for the next font in the order above, and the job warning says "installed as ..., which Drongo cannot draw yet" (test). Drongo's choice: SDS's own creators would draw it.
- 47 of the CD's 85 Interpress font masters (the PostScript-compatible and other licensed faces) hold their characterMasks as one encrypted sequence of type 14 beginning "Xerox/LCE", which a Xerox printer decrypts with a key Drongo does not have. Drongo names that ("a licensed font with encrypted character masks") instead of failing short of a value, installs such a file as a font from a floppy, and prints with the next font or a built-in face, with the warning above.
- Printer fonts: besides Interpress masters (NS file type 4499), SDS 14's Print Service installs printer fonts of types 4298 and 4500 (`FontController.KnownFontFileType` in GVDS: Print Service, carved from the GVX 2.1 CD). On the CD these are the licensed faces (Optima, Times, Helvetica, Univers, Quartz), Classic Thin, the XC1-1-1 Printwheel and Terminal faces, and the Arabic, Hebrew, Chinese and Japanese sets: 81 files of character bitmaps at 300 dpi, the licensed faces in ten sizes from 6 to 24 points, the Printwheel faces in one. Drongo installed them but drew none, so every licensed face printed with another font. It now draws them (`interpress/printer_font.rs`, which sets out the layout): a character prints with the bitmap of the size nearest the one shown, scaled to it, and moves by that size's escapement (tests). The layout was read from the files themselves, not from Xerox code: the code in SDS 14 that images these files was not found in the carved Print Service or Imaging Basics (whose font creators read Interpress masters, `.cd` files and CFontSolution's `.fis`/`.icf` outlines). Checked: all 81 files on the CD read, 255,910 bitmaps across their sizes, and Optima printed from the CD file at 10 and 24 points matched its design by eye (not a test: the CD fonts are licensed, so the tests build a small font of the same layout). Drongo's choices: the nearest size, scaled, where a 300 dpi printer would have only its sizes; a file copied from the CD with its PC File Access wrapping is read inside it. Not done: the `+Arabic`, `+Hebrew`, `+Chinese` and `+Japanese` sets are installed under their own names and not joined to the face they extend.

Color, read from the Interpress 3.0 standard (XNSS 048601: FINDCOLOR, FINDCOLOROPERATOR, FINDCOLORMODELOPERATOR, MAKESAMPLEDCOLOR), the Cedar 10 Imager on the PARC archive (`ImagerColorImpl`: the Xerox Color Encoding Standard models; `ImagerHighlightContextImpl`: how a color prints on the Xerox 4850 highlight printer, "Siena"), GlobalView's Remote Printing and Printer Registration Tool (GVX 1.0 and 2.1 CDs), and the ViewPoint 3.1 Upgrade Summary:
- Which printer: the Xerox 4850 Highlight Color Laser Printing System (later the 4890) is the color printer that took Interpress over XNS and that GlobalView drives; Remote Printing calls it Siena and offers Highlight Printer Reds, Greens and Blues. No full color Xerox printer took Interpress over XNS in these sources: the 4700 color printer is reached from GVX only by UNIX printing (PostScript over lpr). So Drongo emulates a 4850 with red, green or blue highlight toner, chosen per printer (PS Executive Set Parameters, Printer; the Manager's Printer row; `print.printer.set` with `model`). Every printer is a 4045 until set otherwise, as before.
- How a workstation knows: the Printer Registration Tool sets Clearinghouse property 20037, "PS ES PID" (Print Service Extended Support), to one word, 0 extended, 1 color, 2 both; Remote Printing's `BackEndImpl` reads it and only then writes color printing instructions (`PrintingInstructionsImpl.WriteColorAttributes`: "standard", "primarySets", "primarySetsSelect" with colorants `[Xerox, Simple, Black]` and `[Xerox, Simple, Blue | Red | Green]`). Drongo sets 20037 to color (1) on a 4850's Print Service entry and removes it for a 4045 (test). Checked by code: SDS 12 and 14 GVDS Print Service never write or read 20037 (no `or …, 581` in either, where Remote Printing GVX 1.0 and 2.1 have four each), so an SDS print server neither tells workstations it has color nor prints in color; Services 11.2's partial set has no Print Service code. This part follows the workstation and the 4850, not a Services print server.
- Color models (`interpress/color.rs`, as Cedar 10 makes them): Xerox/GrayLinear, GrayDensity, GrayVisual, Map, BuildMap, RGBLinear, Research/RGBLinear, YESLinear, CIELAB, HighlightLinear and Process (reflectance signals only), and the named colors Xerox/Highlight, Xerox/Solid/* and Xerox/Simple/* (tests). A model Drongo does not know prints as its nearest kind with a job warning; an unknown named color prints black with a warning, as Drongo did for every color before.
- How a color prints on a 4850 (Cedar's `ImagerHighlightContextImpl`): a gray is black toner alone; a HighlightLinear color prints its black and highlight amounts as given; any other color is split into white, highlight and black by Harrington's pictorial mapping against the toner's own color, so a red prints in highlight toner on a red 4850 and in black on a blue one (tests). Sampled colors print each pixel the same way (test). On a 4045 a color prints as its gray, as before. A black and white page prints the same black on both (test).
- Output: the history PDF of a 4850 page is a two bit image of white, black and the toner color (tests); the toner colors are the Color Encoding Standard's solid red, green and blue (Drongo's choice: no measured 4850 toner colors were found). Black and highlight are halftoned with complementary dither orders so the two toners do not print on the same dot (Drongo's choice).
- Not done: Remote Printing's printing instructions (primarySets) are taken as part of the master and not read; checked 2026-12-20 that SDS 14's Print Service reads none either (no instruction names in any of its seven objects but the plex words of the two-sided option; `PSCommandEImpl` is printer-font file management), so the master goes on as it came, as Drongo; Process models with signal types other than reflectance; extended (2) capability. Not tried: a GlobalView workstation's Color Processing option against Drongo.

### Formatting Print Service

The Print Service's code is in SDS 12 and 14 (GVDS: Print Service; being read, see Print Service). What follows came from the Print Service 10.0 booklet (610E02810: Formatting Print Service maintenance and status messages) and the 1988 Maintenance Guide (Changing the Target Print Service, Updating paper handling options). Code check: open against GVDS: Print Service.

- Set Target Print Service makes a printer a Formatting Print Service: "Enter Clearinghouse name or network address"; a name missing its domain or organization takes the Print Service's and is looked up (this server's Clearinghouse, then others found by broadcast); an address is `network.host.` in decimal (hyphen groups allowed), octal with `B` or hexadecimal with `H` starting with a numeral. The target's paper handling (GetPrinterProperties) is asked for and kept; if it does not answer, a warning and Letter, no stapling, one-sided. The choice survives restarts (print/config.db, table targets), and the target is asked again each time the Print Service starts.
- Forwarding: documents go to the target unchanged by Printing 3 Print (immediate bulk data, name, sender, copy count), in queue order. A refusal leaves the document queued with the booklet's forwarding status ("Target Print Service not responding.", "busy", "queue full", "Queuing disabled at Target Print Service.", "Document too large." and the rest, from the Printing 3 error), logged once per change, and it is tried again every 10 s (Drongo's interval) or at once after Set Target Print Service or Cancel Document. A forwarded document's master is deleted and it reads "Forwarded"; List Documents says "Being forwarded" while it waits.
- GetPrinterProperties and media in GetPrinterStatus report the target's papers, stapling and two-sided copy, so workstation printer icons see the target's options.
- Query Target Print Service shows the Clearinghouse name, network address, spooler, formatter and printer states and the paper handling, as the Maintenance Guide's example, and keeps the paper handling. Show Status shows "Printing option: Formatting Print Service", the target, its paper handling and the forwarding status.
- Not done: the FPS's own formatting (Services 10 decomposed masters into a secondary Interpress master for the 9700/8700; Drongo forwards the master as it came). Delete Target Print Service is Drongo's (Services chose the printing option at installation).

### Communications Monitoring Service

No CMS code exists in any source (Services 11.2 floppies, SDS 12, SDS 14; Services 11 only names it in the Clearinghouse's property list and the installation menu), so this follows the Communications Monitoring Service 10.0 booklet (610E02870) and the 1988 Maintenance Guide (chapter 17). Code check: none possible; recorded as manual-sourced.

- Executive (CMS>): Help, Register and Rename Communications Monitoring Service (while stopped), Save Log, Set Log Attributes, Set Log Name, Set Monitoring Profile, Set Protocol, Set Remote Log Handling, Show Active Log, Show Log, Show Monitoring Profile, Show Statistics (only while the protocol is SNA), Start and Stop Communications Monitoring Service, Start and Stop Logging, with the booklet's prompts ("Select protocol to be monitored", "possible product option(s)", "Select protocol level", "Amount of data bytes to record" 40-600, "Maximum number of entries" 100-200, "Log file comment" up to 100 characters, "Include Statistics in log?", "Specify display format", "Choose RS232C port to monitor", "Log name", "Backup log automatically?", "Remote Directory", "Maximum number of logs stored", "Store every Nth log", the Confirm questions) and messages (Monitoring Profile Set., Protocol information set., Log attributes set., Log Name Set., Logging Stopped., Log # n started at, the Profile ERROR line-number messages, Completing outstanding file operation ...Done., `<file + time stamp>... stored.`, Monitoring profile information may not be changed..., SNA/X25 software not loaded.). Every Set command and Show Log stop logging; logging never starts by itself.
- First start: "Enter service name", "Enter service description", "Confirm", then registration ("A new Clearinghouse entry was (not) created."). The entry carries the address list and the CMS property; its number is Drongo's (10026): Services 11 names "Communications Monitoring Service" among its properties but no CHEntries list found gives the number. The CMS gets a password of its own so it files remote logs as itself (the booklet: add it to the remote directory's access list).
- Logging: two working logs of entries of at most the profile's bytes; transfers in one direction within 20 ms share an entry (Drongo's, so a line's characters read as transducer Gets and Puts as in Appendix C). A full log goes to the local log file (the log name, in the working directory) and logging carries on in the other; with auto-logging every Nth local file is also stored in the remote directory as the log name plus a time stamp, until the maximum number of logs (the filing threshold); a directory that fails turns auto-logging off ("Profile ERROR found in Remote Directory...auto logging disabled."). The banner follows Appendix C; Hardware names Drongo's host.
- Lines: the External Communication Service's ports (host bridges, dial-in callers) and the local port (line 0) of the Remote Batch and 850/860 Gateway Services. Display formats HEX, OCTAL, ASCII (seven bits, control characters by name as in `<CRLF>`) and EBCDIC.
- Not done: SNA and X.25 monitoring. Drongo has no SNA (3270 SNA emulation) or X.25 software, so Start Logging and Show Statistics answer "SNA software not loaded." / "X25 software not loaded.", as the booklet does when that software is missing.

### Server Monitor

Built from Services 11.2 `SMServiceConfig` (`ServerMonitorImpl`, `ServerMonitorNotify`, `AsynMessagesImpl`, `SMOperatorImpl`; no symbols) with `SMS.messages`, and the Server Monitor Service 10.0 booklet.

- Commands: the fifteen of `SMS.messages` 3-17, with its prompts and messages word for word (Server name, Sampling rate in minutes, Add another monitored server?, Immediate Notification?, Workstation name (or address), Choose option, Backup location, Restore configuration from backup?, the server line `<name> (Net <net>,  Processor <processor>) <state>`, the statistics lines, the states unknown, responding, not sure yet, not responding).
- Polling: `ServerMonitorImpl` entry 16 calls Network Management (Courier program 30 version 0, below) procedure 1 through `NetMgtClientImpl` and gets the server's [boot time, current time]; Drongo polls the same way (it polled with an XNS Echo before, which a Services monitor never sends). The `Socket` and `Router` calls in `ServerMonitorImpl` belong to its event listener, not the poll. Entry 23 moves the state: an answer is responding; a miss after responding is "not sure yet"; a miss from unknown, not sure yet or not responding is "not responding" (Drongo made a first miss "not sure yet" before; test `a_first_poll_that_goes_unanswered_is_not_responding_and_a_miss_after_an_answer_not_sure_yet`). A changed boot time is a restart: Show statistics now has "Last restart" (`SMS.messages` 69), the boot time last answered. On some Network Management errors Services waits a second and calls again (catch 13); Drongo calls once.
- Events (decoded from Services 11.2 `ESRConfig` and `SMServiceConfig`; the earlier note here that reports travel on program 34 was wrong): a Server Monitor registers its server as an event recipient with the monitored server's Event Site Registration (Courier program 139, procedure 0, entity 2, the IRS phone-line events). When the monitored server has an event to report, its `ESRTransmitClient` calls Event Site Notification (program 140, procedure 0) at each recipient's address, once and without retry, and the monitor's `ESRTransmitServer` decodes the report with the description registered for its (entity, code) and calls the handler `ServerMonitorNotify` registered (entity 2, code 101, "IRS Phoneline change"). Program 34, Asynchronous Messages, only carries a line of text with an optional sender: the monitor uses it for Immediate Notification to a workstation.
- Registering (`src/exec/sms.rs`): Add Monitored Server and Verify register this server with the monitored server through program 139 procedure 0, entity 2, recipient [this server's name, 0, this server's name, its Courier address]. Remove Monitored Server unregisters through procedure 1 and says "Removing but unregister failed. <1>" (`SMS.messages` 123) when that fails. List Remote Server's Event Recipients calls procedure 4 and lists each recipient as `<server> (Net <net>,  Processor <processor>)` (the form in `SMServiceConfig`'s strings), then "Total SMS Event Recipients: <1>" (19), or "There are no SMS Event Recipients." (18); Delete Remote Server's Event Recipient lists the same, asks which and "Are you sure?", and calls procedure 1. Replies are said as the findings' table has them: NoSuchProgram is 122 on Add and 125 on Verify, as before; error 1 [c] is 136 + c, error 3 [c] 126 + c, error 2 [c] 129 + c. A Verify that registers says "Verified <1>." (49); another failure says "Added but register failed. <1> Retry later with Verify Monitored Server commmand." (121, its spelling kept) or "Verify <1> failed. <2>" (124). Tests `verify_registers_with_the_monitored_servers_event_site_registration_and_remove_unregisters` (two servers on a NetHub), `a_server_found_in_the_clearinghouse_is_monitored_listed_and_removed`, `a_failed_call_says_what_the_server_monitor_says`.
- Drongo's choices in registering: the calls carry this server's own strong credentials when its Clearinghouse keeps the monitored server's strong key, which is the usual case for a Services server in a domain Drongo keeps (Services calls with the server's own identity; `authentication::own_credentials`, test `this_server_makes_its_own_strong_credentials_for_a_server_whose_key_it_keeps`); otherwise the logged-on user's simple credentials; otherwise none. Verify answered with alreadyRegistered says "Server is already verified." (136) alone. A rejected version says "Protocol version mismatch." (143), a rejected procedure "Procedure is not available." (145), NoSuchProgram on the two list commands "Not implemented." (144), and a call that gets no answer "Unknown error reason." (149). A server that monitors itself registers in its own store directly, since its own connections do not reach it.
- Taking events (program 140, `src/xns/esr.rs`): Notify's argument is [source: Name, time: LONG CARDINAL, entity, code, data: SEQUENCE OF UNSPECIFIED], with no results. For entity 2 code 101 the data is read as `SMEventsIRSImpl` entry 2's 19 words (word 0, a LONG at words 1-2, a state at word 3, a Name, a STRING, five words, a STRING) and turned into the handler's two lines, `<1> <2>: IRS circuit "<3>"--<4>.` (state UP, DOWN or UNDEFINED, from the handler's choice on word 3: 0, 1, anything else) and `<1>: IRS circuit is UP.` or `... DOWN.` (any state but 0). Drongo fills `<1>` with the record's Name, `<2>` with words 1-2 as a date and `<3>` with the first STRING; those meanings are inferred. While the Server Monitor is started the lines go to the server log and by mail to the users told of the monitored server at the report's network and host (the handler looks the server up by address); otherwise, or for any other event, the answer is error 0 [1], and a record that does not decode is error 0 [4] (`ESRTransmitServer` answers a stream error with 4). Tests `notify_hands_an_irs_change_on_and_refuses_other_events`, `an_irs_change_reads_back_and_makes_the_server_monitors_lines`, `the_server_serves_program_140`, `a_running_server_monitor_mails_an_irs_change_to_the_monitored_servers_users`.
- Notifications: users on a server's list get a MailFormat 3 note when it goes down or comes back (the Services notice comes from `NetMgtMail`, whose text is not on the floppies, so the wording is Drongo's), and the IRS lines above when an event comes. Immediate notification to a workstation is recorded but not sent: Drongo does not send program 34 yet.
- Configuration: `sms/config.db`; Backup Server Monitor stores the file "Server Monitor database" at a File Service path, and Start offers to restore from it, as the booklet describes.

#### Event Site Registration and Asynchronous Messages on Drongo's own server

- Program 139 (`src/xns/esr.rs`, store `src/esr.rs` in `esr/config.db`): served as `ESRRegisterServer` serves it. 0 Register and 1 Unregister take [auth, entity, recipient], where a recipient is [name: Name, privileged: CARDINAL, serverName: Name, address: NSAddress]; 2 ListEntities takes [auth] and returns [verifier, SEQUENCE OF CARDINAL]; 3 ListEventTypes and 4 ListRecipients take [auth, entity] and return [verifier, SEQUENCE OF [name, entity, code]] and [verifier, SEQUENCE OF recipient]; 5 and above are NoSuchProcedure. Entity ids are 1-6, at most five entities have a slot and each holds five recipients; a recipient is known by network and host, so the same ones again are error 1 [0]; a full entity gives up its first recipient that is not privileged, else error 1 [4]. Register must authenticate (else error 3 [0]); it sets privileged to whether the caller passes the membership check and keeps the caller's address in place of the one sent. Unregister must authenticate and is allowed from the recipient's own network and host or to a privileged caller, else error 3 [1]. The lists take anyone, null credentials included, and give an empty verifier for simple credentials. The store is written on every change, as Services writes `EventRecipients.database`. Tests `register_takes_the_callers_address_and_sets_privileged_by_the_administrator_check`, `register_and_unregister_need_good_credentials`, `unregister_is_for_the_recipients_own_host_or_an_administrator`, `the_lists_take_anyone_and_name_entities_event_types_and_recipients`, `other_procedures_and_versions_are_rejected`, `the_server_serves_program_139_with_the_connections_address`, and the store's `a_recipient_is_known_by_its_net_and_host_and_kept_in_order`, `entity_ids_run_1_to_6_and_five_have_slots_at_most`, `a_full_entity_replaces_its_first_unprivileged_recipient_or_refuses`, `the_recipients_are_kept_on_disk`.
- Drongo's choices in 139: the membership check is taken as administering the server's domain (`chs::Database::administers`, true for anyone while the Clearinghouse is in Genesis). The kept address is the connection's network and host with socket 5, not the connection's own socket. A call with no caller's address (one that did not come over a connection or packet) is refused with error 1 [6]. A store that cannot be read or written answers error 3 [2]. Drongo checks credentials itself, so it never raises error 2. ListEventTypes lists nothing, since Drongo reports no events. A recipient that makes way in a full entity goes without a word (Services raises a signal first, open question 3).
- Program 34 (`src/xns/asyn.rs`): procedure 0 of versions 0 and 1 is served, version 0 [text: STRING], version 1 [text, hasSender: BOOLEAN, sender: Name only when TRUE], with no results; any other procedure is NoSuchProcedure and any other version NoSuchVersion [0, 1]. Drongo has no herald, so the text goes to Show Server Log as "Message from <sender> (net <n>, processor <p>): <text>" under Asynchronous Messages. Tests `version_0_carries_only_the_text_and_version_1_a_sender_when_it_says_so`, `only_procedure_0_of_versions_0_and_1_is_served`, `the_server_answers_program_34_and_hands_the_text_and_caller_on`, `a_message_goes_into_the_server_log_with_its_sender`.

Still to do: Drongo sending program 140 reports when its own IRS circuits go up or down, since what each word of the 19-word record means is not settled; Drongo sending program 34 version 1 for Immediate Notification ([notice, TRUE, server name] to the workstation's socket 5, once, a failure only logged). Open, as the findings list them: what `CH[39]` (2, 3, 0) checks, taken here as administering the domain (1); whether the stored address's socket is the connection's or 5 (2); what the signal before a full entity's replacement does when nothing catches it (3); the IRS record's field meanings (4); what program 140's problems 0-5 mean and which one a recipient raises for an unknown event (5, Drongo answers 1); the Server Monitor's mapping from errors to `SMS.messages` 126-149, matched by order (6); which subsystem each entity id 1-6 stands for (7); whether `NSName[20]` and `NSString[41]` are ThreePartName and STRING on the wire, and whether ListEventTypes' two CARDINALs go on the wire (8); and which workstations serve program 34 (9). A capture of a Services 11.2 Server Monitor registering with Drongo, then a report, would settle 2, 4, 5 and 8.

### Network Management (Courier program 30)

Every Services 11.2 server runs `NetMgtServiceConfig` (ServicesBaseConfig, inside `NSStubsConfig`): `NetMgtServiceImplA` entry 3 exports Courier program 30, version 0 ("Network Management" is written in its code), and its dispatcher (entry 6) answers procedure numbers below 40 from a table its main body fills: 1 B.4, 2 B.5, 3 B.11, 4 A.10, 5 A.11, 6 B.9, 7 B.7, 8 B.10, 10 D.12, 11 D.15, 12 D.14, 13 B.6, 14 B.3, 15 C.7, 16 C.8, 17 C.6, 18 B.8, 21-24 E.2-E.5, 31 D.16, 32 D.11 (module letter, entry); every other number is NoSuchProcedure. `NetMgtClientImpl` is the client (Create with program 30 version 0).
- Layouts and errors: read from Services 11.2's code (`NetMgtSupport` descriptions, workers in `NetMgtServiceImplA`-`E`, decoded 2026-12-20 from `svc11-ServicesBaseConfig`). A worker raises Courier error [number, CARDINAL] (`NetMgtServiceImplA` entry 5): 1 load, 2 disk, 3 authentication, 4 [1] Executive not loaded, 5 reports. Words a description does not note go on the wire in memory order, so a LONG among them goes low word first (procedure 22's second LONG, TomP's session and values).
- Served by Drongo (`src/xns/netmgt.rs`, tests in `src/xns/netmgt/tests.rs`):
  - 1 (B.4) no arguments, results [boot time, current time] as LONG CARDINALs of Xerox time (`NetMgtSupport` entry 8; Services takes the boot time from `SpecialSystem` unless Courier's own start time is later and within a day); 2 (B.5) no arguments, result the running boot file's build time (`Runtime` 17), for which Drongo gives its executable's modification time. Tests `procedure_1_answers_the_boot_time_then_the_current_time_in_xerox_time`, `a_server_monitor_polls_another_server_for_its_boot_time`.
  - 3 (B.11) no arguments, one CARDINAL: real memory in K words rounded up to a 64K-word step (`((pages + 255) >> 8) << 6`). Drongo reads the host's memory from /proc/meminfo; any host with more than 128 MB, and a host whose memory cannot be read, answers 65472, the last step a CARDINAL holds (Services would keep the low word). Test `procedure_3_answers_real_memory_in_k_words_rounded_up_to_64k_words`.
  - 4 (A.10) no arguments, the version record [CARDINAL 2, CARDINAL 3, STRING, LONG CARDINAL null time 0x7E059280, LONG CARDINAL Courier's start time]. Drongo keeps Services' two CARDINALs (what they stand for is not read) and the null time; the STRING (Services: "D* Version 12.0") is Drongo's own, "Drongo Version" and its version, and the start time is Drongo's, the one procedure 1 gives. Test `procedure_4_answers_the_version_record_in_the_services_layout`.
  - 5 (A.11) no arguments, a SEQUENCE of [LONG CARDINAL program, CARDINAL lowest, CARDINAL highest version, STRING name, LONG CARDINAL]. Drongo lists the programs its dispatcher answers right now (Clearinghouse, CHAccessControl, Authentication and GAP always; Filing, the three Mail programs, Librarian, Adobe and Printing while their services run; Network Management) with the versions each accepts. Only "Network Management" is a name read from Services; the others are Drongo's, and the last LONG, of unknown use, is 0. Tests `procedure_5_lists_the_courier_programs_the_server_answers`, `procedure_5_lists_what_the_server_dispatches`.
  - 6, 7, 8 (B.9, B.7, B.10): Drongo keeps its files in host folders, not Pilot volumes, so it answers as a diskless Services server (`System` 22 set) does: 6 [0, 0xFFFF] (no drive), 7 the 13-word volume record all zero (empty label, null Volume.ID: the end of the list), 8 a null next Volume.ID and four empty [STRING, CARDINAL, CARDINAL] boot file entries. Diskless Services fills 8's strings with the boot files it was loaded from (`BootFileInfoNoDisk`); Drongo was loaded from none. The arguments (2, 5 and 5 words) must be there (else InvalidArguments); their values do not matter. Answering one volume for the data directory was not chosen: the volume record's type and status words are not read for certain, and the host's free space cannot be read without a new dependency. Test `procedures_6_to_8_answer_as_a_diskless_server`.
  - 18 (B.8) a STRING, no results. Services shows it at the Executive, or on the display without one; Drongo writes it to the server log under "Network Management", where Show Server Log shows it. Services put on the network without a server (Dunnock's) take it and show it nowhere. Test `procedure_18_shows_the_text_on_the_console`.
  - 21 (E.2) no arguments, a SEQUENCE of [three words, Name], one per Executive session. Drongo lists its open Executives, local and remote; the first word is 1 when someone is logged on and the Name is then theirs, else [0, 0, 0] and three empty strings. What Services' second and third words hold (`NSExecCImpl` 4) is not read; Drongo gives 0. Test `procedure_21_lists_the_open_executives_with_who_is_logged_on`.
  - 22 (E.3) no arguments, a SEQUENCE of [STRING name, STRING second text, CARDINAL state, LONG CARDINAL, LONG CARDINAL (low word first), CARDINAL, CARDINAL, STRING], one per service run (loaded). The name is the service's Executive name ("File Service"); the second text, its word and the last STRING are what Services gives a service with no second text (empty, 0, empty); the LONGs, from a service's `NetMgtServiceSupport` record, are 0. Services' state values come from records its services register and are not read (32 is a service with no record); Drongo's states are its own choice: 1 started, 2 stopped. Test `procedure_22_lists_the_services_run_with_their_states`.
  - 23 (E.4) a CARDINAL state, a BOOLEAN: whether any service run is in that state, in Drongo's numbering. Test `procedure_23_says_whether_any_service_is_in_a_state`.
  - 24 (E.5) no arguments, a Name: the user logged on at the Executive (`NSExecAImpl` 46), or three empty strings. Services has one Executive at its console; Drongo gives the user of its local Executive, or else of the first open Executive someone is logged on to. Test `procedure_24_answers_the_user_logged_on_at_the_executive`.
  - Error 4 [1] (Executive not loaded) for 21-24: a Drongo server's Executive is always there, so its services never raise it; Services built without a server (Dunnock's localnet) have no Executive and do. Tests `procedures_21_to_24_raise_error_4_without_an_executive`, `a_servers_executives_services_and_log_answer_network_management` (a real server's Executives, services and log).
- Not served (NoSuchProcedure), with why:
  - 10-12 (D.12, D.15, D.14): start, stop and renew CPU and I/O reports sent once a second as raw IDP packets to an address. Decoded, but no client of them is in the sources, and the report packet's header is not decoded.
  - 13 (B.6) enter the debugger, 14 (B.3) reboot (`TemporaryBooting`, "Remote Interrupt from Network Management Service"), 15-17 (C.7, C.8, C.6) load a boot file onto the server's system volume and run it, 31 and 32 (D.16, D.11) the 8010 maintenance panel's usage display: 8010 hardware and Pilot volumes that Drongo does not have.
- Expedited: `NetMgtServiceImplA` entry 3 also exports a single-packet Courier server whose procedure 0 answers [address list, BOOLEAN Executive loaded, CARDINAL machine type]; its socket is not settled, so Drongo does not answer it.
- TomP (Courier program 35, versions 2-2, `TomPImpl` and `TimerTomP` in ServicesBaseConfig) is decoded: 0 lists the registered measurement objects (Services registers only "Timer", the real-time clock in milliseconds), 1 an object's counter descriptions, 2 opens a sampling session tied to the caller's address, 3 reads its values (32-bit, low word first), 4 ends it. No module or configuration in the sources calls it, Server Monitor included, so Drongo does not serve it; the request's other four words and how its errors become Courier errors are not read.
- Open: the meaning of procedure 4's CARDINALs, 21's last two words and Services' service states; whether Services' Server Monitor shows anything from 3-8 or 21-23 (only 1 and, inferred, 24 have a caller there; `ServerInfoImpl` calls the rest); the workstation information protocol below still answers nobody logged on, where procedure 24 now names the Executive's user.
- `ListenerImpl` (same configuration) answers socket 24, the workstation information protocol whose layouts GlobalView 2.3's `WSInfo.mesa` and `WSInfoClientImpl.mesa` give: a Packet Exchange packet carrying an expedited Courier call to program 23, version 6, procedure 1 with a request kind. Its main loop (entry 3) rejects another program (0), procedure (2) or version (1, range [6, 6]); answers locate (0) with locateReply [1, size 0] when its host is within [first, last] (entry 5) and not in the list (entry 6), else stays quiet; pilotInfo (2) with pilotInfoReply [3, size 48: time (`Time`), boot time (`SpecialSystem` 10), boot file date (`Runtime` 17), system and physical volume names, 40 bytes each] (entry 7); xdeInfo (4) with xdeInfoReply [5, size 26: logged on to the Executive (`NSExecAImpl` 46), the herald version in 6 bytes (`NSHeraldImpl` 6), the user's name "local:domain:org" in 40] (entry 4); other kinds go to registered procedures or reject invalidArguments (3). Checked: Drongo answers the same (`src/xns/wsinfo.rs`, tests); having no Pilot volumes it gives its own name for both volume names, nobody logged on, and its version.

### Librarian

- Code: Services 11.2 LibrarianService (14 modules, no symbols); the XDE 5.0 "Project Management Librarian" floppy carries the same service, and its Workstation floppy the client tool (LibrarianTool, no symbols).
- Commands: the thirteen of `LibrarianService.messages` 0-12. Which texts each uses, and in which order, is read from LibServControl's calls to its message procedure (key = message number + 1); what each does is the XDE Project Management Services System Administrator's Guide's (610E00220, chapter 3), whose examples indent prompts three spaces ("   Database name: MesaDFs") and name a registered database in full ("Registering 'MesaDFs:OSBU North:Xerox' ... done."). Create Database ("Illegal database name.  Special characters not allowed.", "Creating '<1>' ... done."); Destroy Database only while the service is stopped, "Which database?" then "Destroy <1>.  Confirm", and it does not unregister; Register and Unregister Database "Database name" ("No such database."); Set Readers and Set Writers "Group allowed to read/write this data base" (`*` anyone, the guide's default); Set Authentication Level strong or simple (simple the default); Set Backup Path "Path to back up files for this data base" and "Number of backup versions to keep" (3, as the guide's three highest versions); List Databases "Database name" (a pattern) and "Verbose feedback?" (parameters and data file); Backup Databases every database now ("<1>: backup started./completed.", "Store of ... failed:", "  Continuing to next database."), and the service backs each up every 24 hours itself, again half an hour after a failure, with the server's credentials; Recover Database "Database name", "Recovery path" (the backup path filled in), "Recover will delete existing data base.  Confirm"; Checkin Libject "Libject name" ("Checking in <1> ... ", "Not checked out.", "Not found."); Toggle Tracing "Tracing now on."/"No more tracing." (on at start). Drongo keeps a database in one SQLite file, not Xerox's .Records, .BTree and .Log, so Verbose feedback lists that file and the backup is one file `<database>.LibDB`.
- Clearinghouse: a registered database is an object (in the server's domain unless named in full) whose librarianService property (10014, CHEntries0) names the service it lives on; the service's own object has a librarianService group of its databases, which Unregister Database leaves.
- Protocol: done. LibCourierServImpl exports Courier program 20, versions 1 and 2 (entry 24: `LIB 20, LI0, LI1, LI2` before Courier.ExportRemoteProgram); its dispatcher (entry 15) sends procedures 0, 1, 3, 4 to entry 3 (LibServImpl 38, 44, 45, 43), 2 and 6 to entry 4 (48, 47), 5 and 7 to entry 6 (40, 36), 8 to entry 17, 9 to 12, 10 to 19, 11 to 13 and 12 to 18. The layouts are LibCourierSvcImpl's descriptions (noteSize, then noteParameters/noteString/noteArrayDescriptor/noteChoice at word offsets): a session is three words and a verifier (entries 5, 8); Logon takes [XString database, credentials, verifier] (7) and returns a session; the libject calls take [session, XString] (6), Read/ReadAndLock add a SEQUENCE 160 OF CARDINAL of atoms (11) and return [property list, BOOLEAN, verifier] (12: the BOOLEAN is LibServImpl 48's second result, always TRUE after ReadAndLock), Write/WriteAndUnlock add a property list (13); a property list is a word and a SEQUENCE 160 OF Property (2), a Property an atom and a CHOICE (4: variant sizes 1,3,4,3,4,3,3,4,1,1 words, tags 1 LONG CARDINAL, 2 SEQUENCE 1500 OF UNSPECIFIED, 3 STRING, 4 SEQUENCE 250 OF STRING, 5 LONG INTEGER, 6 XString, 7 SEQUENCE 250 OF XString, 0/8/9 empty); 10 takes a STRING and returns a CARDINAL with a verifier (16, 9) and 11 the reverse (17, 10): LibServUtils 14/15 look names up in, and add them to, the atom table that LibServUtils starts with ChangeTime and CheckOutUser; 12 takes [session, XString after, XString pattern, CARDINAL condition, XString user] and returns [XString, verifier] (14, 15): LibServImpl 0x568 walks the hash table after a key, and with a condition keeps only locked libjects whose CheckOutUser (a STRING or XString property) is the user. Every result but Logoff's ends with a verifier (Auth's verifier description). What the workers do: Create (0x376) makes the libject with ChangeTime and an empty CheckOutUser, or raises 13 if it exists (6 if the table is full); Destroy (0x42c) 11 if none; Lock (0x467) 11, 12 if locked, sets CheckOutUser to the session's user; Unlock (0x4dd) 11, 14 if not locked, 15 (0x147e) if another user has it, sets ChangeTime; Write (0x11ba) 11, 14 if not locked, merges by atom (0x1355); Logon (LibServImpl 39, 57) 4 for no such database, 2 if the database wants strong credentials, 3 for an Auth error, 0 if the user is in neither group. Errors are Courier errors numbered as LibPropList's ERROR codes, no arguments (catch 6 and entry 2: Courier[8] with the code); LibServControl's catch phrases give 11 "Not found.", 14 "Not checked out.", 5 "Database is unavailable.", 6 "Out of virtual memory". Drongo's names for the procedures are its own (no symbols). Not read from the code: the property list's first word (Drongo writes the count), what tags 0, 8 and 9 stand for (kept as sent), which session flag lets a user check in another's libject (Drongo: nobody over Courier; the Executive's Checkin Libject does), and whether readers are refused the changing calls (Drongo refuses them with 0). Unchecked against a real LibrarianTool.
### Adobe

- Code: XDE 5.0 AdobeService.bcd (the "Project Management" floppies; 20 modules, no symbols), disassembled; its strings give every command name (AdobeServerControl's table: Backup Systems … Update Specified ARs, "Examine UpdateList" in one word as registered, where the guide writes "Examine Update List") and the texts Drongo prints. PARC's Cedar Adobe gives the protocol: Adobe2.cr (program 75 version 2, 23 procedures, Bill Jackson 1990, "derived from Adobe of Mesa 14.0") and AdobeP75V2ClientImpl, whose hand edits are the XDE service's departures from Courier's standard representation. AccessCHImpl tests the adobeService (10013) and librarianService (10014) properties, so the two services share their Clearinghouse handling. The Administrator's Guide (610E00220 chapter 2) gives what each command does, its questions and its examples; the Cedar AdobeDoc shows a Services 11.0 server prompting "Adobe>" and "Enter Fully-qualified DataBase or Service Name".
- Commands: all 22, with the availability the guide gives (Destroy AR System and Put Default User File only while the service is stopped; Find DataBase/Service at any time; the rest while started). System choice "Adobe systems", eight-space numbered list, "Enter System number (1..n)" ("invalid system number was entered"). Put System Description reads the description file from the working directory ("Enter description file", "Parse Only?", "Parsing Description... OK.", "Storing Description ... ok.", "Done.", "Adobe system already exists."). Show System Parameters, Examine UpdateList ("Update List is empty", "Update List contains: 4-24,50"), Show Accelerator Activity (readerIn, writerWaiting, writerIn, open), Show Client Activity, Set Start/Stop Time (hh:mm or hh:mm:ss, "Invalid Time Entered!"), Put Submit Number (1..2147483647, Confirm), Change Location of ARs (a new version), Register/UnRegister System ("Enter Fully-qualified DataBase Name", "Registering <name>", Confirm, "Done.", "RegisterDatabase not successful.", "Unsuccessful in unregistering database."), Find DataBase/Service (a system's service, or a service's systems), Get/Put Default User File (working directory `<system>.user`; "already exists on working directory.", "Default User file does not exist.", "file must be local."), Make Accelerator File ("Fields of <system>", "No accelerator file for this field because it is an unbounded string", "Making Accelerator file for <field>: 1.. 20 .."), Update All ARs, Update Specified ARs ("Enter a range of AR numbers.", first and last), Change FieldList (Modify, Add, Remove; field types DateTime, Numeric, Bounded String, Enumerated, Unbounded String; "MaxLength (1..512)", "DependsOn?" with field numbers and "Enter number (0 if NIL DependsOn)", "Independent EnumeratedItems"/"EnumeratedItems dependent on <item>", "EnumeratedItem", "SystemMust Default for <tool>" for Edit, Submit, Report, Query, Sort and QueryList, "Is this right?", "Editing ARs: 1.. 20 ..", "<field> added./modified./removed.", "Can't delete arId field", "Can't delete field because it is depended on by <field>", "Field with that name already exists!"), Backup Systems ("Backup path", "Backup path is set to:", Confirm, "Storing System Description... Done", "Storing .user file...", "Storing ...Updater Backing...", "Storing ...Accelerator Files..."), Destroy AR System ("Name of system to delete", "No AR system by that name!", "Save/Backup anything relating to this AR System", the four "Save …" questions, "Go ahead with Destroy?", "Destroy request canceled."), Restore AR System ("Name of AR System to restore", "Restore From:" with the location hint, the four "Restore …" questions, "this system already exists").
- System descriptions: the guide's syntax ([SystemParams] SystemName, Host, Directory, Version, NumberOfFields; a section per field with Type ARId/DateTime/Numeric/BoundedString/Enumerated/UnboundedString, MaxLength, DependsOn [field, item], EnumeratedItem [name, key], Default [tool, default]; a dependent enumerated field has a section per item of the field it depends on) and ParseSystemDescriptionImpl's error texts ("Error - Empty Description!", "Error - <section> has an empty description!", "Error - <section> is duplicated!", "Error - Dependent item not found for section <section>", "Error - Not as many fields as described!", "Error - Missing or bad attribute  <section>", "Error - Missing or bad attribute value for <section>", "Error - No ARId field specified!", "Error - More than one ARId field specified!", "Error - File not found!"). A Default makes that tool's default SystemMust. The guide's Personnel Records example is a test.
- Protocol: done. Results go out in the layout the PARC client reads (see `src/xns/adobe.rs`): field lists with a `required` word per tool whose last one, for an enumerated field, is its possibility count, and each possibility's item count after the last item name of the one before; sets of ARs with their length two or three times and each run's 16-bit length twice and a zero; GetLocationOfARs a five-word file ID (this server's File Service directory's ID when the ARs are on it, else zeros) and the host's name organization first; GetSystemDefaultUserFile and GetAcceleratorInfo answer with bulk data at once, reading no descriptor (CrRPCBuggy: "AdobeCourierServerImplA.GetSystemDefaultUserFile ... doesn't deserialize the bulk data transfer tag"); AboutToStore and UpdateAcceleratorField give the AR before the version, CompletedUpdate two more words, LookupARs the relation twice, the value's type and the bound set's length inside the value (a numeric value low word first). Field lists in arguments are taken in that layout or the standard one. Every error is Adobe2.cr's Error [why: Problem] (99): unknownSystem, obsoleteVersion when a StaticTarget's version is not the system's, systemAlreadyExists, fileNotFound, parameterInconsistency, others. The updater: an AR announced by AboutToStore and not completed in five minutes goes on the update list (the guide, 2.4.2); Update All/Specified ARs and UpdateAccelerators add to it; each day between the start and stop times every AR is listed once; the server's 15-second timer reads up to 50 listed ARs (`nnnnn.AR`, ARAccessImpl's `Field: value` lines ending in CR, `'` quoting the next character) from the system's host and directory and sets their accelerators; a listed AR with no file is dropped.
- Not read from the code: which Problem each failure raises in the XDE service (Drongo's choice above), whether it raises the separate errors 0-17 instead of Error 99 (the PARC client takes both), the GetAcceleratorInfo bulk layout (PARC's client never read it: "Report doesn't use the Adobe accelerators because of some problems with bulk data transfers"; Drongo sends each AR's number then the asked fields' values as strings, the numFields+1 strings per AR of its commented-out reader), what In and NotIn compare (Drongo: containment), and the AR file's character after each line's CR, which PARC's reader skips (Drongo writes none and skips a line feed). Drongo keeps a system, its accelerators and its update list in `adobe/config.db`, not the service's AdobeFolder files (Accelerators.dir, Description.file, DefaultUser.file, UpdaterBackingFile); backups are those four files by name, the description written in the guide's syntax. Unchecked against a real XDE Adobe tool.

### Server, Executive and clients

### Time, Boot, Internetwork Routing, Test

- Boot (observed with real boot code): the 6085's EtherInitialDove fetching MesaDaybreak.db over SPP never acknowledges the connection's system packet; the 8010's germ loses a page sent right behind it. Drongo sends the system packet alone and, when nothing has pulled page 0 150 ms later, sends page 0 asking for an acknowledgement (test). A profile's `[Boot Service]` section line is not an entry.
- X.25 (manual-sourced): Add X.25 Network asks the booklet's Form IRS1 screen in order: "Enter local port number (0-63)", "Should this line be autostarted?", "Select line speed" (1200 to 9600 bps), "Local address" (X.121 digits), "Retransmission timeout (3...20)", "Maximum number of retransmissions (1...100)", "Maximum number of outstanding frames (1...7)", "Network types" (Tymnet, Uninet; Telenet; DDX; International DDX), "Protocol ID", "Switch virtual circuit range" start (1-4095) and stop (2-4095), "X25 network description", "Confirm X25 network information". One network per IRS ("The X.25 network already is defined."); Change and Delete are refused while SVCs exist, in the booklet's words. An X.25 SVC asks "X25 network address of remote host", "Autostart?", "Circuit description" (at most eight SVCs); Start and Stop Circuit say "X.25 SVC call to <remote host> has been started." and "... has been stopped. Circuit: <description>"; Show Statistics names the SVC "(X.25 SVC, X.25 network "<description>")" and adds "Statistics for X.25 network:" and "X.25 network not started.". Drongo has no public data network: an SVC also asks where its line goes (TCP, like the other circuits), and List X.25 Network's status (Drongo's layout; the booklet shows none) follows its SVCs. HDLC statistics are not kept.
