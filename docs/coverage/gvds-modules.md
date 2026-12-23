# SDS 14 GVDS modules

Every module of the SDS 14 GVDS applications (the Services Mesa code ported to GlobalView, read with names; see [../audit/gvds.md](../audit/gvds.md)), by application: its named procedures and how far it has been compared. Written by `tools/gvds-inventory.py`; statuses come from `docs/coverage/status.tsv`, the same file as the Services 11.2 inventory (a module of the same name in both has one status).

Status: **open** (not yet read), **read** (read, behaviour noted in COVERAGE.md), **checked** (Drongo matches it, with a test), **n/a** (GlobalView, UNIX or storage internals Drongo has no need of).

## Clearinghouse Service (10/44)

| Module | Procedures | Status |
|---|---|---|
| AuthRemoteProgramImpl | 18 | checked (internal to Courier CallProblem (GenerateCallError)) |
| AuthServerOpsImpl | 34 | checked (CheckSimpleCredentials FALSE for a wrong password, simpleKeyDoesNotExist [initiator] for no key; GetStrongCredentials errors; credentials lifetime 86400 s) |
| CHADC | 34 | checked (update order: arguments and lookups before rights; illegal properties (this commit)) |
| CHAdminAImpl | 64 | read (cold start, expunge, add/remove domain and organization to service, start/stop/suspend; glue and replicas not kept by Drongo) |
| CHAdminBImpl | 19 | read (locked add of organizations and domains, sibling-domain copy and local destroy; Drongo: `add_keeper` and `stop_keeping` in chs/system.rs) |
| CHAdminDataImpl | 5 | n/a (server name and expunging flag kept in the CH profile; Drongo keeps its own configuration) |
| CHAntiEntropyImpl | 50 | n/a (replica reconciliation (checksums, global timestamps); Drongo keeps one replica per domain by design) |
| CHDBImpl | 40 | n/a (in-memory index of the object store (name hashes, keys, entry cache, domain and organization tables); Drongo uses SQLite) |
| CHDBRestart | 9 | n/a (database restart: version check (no downgrade), scavenging dead, duplicate and invalid objects) |
| CHDomainAccessImpl | 26 | read (lookup/enumerate/update/insert with retries; GetReturnCode not-found codes as Drongo for local domains; WrongServer with the servers to ask for a domain another server keeps) |
| CHEntryConvertImpl | 3 | checked (old property numbers for ListObjects and RetrieveItem; old value layouts rebuilt (27/28/54 passed as new)) |
| CHIntentionImpl | 30 | n/a (intention log for crash recovery of updates and server state; Drongo relies on SQLite transactions) |
| CHIsMemberClosureImpl | 30 | checked (breadth first, no depth limit, wildcard members not looked into; result cache not copied (stale answers)) |
| CHLogImpl | 6 | n/a (formats Clearinghouse log lines into ServerLog) |
| CHMailer | 26 | n/a (update propagation by mail between replicas (not built by design)) |
| CHMiscPolicyControls | 6 | read (registers statistics (uptime, database pages, MUX heap, auth stub cache, future timestamps) in CHPolicy, which Drongo does not have) |
| CHNetMgtCourierImpl | 24 | read (argument and result layouts of program 142, which Drongo does not serve) |
| CHNetMgtServerImpl | 20 | read (program 142: CHPolicy remote control; not served (no CHPolicy, no client)) |
| CHObjectHandler | 56 | read (object layout (timestamps, alive/deleted properties), replica merge, casing choice, checksums, repair; nothing Courier-visible beyond CHReader/CHADC) |
| CHObjectHandlerGroups | 52 | read (group layout factored by organization and domain, members sorted with case ignored; RetrieveMembers order as Drongo) |
| CHPolicyImpl | 50 | read (named operations with allowed flags and instance limits; Drongo sets no such limits (COVERAGE)) |
| CHProfileImpl | 23 | read (service profile in the option file (name, description, database size, CHS name, expunging, health)) |
| CHReader | 34 | checked (access rights (groups, aliases), ListProperties hidden 0-2, 20101 withheld; IsMember closure open) |
| CHSMessagesFileBImpl | 4 | n/a (reads the Clearinghouse message file (texts not in the reference set)) |
| CHServerDispatcher | 39 | checked (procedure dispatch; internal codes = Courier problem numbers (SDS 14 GVDS)) |
| CHServerPacketExchanger | 0 | read (expedited calls: procedure 0 always, others only if CHProtocol marks them (table in the GVX base, not read), else CallError useCourier; open) |
| CHTimeImpl | 16 | n/a (update timestamps [GMT, host, sequence] for replication, zombie discard; Drongo: the stamps of chs/system.rs, a time and a host, and deletions are kept) |
| ChSvcAddOrChangeMisc | 16 | read (Add Alias/Service/Workstation/Server, Change Workstation, Change Password (UserOk compares the name with the server's own)) |
| ChSvcAddOrChangeUser | 11 | read (Add/Change User; lastNameIndex where the last word starts, as Drongo) |
| ChSvcAuthGlossImpl | 3 | read (Executive text for Authentication call and authentication problems) |
| ChSvcAuthMessagesFileImpl | 0 | n/a (reads the Authentication message file (no procedures)) |
| ChSvcBackup | 24 | read (Backup and Restore to a file service, two versions kept, as Drongo) |
| ChSvcDatabase | 34 | checked (Add Domain: creator administers the new organization and domain; organization password deliberately not implemented (owner)) |
| ChSvcDelete | 4 | read (Delete Alias, Delete (object)) |
| ChSvcGroups | 39 | read (groups, moderators (SDS 14 only), group/domain/organization access; revoking the server's own name refused, last-administrator warning (not built)) |
| ChSvcList | 22 | read (List Aliases, Domains, Organizations, Objects, Services, Hosts) |
| ChSvcMisc | 12 | read (Change/Show Default, Show Status (database status report)) |
| ChSvcShow | 21 | read (Show Server, Service, Workstation, Network Host, User (10003 and 31), Domain, Organization, Size) |
| ChSvcShowHostsAndPorts | 11 | read (Show Host and Show RS232C Port (SDS 14 only)) |
| ChSvcTop | 38 | read (command registration, start/stop, service profile, expunge; SDS 14 extra commands listed in COVERAGE) |
| ChSvcUtilities | 75 | read (name checks for Add (spaces, printable characters, forbidden characters), "already registered" type naming) |
| KeyStoreImpl | 27 | checked (key procedures' CallErrors (SDS 14 GVDS RaiseCallError)) |
| OldCHEntriesImpl | 24 | checked (UserDescribe and service layouts used by RetrieveItem; RS232C/CIU/IBM host layouts open) |
| StubStarter | 0 | n/a (starts the Clearinghouse stub (no procedures)) |

## Distributed Services Common Software (9/74)

| Module | Procedures | Status |
|---|---|---|
| CompactorImpl | 29 | n/a (heap compactor) |
| FileCommon | 2 | n/a (file helpers) |
| InbasketCourierImpl | 68 | checked (Inbasket 2 argument descriptions by procedure (GetSize at 9 with Logon's arguments)) |
| InbasketImpl | 15 | read (client stub; calls GetSize as procedure 9 (see InbasketServerImpl)) |
| InbasketOldCourierImpl | 21 | checked (Inbasket 1 layouts, List stream) |
| InbasketOldServerImpl | 52 | checked (Inbasket 1 served (src/xns/mail/old.rs)) |
| InbasketServerImpl | 82 | checked (procedures 0-9 (GetSize is 9: get_size_answers_as_procedure_9_and_10); Logon InbasketInUse (a_second_logon_to_a_mailbox_in_use_is_inbasket_in_use_with_the_holder); RetrieveEnvelope, ChangeBodyPartsStatus as SDS; GetSize credentials not dropped) |
| LKAMImpl | 28 | n/a (keyed access method (name hash, key pages)) |
| LogDisplayImpl | 10 | read (log by name and LogWatch export (entries 2-4 only)) |
| MCHBitmapImpl | 6 | n/a (volume page bitmap) |
| MCHVolumeImpl | 24 | n/a (Mail/CH volume on UNIX (scavenge, desktop post)) |
| MGWCHImplA | 29 | read (X.400 gateway Clearinghouse routing (squashed names, org lists)) |
| MGWCHImplB | 30 | read (X.400 gateway Clearinghouse routing (continued)) |
| MGWControlImplA | 7 | read (well-known gateway names) |
| MGWDescriptionsImpl | 19 | read (X.400 gateway descriptions) |
| MGWUtilitiesImpl | 3 | read (X.400 gateway utilities) |
| MSBackDoorImpl | 4 | read (internal PostMail/ReadMail for the server's own mail (CH mailer)) |
| MSBackupImpl | 41 | read (backup to a File Service: parameters, force, auto, restore (Drongo: src/mail/backup.rs, Services 11.2 command names)) |
| MSBucketsImpl | 24 | n/a (per-server delivery buckets for forwarding) |
| MSCommandExtrasImpl | 14 | read (Set/Show Parameters: read-mail wait, 300-3000, 1-500, 1-7, 1-4 (meanings in external texts); not in Drongo) |
| MSExtInterfaceImpl | 103 | read (SDS Mail Service commands (Add/Delete/List Mailboxes with primary and secondary mailboxes and moving, Show Delays/Message Lengths/Other Servers/Protocol Usage/History/Session Activity/Status, Shutdown); texts external, Drongo follows Services 11.2's command set) |
| MSFormatConversionImplA | 0 | read (old message to new (crate::mail::old::to_new)) |
| MSFormatConversionImplB | 0 | read (new message to old; forwarded headings and report texts not done) |
| MSFormatConversionImplC | 0 | checked (FormatForwardedHeader, AppendForwardedMessagesToNote (tests every_note_goes_into_the_old_note_a_blank_line_apart and others in mail::old)) |
| MSFormatConversionImplD | 0 | read (format conversion helpers (within the C/D frames)) |
| MSHeapScavenger | 16 | n/a (Mail Service heap file repair) |
| MSHelpImpl | 22 | read (help for the 21 SDS Mail Service commands (texts external)) |
| MSInterserverBCImpl | 34 | checked (program 126 v2 served, ForwardMessage's stream too (interserver_version_2_forward_message_delivers_the_counted_names_and_the_old_message); its sending side read) |
| MSInterserverCourierImpl | 0 | read (program 126 descriptions (see Courier programs, 126)) |
| MSInterserverImpl | 45 | read (program 126 v3 (see Courier programs, 126)) |
| MSLookupsImpl | 51 | read (Clearinghouse lookups for the Mail Service (mailboxes 31, access lists, membership closure)) |
| MSMessageMgtImpl | 39 | read (postmark, message ID, delivery and non-delivery reports, remail; Drongo reports only at Post) |
| MSMsgsImpl | 9 | n/a (loads the external Mail Service message files 1-4) |
| MSNetMgtCourierImpl | 75 | checked (program 135 v2 (src/xns/mail/netmgt.rs); not exported yet) |
| MSPolicyImpl | 53 | checked (operations, limits, session timers (src/mail/policy.rs, sessions.rs); willingness formula (Drongo at no load)) |
| MSQueueImpl | 37 | n/a (input, pending and forward queue files) |
| MSQueueReaderImpl | 41 | read (delivery by site kind, DL expansion, moderated lists, timeouts, forwarding (see Mail Service; Drongo delivers locally only)) |
| MSRestartImpl | 77 | read (start, profile, self-registration, degenerate (no local mailboxes) Mail Service, expunge) |
| MSScavengeImpl | 6 | n/a (Mail Service file check and rebuild) |
| MSServerCacheImpl | 15 | checked (other Mail Services' up/down cache (Show Other Servers)) |
| MSSiteCacheImpl | 30 | read (recipient site cache (local, forward, gateway, pending, bad) and cache flush) |
| MSSiteCacheInternalImpl | 0 | n/a (site cache storage (within MSSiteCacheImpl)) |
| MSStatsImpl | 7 | checked (delay and message-length statistics (src/mail/stats.rs)) |
| MTBCImpl | 22 | checked (MailTransport 4 served (src/xns/mail/old.rs)) |
| MailCommonCourierImpl | 31 | read (mail socket 26 (GetSocket), mailbox property description, shared descriptions) |
| MailErrorsForBCImpl | 192 | read (new-to-old error and reason mapping for MailTransport 4 and Inbasket 1 (old.rs keeps version 5's numbers, as GetErrorInfo)) |
| MailFormatImpl | 54 | read (heading attributes 1 messageID, 2 originator, 3 authorizing, 4 to, 5 cc, 7 inReplyTo, 10 subject, 13 replyTo, lists <=500: src/mail heading the same) |
| MailGatewayImpl | 47 | read (X.400 Mail Gateway database (partners, intervals, ports, code name); Drongo's gateway is the dial-up XNS one; X.400 not done) |
| MailServerDispatcherImpl | 0 | read (exports MailTransport 4-5 and Inbasket 1-2 (see Mail Service)) |
| MailStreamImpl | 40 | read (message serializers, old/new attribute and reason conversion (MapNewToOldReason, used by old.rs)) |
| MailStubDispatcherImpl | 16 | read (client calls with and without a session, expedited calls, local short-cut) |
| MailTransportCourierImpl | 0 | read (MailTransport 5 descriptions and GetError (within MailCommonCourierImpl's frame)) |
| MailTransportEnvelopeFormatImpl | 0 | read (envelope and report encoding (X.400 report items read past by Drongo)) |
| MailTransportImpl | 43 | read (client stub: Post, retrieval, ServerPoll broadcast and direct poll, GetLocations (see Mail Service)) |
| MailTransportServerImpl | 0 | checked (procedures, ServerPoll, MailPoll asks only for the slot) |
| MailTransportServerInternalImpl | 0 | read (internal plumbing of MailTransportServerImpl (no own wire behaviour)) |
| MailboxImpl | 77 | read (mailbox file: entries, statuses (big/small, old status), body-part status, compaction; Drongo keeps its own store) |
| MailboxMgrImpl | 51 | checked (ActOnACL: owner, alias, group members) |
| NSFileSystem | 36 | n/a (Mail Service file system on UNIX files) |
| ObjectDirImpl | 20 | n/a (heap object directory) |
| RNameImpl | 46 | read (RName CHOICE: 0 XNS name, 1 gateway record (4 XStrings, org units <=20, personal 0/1, GW info <=10 pairs): src/xns/mail.rs read_rname reads the same) |
| Reader | 11 | n/a (heap reader) |
| ReaderAlloc | 14 | n/a (heap reader allocation) |
| SharedKeysKeysImpl | 0 | n/a (shared keys holder) |
| StableStorageImpl | 25 | n/a (stable storage) |
| StableStorageRestart | 11 | n/a (stable storage restart) |
| VMCacheMgr | 22 | n/a (virtual memory cache) |
| VMCacheOps | 21 | n/a (virtual memory cache) |
| VMControl | 2 | n/a (virtual memory for the heap files) |
| VMFile | 29 | n/a (virtual memory files) |
| VMPageMgr | 3 | n/a (virtual memory pages) |
| VMPageOps | 8 | n/a (virtual memory pages) |
| Writer | 29 | n/a (heap writer) |
| XPatternsImpl | 4 | read (wildcard matching of strings and names (Drongo: chs patterns)) |

## Mail Service (0/1)

| Module | Procedures | Status |
|---|---|---|
| MSStarter | 0 | n/a (starter that loads the Mail Service configuration; SDS 14 mail runs on the UNIX side) |

## Network Initialization Utility (1/3)

| Module | Procedures | Status |
|---|---|---|
| GenesisUtilImpl | 13 | checked (Apply's checks and order (genesis_checks_as_the_network_initialization_utility_does_and_in_its_order); CH database size not asked) |
| GenesisUtilMessagesFileImpl | 0 | n/a (loads the external messages file (texts not on the CD)) |
| GenesisUtilWinImpl | 10 | n/a (GlobalView form window for GenesisUtilImpl (Drongo: the Manager's genesis page); CheckGenesis = CH genesis lookup) |

## Print Service (3/38)

| Module | Procedures | Status |
|---|---|---|
| CheckAlpineFileImpl | 2 | n/a (at start, looks for a UNIX file (the "Alpine" printer support) and logs "Looking For ..."; a GlobalView/UNIX check Drongo has no equivalent of) |
| ForLocalPrinting | 1 | n/a (sets GlobalView's RopeFileParam ("32768 100 512 4") for local printing; a GlobalView setting) |
| NSPrintCourierServerImpl | 0 | checked (Printing 3 dispatcher (procedures 0-3), NSPrintError mapping) |
| NSPrintCourierUtilityImpl | 0 | read (Courier descriptions of the Printing 3 arguments and results: same layout as Printing3.cr; enums unchecked) |
| NSPrintImpl | 28 | checked (Print (client limit 10, priority, options onto the job, error mapping), GetPrinterProperties, GetPrinterStatus, GetPrintRequestStatus status and messages) |
| NSPrintMessagesFileImpl | 0 | read (loads the "XNS Printing Protocol" message domain (NSPrint.3.2g texts used by NSPrintImpl)) |
| PSChoicesImpl | 26 | read (watches the font directory and builds the font family list for default font choices (Change Interpress Parameters' families); Drongo lists its installed fonts the same way, from the fnt directory) |
| PSCommandAImpl | 21 | read (start/stop service, printing and spooling, register/remove the service on the network, rename, expunge: each a TransactionRequest to GlobalView's print core (not carved); SDS's stop offers Immediately or After Current Job Completes (texts 264-269), Drongo keeps Services 10's stop with a reason) |
| PSCommandBImpl | 31 | read (system parameters: default font, break page (enabled, frequency, format, medium, master), error page, copy mode, output mode, printer data directory: SDS's Interpress parameters; Drongo keeps Services 10's Set Parameters and Change Interpress Parameters' substitution font) |
| PSCommandCImpl | 14 | read (cancel, delete, change priority, release and list jobs: each one TransactionRequest call to the print core (not carved), so queue rules are not here; list display statuses (Pending, In Progress, Being Canceled, Completed (W), Held ...)) |
| PSCommandDImpl | 23 | read (current media, hints for a test pattern (medium, plex, copies), Print Test Pattern and Show Status through the print core, statistics reset, diagnostic status procedures) |
| PSCommandEImpl | 24 | read (printer data files (FNT, FRM, LGO, IMG, LIB, SPL, SEQ, XCS directories): add, delete, list; font file types 4298, 4499, 4500 (KnownFontFileType, in COVERAGE); copy into FNT fails while the directory is locked (texts 101, 109)) |
| PSDataImpl | 9 | n/a (private, service and mailbox data records of the PS Executive) |
| PSExecAImpl | 30 | read (PS Executive Start/Stop Service, Printing, Spooling, Change Service Name, Service Expunge (texts 21-26, 47, 48, 68, 182, 201, 259): SDS's commands; Drongo keeps Services 10's Start/Stop Printing and Queuing) |
| PSExecCImpl | 30 | read (Cancel Job, Cancel All Jobs, Change Job Priority, Delete Job, Delete All Jobs, List Jobs, Release Job (Release Job built in Drongo, see COVERAGE); priority menu 0x65-0x69 (system low to system high); Drongo keeps Services 10's List/Cancel Document) |
| PSExecClientDataImpl | 3 | n/a (per-client data of the GlobalView Executive) |
| PSExecContextImpl | 6 | n/a (per-command settings kept between calls of a GlobalView Executive command) |
| PSExecDImpl | 24 | read (Show Status, Show Statistics (jobs, pages, jams since reset, boot, total: texts 137, 138, 149, 206), Reset Statistics; SDS's forms; Drongo keeps Services 10's) |
| PSExecEImpl | 40 | read (Add, Delete and List Data Files from a desktop or remote File Service folder (texts 3, 10, 13, 87, 88, 107); Drongo installs fonts and test patterns by its Services 10 commands and from floppies) |
| PSExecHelpImpl | 1 | read (DisplayHelpMsg: one help text per command (PSExecutiveHelp.3.3h); Drongo's help follows the Services 10 commands) |
| PSExecHelpMessagesFileImpl | 0 | n/a (loads the PS Executive's help texts) |
| PSExecInitImpl | 14 | n/a (starts the PS Executive in GlobalView, checks product factoring (software option licensing, out of scope), announces the service) |
| PSExecInitializeImpl | 6 | n/a (registers and runs the Print Service's initialization procedures in GlobalView) |
| PSExecLockImpl | 8 | read (a shared lock for ordinary PS Executive commands and an exclusive one for service-wide ones; a command that cannot take it says "Print Service is busy, please execute this command later." (text 97); Drongo's commands are single database changes and need no lock) |
| PSExecMessagesFileImpl | 5 | n/a (loads the PS Executive's message domains (PSExecutive.3.3hS, PSExecutiveHelp)) |
| PSExecMsgUtilitiesImpl | 6 | n/a (expands PS Executive messages with their arguments (<1>, <2>)) |
| PSExecStatusImpl | 17 | read (predicates that say when each PS Executive command is offered (system administrator, service started or stopped, printing or spooling started or stopped); SDS's command set differs from Services 10's, which Drongo keeps with its own started/always rule) |
| PSExecSvcProfileImpl | 14 | read (Show/Change Service Profile (texts 6, 18, 240, 245, 246, 256: description, start after running); SDS's own commands; Drongo keeps Services 10's) |
| PSExecSwapSpaceMonitorImpl | 0 | n/a (watches UNIX swap space and stops the service when it runs short (texts 196, 197); no equivalent in Drongo) |
| PSExecTestPatternImpl | 10 | checked (Print Test Pattern: no patterns gives text 280, a medium asked when the printer has more than one, 1 to 100 copies (Drongo had 1 to 99; now 100, test a_test_pattern_prints_up_to_a_hundred_copies), a pattern that is not an Interpress file (type 4361) is refused (text 281)) |
| PSStatusWatcherImpl | 9 | read (shows the print core's job and service status changes in the Executive's message area (texts from StatusHandler); Drongo logs its own status changes as Services 10 did) |
| PSSvcDefsImpl | 17 | n/a (Clearinghouse name and network address helpers for the PS Executive (enumerate, compare, pattern, format), the same work as Drongo's own CH client) |
| PSSvcProfileImpl | 15 | n/a (reads and writes the service profile file (name, description, key, start after running); Drongo keeps these in its prefix) |
| PSSvcUtilitiesImpl | 31 | n/a (the PS Executive's input and output helpers (GetChoice, GetInteger, GetYesNo, PutMessage, log messages) over GlobalView's Executive; Drongo's terminal session does this) |
| SEUIApplicationFolderImpl | 0 | n/a (the Print Service's GlobalView application folder hook) |
| StatusHandlerMessagesFileImpl | 0 | n/a (loads the "Local Status Window" messages (StatusHandler.3.2g) of GlobalView's local printing status window) |
| StatusHandlerMsgUtilityImpl | 0 | read (composes the local printing status window's service and job messages (StatusHandler.3.2g: printer needs attention, toner, jams, job requeued or aborted); GlobalView local printing, not the network Print Service; Drongo's status texts follow the Services 10 booklet) |
| StatusQueueImpl | 21 | n/a (a ring queue of status records between the print core and the status window (enqueue, wait for space, consume); GlobalView internals) |

## SE Core (0/31)

| Module | Procedures | Status |
|---|---|---|
| CoreMessageFileImpl | 3 | n/a (loads the external core messages file) |
| LogWatch1ClientImpl | 4 | read (CharsCallBack client of program 32) |
| LogWatch1Description | 15 | read (program 32 v1 descriptions (the layouts of p32.v1, which src/xns/logwatch.rs serves)) |
| LogWindowImpl | 30 | n/a (GlobalView log window) |
| NSClientTableImpl | 48 | read (commands per client and their order; Drongo's help order follows Services 11.2) |
| NSDeviceDescription | 60 | read (program 1420 argument and result descriptions (form items)) |
| NSDeviceImpl | 14 | read (form device interface behind program 1420) |
| NSDeviceObjectImpl | 55 | read (form device objects and the TTY simulator) |
| NSDeviceServerStubImpl | 17 | read (Courier program 1420 v1-2 (NSDevice) procedures 0-10, 12; not served (only SDS setty and the GV window call it)) |
| NSDeviceTableImpl | 27 | read (device table (client id, address, start time, user)) |
| NSExecImpl | 31 | read (client table, identities, logon state (GlobalView side of the Executive)) |
| NSProfileImpl | 3 | n/a (profile file open/close/delete) |
| NSUtilityImpl | 32 | n/a (item, string and name allocation and copying for forms) |
| NSVerbsMsgFileImpl | 3 | n/a (loads the external verbs messages file) |
| SCDataImpl | 7 | read (genesis flag file and network number (Drongo: Server Name set)) |
| SCImpl | 61 | read (SDS server commands and Server.profile (RemoteExecs 1-8 default 6, Timeout 30, LogSize 1000-32000); Drongo follows Services 11.2) |
| SCMessageFileImpl | 3 | n/a (loads the external SC messages file) |
| SESharedKeysImpl | 0 | n/a (shared keys holder (no procedures)) |
| SelfRegImpl | 22 | read (self-registered properties: 4, 10066, 8, own property with description) |
| SendMsg2DescImpl | 4 | read (program 2552 descriptions) |
| SendMsgClient2Impl | 14 | read (client of program 2552 (SDS plumbing; nothing to answer)) |
| SendMsgClientImpl | 14 | read (client of program 1421 (SDS plumbing; nothing to answer)) |
| SendMsgDescImpl | 4 | read (program 1421 descriptions) |
| ServerCharWatchImpl | 24 | read (activity characters for LogWatch kind 1 (Drongo writes none)) |
| ServerLogImpl | 40 | read (log file format, logging on/off, observers and start pages (LogWatch)) |
| StartTimeoutCacheImpl | 0 | n/a (SendMsg connection cache timer) |
| SvsLogWatch1Description | 0 | n/a (SvsLogWatch1 descriptions (no procedures)) |
| SvsLogWatch1Impl | 8 | read (GlobalView side of LogWatch (see LogWatch)) |
| SvsLogWatch1ServerImpl | 9 | read (internal SvsLogWatch1 dispatcher behind p32.v1 (see LogWatch)) |
| TextIOImpl | 33 | read (form-item prompts drawn by a device (setty or a window); Drongo's terminal follows Services 11.2 NSExec) |
| XStringUtilityImpl | 2 | n/a (character-set scan and string compare) |

## Time Service (1/4)

| Module | Procedures | Status |
|---|---|---|
| TimeServerClockImpl | 41 | read (tolerance from ErrorInternal; surveyor not served (Drongo uses the host clock)) |
| TimeServerImpl | 43 | checked (response fields and order; wedged before 1968; packet types (SDS 14 GVDS)) |
| TimeServerLogDummy | 7 | n/a (seven empty logging procedures) |
| TimeServerMessagesImpl | 3 | read (admin texts 0-16; the start-up LTP survey (CheckLTPData) not done) |

## Time Service Adjust Time Tool (0/2)

| Module | Procedures | Status |
|---|---|---|
| AdjustTimeToolImpl | 16 | read (GlobalView tool slewing the host clock (adjtime, at most 1800 s, administrators only); Drongo never sets the host clock) |
| AdjustTimeToolMsgFileImpl | 0 | n/a (loads the tool's external messages file) |
