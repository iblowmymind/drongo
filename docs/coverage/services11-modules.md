# Services 11.2 modules

Every module of the Services 11.2 configurations (697 modules), by service: the configuration it is bound in, its entry count, the Drongo code that answers for it, and how far it has been compared. Written by `tools/coverage-inventory.py` from `mesatools info`; statuses come from `docs/coverage/status.tsv`.

Status: **open** (not yet read), **read** (disassembly read, behaviour noted in COVERAGE.md), **checked** (Drongo matches it, with a test), **n/a** (hardware or Pilot internals Drongo has no need of).

## Authentication (4/4)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AuthRemoteProgramImpl | DistSvcConfig/AuthServer | 19 | src/xns/authentication.rs | checked (internal to Courier CallProblem (GenerateCallError)) |
| AuthServerOpsImpl | DistSvcConfig/AuthServer | 35 | src/xns/authentication.rs | checked (CheckSimpleCredentials FALSE for a wrong password, simpleKeyDoesNotExist [initiator] for no key; GetStrongCredentials errors; credentials lifetime 86400 s) |
| KeyStoreImpl | DistSvcConfig/AuthServer | 28 | src/xns/authentication.rs | checked (key procedures' CallErrors (SDS 14 GVDS RaiseCallError)) |
| SharedKeysKeysImpl | DistSvcConfig/AuthServer | 1 | src/xns/authentication.rs | n/a (shared keys holder) |

## Boot (0/5)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| FloppyImplPrivate | ServicesBaseConfig/FloppyImpl | 24 | src/floppy.rs | read (Pilot floppy driver internals (channel, space, bad pages); Drongo reads images only, with the same sector-nine (0xC30C) and file-list (0xB2CB) seals) |
| FloppyImplPublicA | ServicesBaseConfig/FloppyImpl | 42 | src/floppy.rs | read (Pilot Floppy interface (open, files, leaders, version 0x32CB records); Drongo reads files from an image, never writes or formats) |
| FloppyImplPublicB | ServicesBaseConfig/FloppyImpl | 9 | src/floppy.rs | read (Pilot Floppy file read/write paths; Drongo only reads) |
| FloppyImplPublicC | ServicesBaseConfig/FloppyImpl | 16 | src/floppy.rs | read (Pilot Floppy volume operations (format, marker pages 0xCCF3); not built, images are read-only) |
| FloppyImplPublicD | ServicesBaseConfig/FloppyImpl | 9 | src/floppy.rs | read (Pilot Floppy file list maintenance; not built, images are read-only) |

## Clearinghouse (38/71)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| CHADC | DistSvcConfig/CHServer | 33 | src/chs, src/xns/clearinghouse.rs | checked (update order: arguments and lookups before rights; illegal properties (this commit)) |
| CHAdminAImpl | DistSvcConfig/CHServer | 69 | src/chs, src/xns/clearinghouse.rs | read (cold start, expunge, add/remove domain and organization to service, start/stop/suspend; glue and replicas not kept by Drongo) |
| CHAdminBImpl | DistSvcConfig/CHServer | 20 | src/chs, src/xns/clearinghouse.rs | read (locked add of organizations and domains, sibling-domain copy and local destroy; Drongo: `add_keeper` and `stop_keeping` in chs/system.rs) |
| CHAdminDataImpl | DistSvcConfig/CHServer | 10 | src/chs, src/xns/clearinghouse.rs | n/a (server name and expunging flag kept in the CH profile; Drongo keeps its own configuration) |
| CHAntiEntropyImpl | DistSvcConfig/CHServer | 51 | src/chs, src/xns/clearinghouse.rs | n/a (replica reconciliation (checksums, global timestamps); Drongo keeps one replica per domain by design) |
| CHConvertSupport1 | DistSvcConfig/RestartAndOrConvertDB | 14 | src/chs (SQLite) | n/a (converts an older Clearinghouse database (object store versions 32095-32097) entry by entry at restart; Drongo keeps SQLite and reads old property numbers on the wire instead) |
| CHConvertSupport2 | DistSvcConfig/RestartAndOrConvertDB | 25 | src/chs (SQLite) | n/a (the conversion's store side (CHDBImpl, object directory); see CHConvertSupport1) |
| CHDBImpl | DistSvcConfig/CHServer | 41 | src/chs, src/xns/clearinghouse.rs | n/a (in-memory index of the object store (name hashes, keys, entry cache, domain and organization tables); Drongo uses SQLite) |
| CHDBRestart | DistSvcConfig/RestartAndOrConvertDB | 10 | src/chs (SQLite) | n/a (database restart: version check (no downgrade), scavenging dead, duplicate and invalid objects) |
| CHDomainAccessImpl | DistSvcConfig/CHServer | 26 | src/chs, src/xns/clearinghouse.rs | read (lookup/enumerate/update/insert with retries; GetReturnCode not-found codes as Drongo for local domains; WrongServer with the servers to ask for a domain another server keeps) |
| CHEntryConvertImpl | DistSvcConfig/RestartAndOrConvertDB | 18 | src/chs (SQLite) | checked (old property numbers for ListObjects and RetrieveItem; old value layouts rebuilt (27/28/54 passed as new)) |
| CHIntentionImpl | DistSvcConfig/CHServer | 31 | src/chs, src/xns/clearinghouse.rs | n/a (intention log for crash recovery of updates and server state; Drongo relies on SQLite transactions) |
| CHIsMemberClosureImpl | DistSvcConfig/CHServer | 30 | src/chs, src/xns/clearinghouse.rs | checked (breadth first, no depth limit, wildcard members not looked into; result cache not copied (stale answers)) |
| CHLogImpl | DistSvcConfig/CHServer | 8 | src/chs, src/xns/clearinghouse.rs | n/a (formats Clearinghouse log lines into ServerLog) |
| CHMailer | DistSvcConfig/CHServer | 25 | src/chs, src/xns/clearinghouse.rs | n/a (update propagation by mail between replicas (not built by design)) |
| CHMiscPolicyControls | DistSvcConfig/CHServer | 6 | src/chs, src/xns/clearinghouse.rs | read (registers statistics (uptime, database pages, MUX heap, auth stub cache, future timestamps) in CHPolicy, which Drongo does not have) |
| CHNetMgtCourierImpl | DistSvcConfig/CHServer | 17 | src/chs, src/xns/clearinghouse.rs | read (argument and result layouts of program 142, which Drongo does not serve) |
| CHNetMgtServerImpl | DistSvcConfig/CHServer | 20 | src/chs, src/xns/clearinghouse.rs | read (program 142: CHPolicy remote control; not served (no CHPolicy, no client)) |
| CHObjectHandler | DistSvcConfig/CHServer | 52 | src/chs, src/xns/clearinghouse.rs | read (object layout (timestamps, alive/deleted properties), replica merge, casing choice, checksums, repair; nothing Courier-visible beyond CHReader/CHADC) |
| CHObjectHandlerGroups | DistSvcConfig/CHServer | 48 | src/chs, src/xns/clearinghouse.rs | read (group layout factored by organization and domain, members sorted with case ignored; RetrieveMembers order as Drongo) |
| CHPolicyImpl | DistSvcConfig/CHServer | 51 | src/chs, src/xns/clearinghouse.rs | read (named operations with allowed flags and instance limits; Drongo sets no such limits (COVERAGE)) |
| CHReader | DistSvcConfig/CHServer | 35 | src/chs, src/xns/clearinghouse.rs | checked (access rights (groups, aliases), ListProperties hidden 0-2, 20101 withheld; IsMember closure open) |
| CHSAnnouncer | CHSAnnouncer | 1 | src/server.rs | n/a (one procedure that calls CHSControl to announce the Clearinghouse Service to the Services Executive (Drongo: catalog)) |
| CHSMessagesBImpl | DistSvcConfig/CHServer | 6 | src/chs, src/xns/clearinghouse.rs | read (Clearinghouse Service message keys to ClearinghouseService.messages numbers (keys 0-39 from 0x1dd); texts used by Drongo's CHS context) |
| CHServerDispatcher | DistSvcConfig/CHServer | 27 | src/chs, src/xns/clearinghouse.rs | checked (procedure dispatch; internal codes = Courier problem numbers (SDS 14 GVDS)) |
| CHServerPacketExchanger | DistSvcConfig/CHServer | 9 | src/chs, src/xns/clearinghouse.rs | read (expedited calls: procedure 0 always, others only if CHProtocol marks them (table in the GVX base, not read), else CallError useCourier; open) |
| CHTimeImpl | DistSvcConfig/CHServer | 16 | src/chs, src/xns/clearinghouse.rs | n/a (update timestamps [GMT, host, sequence] for replication, zombie discard; Drongo: the stamps of chs/system.rs, a time and a host, and deletions are kept) |
| ChSvcAddOrChangeCIU | DistSvcConfig/CHExtInterface | 9 | src/exec/chs.rs | read (CHS context Add and Change Communication Interface Unit (registered in ChSvcTop beside Add User); Drongo registers CIUs from the ECS context only; CHS commands not built) |
| ChSvcAddOrChangeIBM3270Host | DistSvcConfig/CHExtInterface | 14 | src/exec/chs.rs | read (CHS context Add and Change IBM 3270 Host (Add another Emulated 3276 Controller, text 370); Drongo has these in the ECS context only; CHS commands not built) |
| ChSvcAddOrChangeMisc | DistSvcConfig/CHExtInterface | 13 | src/exec/chs.rs | read (Add Alias/Service/Workstation/Server, Change Workstation, Change Password (UserOk compares the name with the server's own)) |
| ChSvcAddOrChangeRS232CPort | DistSvcConfig/CHExtInterface | 34 | src/exec/chs.rs | read (CHS context Add and Change RS232C Port (CIU port name text 343, line speed warnings 357, 364); Drongo has these in the ECS context only; CHS commands not built) |
| ChSvcAddOrChangeUser | DistSvcConfig/CHExtInterface | 14 | src/exec/chs.rs | read (Add/Change User; lastNameIndex where the last word starts, as Drongo) |
| ChSvcAuthGlossImpl | DistSvcConfig/CHExtInterface | 4 | src/exec/chs.rs | read (Executive text for Authentication call and authentication problems) |
| ChSvcAuthMessagesImpl | DistSvcConfig/CHExtInterface | 5 | src/exec/chs.rs | read (loads ClearinghouseService.messages (domain "ClearinghouseService") and maps Authentication problems to texts 1-29 (Drongo's CHS problem texts)) |
| ChSvcBackup | DistSvcConfig/CHExtInterface | 26 | src/exec/chs.rs | read (Backup and Restore to a file service, two versions kept, as Drongo) |
| ChSvcDatabase | DistSvcConfig/CHExtInterface | 13 | src/exec/chs.rs | checked (Add Domain: creator administers the new organization and domain; organization password deliberately not implemented (owner)) |
| ChSvcDelete | DistSvcConfig/CHExtInterface | 5 | src/exec/chs.rs | read (Delete Alias, Delete (object)) |
| ChSvcGroups | DistSvcConfig/CHExtInterface | 26 | src/exec/chs.rs | read (groups, moderators (SDS 14 only), group/domain/organization access; revoking the server's own name refused, last-administrator warning (not built)) |
| ChSvcList | DistSvcConfig/CHExtInterface | 17 | src/exec/chs.rs | read (List Aliases, Domains, Organizations, Objects, Services, Hosts) |
| ChSvcMessagesAImpl | DistSvcConfig/CHExtInterface | 7 | src/exec/chs.rs | read (CHS Executive message keys to texts (e.g. 134 -> 96 name characters, 186-202 the object type nouns 147-167)) |
| ChSvcMessagesCImpl | DistSvcConfig/CHExtInterface | 5 | src/exec/chs.rs | read (CHS Executive message key tables (continued)) |
| ChSvcMisc | DistSvcConfig/CHExtInterface | 11 | src/exec/chs.rs | read (Change/Show Default, Show Status (database status report)) |
| ChSvcQueries | DistSvcConfig/CHExtInterface | 13 | src/exec/chs.rs | checked (name prompts: controls, [ ] < > # , ; refused, * only in a pattern's first part, : refused in a first or last name; text 96 and the question again (test a_name_with_a_refused_character_is_asked_for_again)) |
| ChSvcShow | DistSvcConfig/CHExtInterface | 19 | src/exec/chs.rs | read (Show Server, Service, Workstation, Network Host, User (10003 and 31), Domain, Organization, Size) |
| ChSvcShowHostsAndPorts | DistSvcConfig/CHExtInterface | 14 | src/exec/chs.rs | read (Show Host and Show RS232C Port (SDS 14 only)) |
| ChSvcTop | DistSvcConfig/CHExtInterface | 106 | src/exec/chs.rs | read (command registration, start/stop, service profile, expunge; SDS 14 extra commands listed in COVERAGE) |
| ChSvcUtilities | DistSvcConfig/CHExtInterface | 58 | src/exec/chs.rs | read (name checks for Add (spaces, printable characters, forbidden characters), "already registered" type naming) |
| ClearinghouseSDF | ClearinghouseSDF | 2 | src/catalog.rs | read (service description: "Clearinghouse Service", configurations MailStubConfig, DistSvcConfig, CHSAnnouncer, CommSvcComSoft, SMStub, ESRConfig, messages ClearinghouseService.messages and EventRecipients.database (Drongo: catalog, esr)) |
| Compactor | DistSvcConfig/Objects | 19 | src/chs (SQLite) | n/a (heap compactor of the object store) |
| FileCommon | DistSvcConfig/VMConfig | 3 | src/chs (SQLite) | n/a (file helpers) |
| HeapStringImpl | DistSvcConfig/SupportUtilities | 14 | src/chs | n/a (strings kept in the virtual-memory heap) |
| MCHBitmapImpl | DistSvcConfig/SupportUtilities | 7 | src/chs | n/a (volume page bitmap) |
| NSFileSystem | DistSvcConfig/VMConfig | 29 | src/chs (SQLite) | n/a (Mail Service file system on UNIX files) |
| ObjectDirImpl | DistSvcConfig/Objects | 21 | src/chs (SQLite) | n/a (heap object directory) |
| OldCHEntriesImpl | DistSvcConfig/CHServer | 22 | src/chs, src/xns/clearinghouse.rs | checked (UserDescribe and service layouts used by RetrieveItem; RS232C/CIU/IBM host layouts open) |
| PatternsImpl | DistSvcConfig/SupportUtilities | 8 | src/chs | read (* matching with case folded by XChar; a * run never ends between a floating diacritic (set 0 codes 301B-317B, set 53B 300B-337B) and its letter; Drongo matches decoded characters (same results for plain ASCII)) |
| Reader | DistSvcConfig/Objects | 10 | src/chs (SQLite) | n/a (heap reader) |
| ReaderAlloc | DistSvcConfig/Objects | 15 | src/chs (SQLite) | n/a (heap reader allocation) |
| StableStorageImpl | DistSvcConfig/Objects | 25 | src/chs (SQLite) | n/a (stable storage) |
| StableStorageRestart | DistSvcConfig/Objects | 12 | src/chs (SQLite) | n/a (stable storage restart) |
| StubStarter | DistSvcConfig/CHServer | 1 | src/chs, src/xns/clearinghouse.rs | n/a (starts the Clearinghouse stub (no procedures)) |
| VMCacheMgr | DistSvcConfig/VMConfig | 23 | src/chs (SQLite) | n/a (virtual memory cache) |
| VMCacheOps | DistSvcConfig/VMConfig | 21 | src/chs (SQLite) | n/a (virtual memory cache) |
| VMControl | DistSvcConfig/VMConfig | 3 | src/chs (SQLite) | n/a (virtual memory for the heap files) |
| VMFile | DistSvcConfig/VMConfig | 24 | src/chs (SQLite) | n/a (virtual memory files) |
| VMIO | DistSvcConfig/VMConfig | 13 | src/chs (SQLite) | n/a (virtual-memory file page input and output) |
| VMPageMgr | DistSvcConfig/VMConfig | 6 | src/chs (SQLite) | n/a (virtual memory pages) |
| VMPageOps | DistSvcConfig/VMConfig | 9 | src/chs (SQLite) | n/a (virtual memory pages) |
| Writer | DistSvcConfig/Objects | 29 | src/chs (SQLite) | n/a (heap writer) |
| XNameImpl | DistSvcConfig/CHServer | 11 | src/chs, src/xns/clearinghouse.rs | read (three-part names: make, copy (parts at most 20, 20 and 40, as chs::MAX_*), compare part by part, free) |
| XPatternsImpl | DistSvcConfig/CHServer | 5 | src/chs, src/xns/clearinghouse.rs | read (wildcard matching of strings and names (Drongo: chs patterns)) |

## Clients (19/58)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| ActivateStubsImpl | ServicesBaseConfig/NSStubsConfig | 2 | src/xns/client.rs | n/a (activates the client stubs at boot) |
| AttributeConvertImpl | ServicesBaseConfig/Filing5Stub | 12 | src/xns/client/filing.rs | read (attribute conversion between the Filing versions the server answers; Drongo converts Filing 4 attributes (convert_attributes_4to5, as SDS)) |
| AttributeConvertImpl8 | ServicesBaseConfig/Filing5Stub | 16 | src/xns/client/filing.rs | read (Filing 4 attribute conversion) |
| AuthInitiatorImpl | ServicesBaseConfig/AuthStub | 13 | src/xns/client.rs | read (client credentials: simple from a password hash, strong by asking the Authentication Service; Drongo's client sends simple credentials only) |
| AuthInitiatorInternalImpl | ServicesBaseConfig/AuthStub | 29 | src/xns/client.rs | read (strong credentials and verifiers for outgoing calls (conversation keys, timestamps); Drongo's client makes none) |
| AuthInternalImpl | ServicesBaseConfig/AuthStub | 35 | src/xns/client.rs | read (lifetime global 86400 s) |
| AuthProtocolImpl | ServicesBaseConfig/AuthStub | 29 | src/xns/client.rs | read (Authentication program 14 client calls (GetStrongCredentials, CheckSimpleCredentials); Drongo checks credentials in-process) |
| AuthProxyImpl | ServicesBaseConfig/AuthStub | 2 | src/xns/client.rs | n/a (proxy hookup for local Authentication) |
| AuthRecipientImpl | ServicesBaseConfig/AuthStub | 16 | src/xns/client.rs | checked (verifier window 600 s, invalid ahead or past two days, expired behind) |
| AuthServerCacheImpl | ServicesBaseConfig/AuthStub | 12 | src/xns/client.rs | n/a (cache of Authentication Service addresses; Drongo's Authentication is in-process) |
| AuthStubOpsImpl | ServicesBaseConfig/AuthStub | 22 | src/xns/client.rs | read (credential checks for servers: simple through the Authentication Service, strong verifiers by decryption and timestamp; Drongo checks them in-process (xns/authentication tests)) |
| AuthTalkToServerImpl | ServicesBaseConfig/AuthStub | 26 | src/xns/client.rs | n/a (locating and calling an Authentication Service (expedited Courier); in-process in Drongo) |
| AuthUtilitiesImpl | ServicesBaseConfig/AuthStub | 19 | src/xns/client.rs | read (server-side checks of call credentials (used by the Filing server's Logon); Drongo checks simple and strong credentials as SDS's Filing server does) |
| CHClientUtilities | ServicesBaseConfig/CHStub | 9 | src/xns/client/clearinghouse.rs | read (Clearinghouse client helpers (name defaults, credentials); Drongo's client (xns/client/clearinghouse) does without) |
| CHCommonLookupsImpl | ServicesBaseConfig/CHStub | 6 | src/xns/client/clearinghouse.rs | read (lookups of a service's address list and mailboxes; Drongo's locate reads its own Clearinghouse first, then others) |
| CHEntriesImpl | ServicesBaseConfig/CHStub | 9 | src/xns/client/clearinghouse.rs | checked (Clearinghouse entry layouts (CHEntries items: host data, controllers, ports, address list); the ECS host data layout matches (the_later_families_hosts_are_registered_with_their_type_and_property_60_but_not_verified)) |
| CHMUXer | ServicesBaseConfig/CHStub | 25 | src/xns/client/clearinghouse.rs | read (runs Clearinghouse client calls to several Clearinghouses at once; Drongo asks them in turn) |
| CHNameToAddrMapper | ServicesBaseConfig/CHStub | 53 | src/xns/client/clearinghouse.rs | read (finds the Clearinghouse serving a domain by expedited RetrieveAddresses, wider each round (Router hop counts), sorted by CHSorter; Drongo broadcasts on its own network only) |
| CHSorter | ServicesBaseConfig/CHStub | 31 | src/xns/client/clearinghouse.rs | read (orders Clearinghouse addresses by distance; Drongo takes them in the order they answer) |
| CHStatsHot | ServicesBaseConfig/CHStub | 4 | src/xns/client/clearinghouse.rs | n/a (client statistics counters) |
| CHStreamer | ServicesBaseConfig/CHStub | 18 | src/xns/client/clearinghouse.rs | n/a (stream plumbing for list results) |
| CHStubImpl2 | ServicesBaseConfig/CHStub | 40 | src/xns/client/clearinghouse.rs | read (Clearinghouse client stub (program 2 calls and their errors); Drongo's client calls RetrieveItem, list and add procedures (xns/client tests)) |
| CredsCacheServerImpl | ServicesBaseConfig/CredentialsCache | 17 | src/xns/client.rs | n/a (credentials cache shared by local services) |
| CredsCacheStubImpl | ServicesBaseConfig/AuthStub | 11 | src/xns/client.rs | n/a (credentials cache client) |
| DESAux | ServicesBaseConfig/AuthStub | 8 | src/xns/client.rs | n/a (DES key schedule helpers) |
| DESSoft | ServicesBaseConfig/AuthStub | 11 | src/xns/client.rs | read (software DES used for strong credentials; Drongo's own DES does the same encryption (strong credentials tests in xns/authentication)) |
| DistributedSessionImpl | ServicesBaseConfig/NSFilingDistributedConfig | 44 | src/xns/client/filing.rs | read (client sessions to remote File Services (probe after 540 s idle with files open; GlobalView sources); Drongo's client holds a session only for one operation) |
| HandleManagerImpl | ServicesBaseConfig/NSFilingCommonConfig | 14 | src/xns/client/filing.rs | n/a (client and server handle tables (Drongo keeps handles per session)) |
| LKAMImpl | ServicesBaseConfig/CredentialsCache | 31 | src/xns/client.rs | n/a (keyed access method (name hash, key pages)) |
| MacroOpsImpl | ServicesBaseConfig/NSFilingCommonConfig | 18 | src/xns/client/filing.rs | n/a (compound NSFile operations for local callers (Executive)) |
| NSAddrImpl | ServicesBaseConfig/CHStub | 12 | src/xns/client/clearinghouse.rs | n/a (network address formatting helpers) |
| NSFileCourierClientImpl | ServicesBaseConfig/NSFilingRemoteConfig | 65 | src/xns/client/filing.rs | read (Filing client (the same module as GlobalView 2.3's NSFileCourierClientImpl, read from its sources: COVERAGE File Service); Drongo's client (xns/client/filing) logs on with simple credentials, Filing 5 or 4) |
| NSFileCourierClientImpl8 | ServicesBaseConfig/Filing5Stub | 45 | src/xns/client/filing.rs | read (Filing 4 client side for an older server (fallback order not traced); Drongo's client tries Filing 5, then 4) |
| NSFileCourierServerImpl | ServicesBaseConfig/NSFilingRemoteConfig | 25 | src/xns/client/filing.rs | read (Filing (program 10) server dispatch, procedures 0-23, and the version table the older dispatchers register in (entry 13 takes versions below 5); Drongo's Filing 4/5 checked against SDS p10.v4/p10.v5) |
| NSFileCourierServerImpl5 | ServicesBaseConfig/Filing5Stub | 17 | src/xns/client/filing.rs | read (older Filing dispatcher (22 procedures, 0-21), registered for versions 2 and 3 (inferred from its main body's constants); Drongo serves Filing 4-6 and answers 2 and 3 NoSuchVersion: not built) |
| NSFileCourierServerImpl8 | ServicesBaseConfig/Filing5Stub | 16 | src/xns/client/filing.rs | read (Filing dispatcher registered for version 4; Drongo's Filing 4 follows SDS p10.v4) |
| NSFileCourierUtilityAImpl | ServicesBaseConfig/NSFilingRemoteConfig | 45 | src/xns/client/filing.rs | read (Filing argument/result descriptions and error raising for the server and client; Drongo's marshalling is checked against SDS (xns/filing tests)) |
| NSFileCourierUtilityAImpl5 | ServicesBaseConfig/Filing5Stub | 56 | src/xns/client/filing.rs | read (Filing 2/3 argument/result descriptions (Drongo serves neither)) |
| NSFileCourierUtilityAImpl8 | ServicesBaseConfig/Filing5Stub | 47 | src/xns/client/filing.rs | read (Filing 4 argument/result descriptions; Drongo's Filing 4 marshalling follows SDS p10.v4) |
| NSFileCourierUtilityBImpl | ServicesBaseConfig/NSFilingRemoteConfig | 61 | src/xns/client/filing.rs | read (Filing attribute and bulk data helpers for the server and client) |
| NSFileCourierUtilityBImpl5 | ServicesBaseConfig/Filing5Stub | 100 | src/xns/client/filing.rs | read (Filing 2/3 attribute helpers (Drongo serves neither)) |
| NSFileCourierUtilityBImpl8 | ServicesBaseConfig/Filing5Stub | 50 | src/xns/client/filing.rs | read (Filing 4 attribute helpers) |
| NSFileDistImpl | ServicesBaseConfig/NSFilingDistributedConfig | 76 | src/xns/client/filing.rs | read (client-side NSFile over Courier (GlobalView sources); Drongo's client calls Filing directly) |
| NSFileNameImpl | ServicesBaseConfig/NSFilingCommonConfig | 11 | src/xns/client/filing.rs | n/a (NSFile path name parsing for local callers; Drongo parses Filing pathnames in xns/filing) |
| NSFileSecondariesImpl | ServicesBaseConfig/NSFilingRemoteConfig | 9 | src/xns/client/filing.rs | n/a (secondary-file (copies) bookkeeping inside the NS file system) |
| NSFileStreamImpl | ServicesBaseConfig/NSFilingConfig | 32 | src/xns/client/filing.rs | n/a (NSFile stream plumbing (Mesa streams)) |
| NSFilingControlAImpl | ServicesBaseConfig/NSFilingCommonConfig | 39 | src/xns/client/filing.rs | read (starts the Filing server and exports program 10; session handling) |
| NSFilingControlBImpl | ServicesBaseConfig/NSFilingCommonConfig | 24 | src/xns/client/filing.rs | read (Filing session table and timeouts (sessions end after inactivity; Drongo 3000 s, as SDS)) |
| NSSegmentDistImpl | ServicesBaseConfig/NSFilingDistributedConfig | 35 | src/xns/client/filing.rs | read (client-side segment (bulk data) transfers; Drongo's client sends immediate bulk data) |
| RemoteRandomAccessDistImpl | ServicesBaseConfig/NSFilingDistributedConfig | 13 | src/xns/client/filing.rs | read (client-side byte-range access (RetrieveBytes/ReplaceBytes); Drongo's client does not use it) |
| RemoteRandomAccessImpl | ServicesBaseConfig/NSFilingConfig | 31 | src/xns/client/filing.rs | read (byte-range access over NSFile; served as RetrieveBytes/ReplaceBytes (xns/filing tests)) |
| SerializedFile4Impl | ServicesBaseConfig/Filing5Stub | 12 | src/xns/client/filing.rs | read (serialized-file reading/writing for an older format; Drongo reads and writes serialized-file versions 2 and 3 (xns/filing serial tests)) |
| SerializedFile5Impl | ServicesBaseConfig/Filing5Stub | 14 | src/xns/client/filing.rs | read (serialized-file format, as above) |
| SerializedFile8Impl | ServicesBaseConfig/Filing5Stub | 18 | src/xns/client/filing.rs | read (serialized-file format, as above) |
| SharedKeysNamesImpl | ServicesBaseConfig/AuthStub | 1 | src/xns/client.rs | n/a (names of shared keys (one entry)) |
| StubImpl | ServicesBaseConfig/CHStub | 33 | src/xns/client/clearinghouse.rs | read (Clearinghouse client stub core (retries on another Clearinghouse, WrongServer hints); Drongo's client asks the next Clearinghouse found) |
| TimerTomP | ServicesBaseConfig/TomStub | 3 | src/xns/client.rs | read (the one TomP object, "Timer") |
| TomPImpl | ServicesBaseConfig/TomStub | 43 | src/xns/client.rs | read (program 35 decoded; not served (no client)) |

## ESR (5/7)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| ESRImpl | ESRConfig | 45 | none yet | checked (recipient store limits and keys (src/esr.rs tests)) |
| ESRRegisterClient | ESRConfig | 14 | none yet | checked (Server Monitor registers with 139 (exec/sms.rs tests)) |
| ESRRegisterServer | ESRConfig | 20 | none yet | checked (program 139 v0 (src/xns/esr.rs tests)) |
| ESRRegisterSupport | ESRConfig | 13 | none yet | checked (program 139 descriptions) |
| ESRStableDataImpl | ESRConfig | 5 | none yet | read (EventRecipients.database; Drongo keeps esr/config.db) |
| ESRTransmitClient | ESRConfig | 11 | none yet | read (Drongo sends no 140 reports yet (IRS payload meanings unsettled)) |
| ESRTransmitServer | ESRConfig | 13 | none yet | checked (program 140 v0 Notify) |

## Executive (30/38)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| InterimToStandardKanjiMap | ServicesBaseConfig/NSStringConvertConfig | 0 | src/exec | n/a (Kanji code table for XC82/interim string conversion (Japanese character sets)) |
| InterimToXC82Impl | ServicesBaseConfig/NSStringConvertConfig | 2 | src/exec | n/a (character set conversion (interim to XC82); Drongo keeps XStrings as they come) |
| NSExecAImpl | ServicesBaseConfig/NSExecConfig | 76 | src/exec | read (texts only (table NSExecAImpl: server name, network number, restart reasons, interrupt points, Register Server); procedures not traced) |
| NSExecBImpl | ServicesBaseConfig/NSExecConfig | 36 | src/exec | checked (key loop, help listing, flash, SPACE completion (9ef9afe)) |
| NSExecCImpl | ServicesBaseConfig/NSExecConfig | 52 | src/exec | read (Logon, Logoff, Enable, Disable: texts and order as Drongo ("<1>:<2>:<3> logged off", "You are not a domain administrator for <1>:<2>"); "Cannot determine if..." when the CH is unreachable (Drongo's CH is local)) |
| NSExecClientImpl | ServicesBaseConfig/NSExecConfig | 2 | src/exec | n/a (Executive internals: session client hook) |
| NSExecDImpl | ServicesBaseConfig/NSExecConfig | 65 | src/exec | checked (Stop Service (Y offered; N means not at once, still stops), Expunge Service ("<acr>: Confirm", Y offered); Activate, Deactivate, Run and Start texts as Drongo; Run's "Normal startup?" for some services not built) |
| NSExecEImpl | ServicesBaseConfig/NSExecConfig | 42 | src/exec | checked (Install Service: refused in four lines once services have run, "Installing <1>..." "done", "<1>: Activate?" Y offered; floppy prompts n/a) |
| NSExecFImpl | ServicesBaseConfig/NSExecConfig | 9 | src/exec | n/a (Executive internals: command table registration) |
| NSExecMessagesAImpl | ServicesBaseConfig/NSExecConfig | 5 | src/exec | read (message tables SCS File Mgmt, ServerCmdsImpl, UserProfile Editor decoded and compared (COVERAGE: Message texts)) |
| NSExecMessagesBImpl | ServicesBaseConfig/NSExecConfig | 5 | src/exec | read (message tables NSExecAImpl, NSExecCommon decoded and compared) |
| NSExecZImpl | ServicesBaseConfig/NSExecConfig | 24 | src/exec | n/a (Executive internals: output helpers (a line with CR)) |
| NSFileSupportAImpl | ServicesBaseConfig/NSExecConfig | 26 | src/exec | checked (Scavenge: Select Volume, Normal scavenge? (Y), options lines, Confirm (Y)) |
| NSFileSupportBImpl | ServicesBaseConfig/NSExecConfig | 25 | src/exec | checked (Show Scavenger Log: Select Scavenger Log, End of log.) |
| NSNameImpl | ServicesBaseConfig/NSStringConfig | 27 | src/exec | n/a (name parsing library (40/20/20 limits as Drongo, from GlobalView NSName)) |
| NSRemoteExecImpl | ServicesBaseConfig/NSRemoteExecConfig | 6 | src/exec, src/xns/gap.rs | read (remote Executive over a GAP stream: checks the limit of remote Executives ("Maximum allowable limit of remote connections exhausted: <1>", as Drongo) and starts a session) |
| NSServiceImpl | ServicesBaseConfig/NSExecConfig | 10 | src/exec | n/a (the list of service descriptors (names, acronyms) the commands choose from) |
| NSStringConvertImpl | ServicesBaseConfig/NSStringConvertConfig | 6 | src/exec | n/a (dispatches the character set conversions) |
| NSStringExtrasImpl | ServicesBaseConfig/NSStringConfig | 2 | src/exec | n/a (string library) |
| NSStringImpl | ServicesBaseConfig/NSStringConfig | 37 | src/exec | n/a (string library) |
| NSTTYAImpl | ServicesBaseConfig/NSTTYConfig | 63 | src/exec/term.rs | n/a (terminal output buffer, columns, characters) |
| NSTTYBImpl | ServicesBaseConfig/NSTTYConfig | 30 | src/exec/term.rs | checked ((More) at a full screen, then a new line (entries 6, 4, 9)) |
| NSTTYCImpl | ServicesBaseConfig/NSTTYConfig | 7 | src/exec/term.rs | n/a (terminal helpers) |
| NSTelnetStreamImpl | ServicesBaseConfig/NSRemoteExecConfig | 20 | src/exec, src/xns/gap.rs | n/a (byte stream for the remote Executive over GAP (Drongo's gap.rs carries it)) |
| NSTranslateImpl | ServicesBaseConfig/NSTTYConfig | 30 | src/exec/term.rs | n/a (terminal type translation tables loaded from files) |
| Phase2ServerNotifier | ServicesBaseConfig/NSExecConfig | 2 | src/exec | n/a (tells NSExecAImpl that startup phase 2 began) |
| SCSCommonImpl | ServicesBaseConfig/NSExecConfig | 7 | src/exec | n/a (formats a message with arguments onto the terminal) |
| SCSFileMgmtImpl | ServicesBaseConfig/NSExecConfig | 77 | src/exec | read (List/Delete/Show/Run Files and remote directory commands: every text in Drongo (src/exec/remote.rs)) |
| SCSFileStreamImpl | ServicesBaseConfig/NSTTYConfig | 24 | src/exec/term.rs | n/a (file stream used by the terminal translation) |
| ScavengerLogMessagesImpl | ServicesBaseConfig/NSExecConfig | 3 | src/exec | read (scavenger log texts: Error 1-38 numbering and words as Drongo's log) |
| ServerCmdsImpl | ServicesBaseConfig/NSExecConfig | 49 | src/exec | checked (Show Logged On User, List Executives, Quit Connection, Copy Volume (tests); List Services and Show Time as Drongo; volume commands are server commands in Services (FS context in Drongo, not moved)) |
| ServicesFormatImpl | ServicesBaseConfig/NSStringConfig | 2 | src/exec | n/a (formats a name for display) |
| StandardToInterimKanjiMap | ServicesBaseConfig/NSStringConvertConfig | 0 | src/exec | n/a (Kanji code table for XC82/interim string conversion (Japanese character sets)) |
| StandardToXC82Impl | ServicesBaseConfig/NSStringConvertConfig | 2 | src/exec | n/a (character set conversion (standard to XC82)) |
| UserProfileNSExecEditorImpl | ServicesBaseConfig/NSExecConfig | 50 | src/exec | read (Show/Change Profile: Section to be shown/changed, Entry to be changed, Values to be removed, No sections defined; Drongo loops the same way) |
| XC82ToInterimImpl | ServicesBaseConfig/NSStringConvertConfig | 2 | src/exec | n/a (character set conversion (XC82 to interim)) |
| XC82ToStandardImpl | ServicesBaseConfig/NSStringConvertConfig | 2 | src/exec | n/a (character set conversion (XC82 to standard)) |
| XFormatSCSImpl | ServicesBaseConfig/NSStringConfig | 4 | src/exec | n/a (format library glue) |

## External Communication (108/127)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AskPortInfoImpl | RS232CCommon/RS232CMisc | 55 | src/ecs.rs | read (the port prompts (data bits, parity, stop bits, speeds 50-19200, duplex, XOn/XOff, DCE/DTE, autodialer types, nrz/nrzi, marks/flags, access group, CIU and board choice); Drongo asks the same texts) |
| AskPortInfoMessagesImpl | RS232CCommon/RS232CMisc | 2 | src/ecs.rs | read (registers CommunicationServicesArea keys 0x22c4 on, each from a table entry, not in file order (0x2353-0x2355 = msg 146/144/145); keys mapped by use) |
| BscBufferImpl | RS232CCommon/GateStreamBSCDriver | 5 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscConvertImpl | RS232CCommon/GateStreamBSCDriver | 3 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscDriverImpl | RS232CCommon/GateStreamBSCDriver | 6 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscDriverObjectImpl | RS232CCommon/GateStreamBSCDriver | 16 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscImpl1 | RS232CCommon/GateStreamBSCDriver | 11 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscImpl2 | RS232CCommon/GateStreamBSCDriver | 2 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscLoggerImpl | RS232CCommon/GateStreamBSCDriver | 4 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscReceiveDriverImpl | RS232CCommon/GateStreamBSCDriver | 27 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscSendDriverImpl | RS232CCommon/GateStreamBSCDriver | 5 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateDriverImpl | RS232CCommon/GateStreamBSCDriver | 31 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateDriverImpl2 | RS232CCommon/GateStreamBSCDriver | 32 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateDriverImpl3 | RS232CCommon/GateStreamBSCDriver | 26 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateDriverImpl4 | RS232CCommon/GateStreamBSCDriver | 35 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateTableImpl1 | RS232CCommon/GateStreamBSCDriver | 10 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateTableImpl2 | RS232CCommon/GateStreamBSCDriver | 8 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscStateTableImpl3 | RS232CCommon/GateStreamBSCDriver | 2 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| BscTimerImpl | RS232CCommon/GateStreamBSCDriver | 6 | src/ecs.rs | n/a (BSC line protocol driver; Drongo has no BSC line) |
| CHKludgeImpl | RS232CCommon/RS232CMisc | 3 | src/ecs.rs | n/a (builds a description string for UpdateCHExtras (helper)) |
| CIUAlohaImpl | CIUMultiRS232CHeads/CIUComm | 37 | n/a (CIU hardware) | n/a (CIU communication (hardware)) |
| CIUAlohaImpl | CIURS232CHeadsDLion/CIUComm | 37 | n/a (RS232C hardware) | n/a (CIU communication (hardware)) |
| CIUBootInternalImpl | RS232CCommon/CIUBootImpl | 16 | src/ecs.rs | n/a (873 CIU boot protocol) |
| CIUBootReadFileImpl | RS232CCommon/CIUBootImpl | 8 | src/ecs.rs | n/a (reads CIU boot images) |
| CIUBootWriteFileImpl | ECServiceConfig | 6 | src/ecs.rs, src/exec/ecs.rs | n/a (writes CIU boot images to NSFile; no 873 hardware) |
| CIUBooterImpl | RS232CCommon/CIUBootImpl | 31 | src/ecs.rs | n/a (boots 873 CIUs over the network; Drongo's CIU ports are TCP lines) |
| CIUConfigureImpl | ECServiceConfig | 16 | src/ecs.rs, src/exec/ecs.rs | n/a (writes the 873 CIU boot configuration files on the volume; Drongo boots no 873 (its CIU ports are TCP lines)) |
| CIUDialupMgrImpl | RS232CCommon/CIUDialupMgr | 4 | src/ecs.rs | n/a (dial-up lines on a CIU (hardware)) |
| CIUHeadImpl | CIUMultiRS232CHeads/CIUHead | 32 | n/a (CIU hardware) | n/a (CIU head (hardware)) |
| CIUHeadImpl | CIURS232CHeadsDLion/CIUHead | 32 | n/a (RS232C hardware) | n/a (CIU head (hardware)) |
| CIUHeadMgrImpl | CIUMultiRS232CHeads/CIUHead | 33 | n/a (CIU hardware) | n/a (CIU head manager (hardware)) |
| CIUHeadMgrImpl | CIURS232CHeadsDLion/CIUHead | 33 | n/a (RS232C hardware) | n/a (CIU head manager (hardware)) |
| CIUNameLookupImpl | CIUMultiRS232CHeads/CIUComm | 12 | n/a (CIU hardware) | n/a (CIU name lookup over the CIU link (hardware)) |
| CIUNameLookupImpl | CIURS232CHeadsDLion/CIUComm | 12 | n/a (RS232C hardware) | n/a (CIU name lookup over the CIU link (hardware)) |
| CIUPacketsImpl | CIUMultiRS232CHeads/CIUComm | 15 | n/a (CIU hardware) | n/a (CIU packets (hardware)) |
| CIUPacketsImpl | CIURS232CHeadsDLion/CIUComm | 15 | n/a (RS232C hardware) | n/a (CIU packets (hardware)) |
| CIUStreamImpl | CIUMultiRS232CHeads/CIUComm | 23 | n/a (CIU hardware) | n/a (CIU streams (hardware)) |
| CIUStreamImpl | CIURS232CHeadsDLion/CIUComm | 23 | n/a (RS232C hardware) | n/a (CIU streams (hardware)) |
| DeletePorts | RS232CCommon/RS232CMisc | 10 | src/ecs.rs | read (Delete RS232C Port / Delete Any RS232C Port: Clearinghouse entry deleted with the port; Drongo says "You MUST manually delete the entry ..." on failure) |
| DialupImpl | RS232CCommon/RS232CIO | 39 | src/ecs.rs | n/a (autodialer control (Racal-Vadic, Ven-Tel, Hayes, RS366); Drongo's lines are TCP) |
| ECSMessagesImpl | ECServiceConfig | 3 | src/ecs.rs, src/exec/ecs.rs | read (keys 2500-2649 = ExternalCommunicationService msg 1-150) |
| ECSOperator | ECServiceConfig | 55 | src/ecs.rs, src/exec/ecs.rs | read (registers the ECS commands; Start/Stop emulation (entries 14, 31-47) and Verify (41) read and checked in exec/ecs/hosts tests; other entries are command plumbing) |
| ECSOperatorCommandImpl1 | ECServiceConfig | 16 | src/ecs.rs, src/exec/ecs.rs | checked (Add/Change/Delete/List Communication Interface Unit: name, description, boards, processor number, inactive question; list line "<1>  Net <2>, Processor <3>, <4>" (ports_on_a_communication_interface_unit_are_numbered_by_board_and_listed_under_it)) |
| ECSOperatorCommandImpl2 | ECServiceConfig | 30 | src/ecs.rs, src/exec/ecs.rs | checked (Add/Change/Delete RS232C Port: use menu sets the line type (word 15: 2 SNA, 3 BSC for IBM BSC, Siemens and the later families); autodialer/encoding/idle only when 2 (the_later_families_ports_are_bsc_lines_and_their_hosts_ask_the_bsc_questions)) |
| ECSOperatorCommandImpl3 | ECServiceConfig | 24 | src/ecs.rs, src/exec/ecs.rs | read (Describe RS232C Port with the port's default host (entry 8 Siemens, done; entries 9/10 IBM and Fujitsu family not read)) |
| ECSOperatorCommandImpl4 | ECServiceConfig | 15 | src/ecs.rs, src/exec/ecs.rs | checked (Show RS232C Port Statistics) |
| ECSOperatorCommandImpl5 | ECServiceConfig | 15 | src/ecs.rs, src/exec/ecs.rs | checked (Verify Clearinghouse Entries: ports, IBM and Siemens hosts only (the_later_families_hosts_are_registered_with_their_type_and_property_60_but_not_verified)) |
| ECSOperatorMonitor | ECServiceConfig | 1 | src/ecs.rs, src/exec/ecs.rs | n/a (monitor lock (Mesa process plumbing)) |
| ECSOperatorPrivImpl | ECServiceConfig | 19 | src/ecs.rs, src/exec/ecs.rs | checked (later families' Start/Stop emulation (the_later_families_say_their_commands_words_and_a_quiescing_emulation_can_only_be_stopped)) |
| ECSOperatorSupportImpl | ECServiceConfig | 35 | src/ecs.rs, src/exec/ecs.rs | read (service start: boots 873 CIUs with the X873 images, activates ports, self registration, software-option checks (out of scope); hardware messages only) |
| ECSOperatorSupportImpl2 | ECServiceConfig | 19 | src/ecs.rs, src/exec/ecs.rs | checked (IBM emulation start/stop states 1-4 and texts (exec/ecs/hosts tests)) |
| ECSOperatorSupportImpl3 | ECServiceConfig | 8 | src/ecs.rs, src/exec/ecs.rs | read (dial-in ports handed to the Greeter (GateTeletype, Greeter[0-3]); Drongo's dial-in address goes to the Greeter or the local ITS) |
| ECSOperatorSupportImpl4 | ECServiceConfig | 16 | src/ecs.rs, src/exec/ecs.rs | read (Siemens emulation start/stop texts, as Impl2) |
| ECSOperatorSupportImpl6 | ECServiceConfig | 20 | src/ecs.rs, src/exec/ecs.rs | checked (later families' "Start/Stop ... Emulation" texts; Services' bug setting all four states to stopped not copied) |
| ECServiceDataImpl | ECServiceConfig | 10 | src/ecs.rs, src/exec/ecs.rs | n/a (stable data access (StableData[0-3]); Drongo keeps ecs config.db) |
| ExternalCommunicationSDF | ExternalCommunicationSDF | 2 | src/catalog.rs | read (announces the External Communication Service to NSService; Drongo lists it in its catalog) |
| FujiHostMessagesImpl | ECServiceConfig | 2 | src/ecs.rs, src/exec/ecs.rs | read (keys 2870-2978 = msg 151-259) |
| FujiHostPrivateImpl | ECServiceConfig | 16 | src/ecs.rs, src/exec/ecs.rs | checked (later families' Add/Change controllers: SDLC or BSC prompts by the port's line type (exec/ecs/hosts tests)) |
| FujiHostStableDataImpl | ECServiceConfig | 30 | src/ecs.rs, src/exec/ecs.rs | n/a (host records in stable storage; Drongo keeps hosts in ecs config.db) |
| FujiHostSvcUserInterfaceImpl | ECServiceConfig | 59 | src/ecs.rs, src/exec/ecs.rs | checked (Fujitsu/Hitachi/NEC/Univac host commands) |
| FujiHostSvcUtilitiesImpl | ECServiceConfig | 35 | src/ecs.rs, src/exec/ecs.rs | checked (types 10029-10032, property 60) |
| GateFramerInstance | RS232CCommon/GateStreamBSCDriver | 30 | src/ecs.rs | n/a (byte framing for the line drivers) |
| GateStreamMgr | RS232CCommon/GateStreamMisc | 39 | src/ecs.rs | n/a (gate streams over the hardware lines; Drongo's gateway uses TCP lines) |
| GateStreamMgrInstance | RS232CCommon/GateStreamMisc | 13 | src/ecs.rs | n/a (gate stream instances (line plumbing)) |
| GateStreamParametersImpl | RS232CCommon/GateDrivers | 3 | src/ecs.rs | n/a (line parameters for the gate drivers) |
| GateTeletype | RS232CCommon/GateStreamMisc | 15 | src/ecs.rs | n/a (teletype gate over a hardware line; Drongo's async lines are TCP with Telnet negotiation) |
| IBMHostMessagesImpl | ECServiceConfig | 2 | src/ecs.rs, src/exec/ecs.rs | read (keys 2710-2793 = msg 260-343) |
| IBMHostSvcUserInterfaceImpl | ECServiceConfig | 32 | src/ecs.rs, src/exec/ecs.rs | checked (IBM 3270 host commands (exec/ecs/hosts tests)) |
| IBMHostSvcUtilitiesImpl | ECServiceConfig | 37 | src/ecs.rs, src/exec/ecs.rs | checked (ibm3270HostData 20002 layout) |
| IbmHostStableDataImpl | ECServiceConfig | 30 | src/ecs.rs, src/exec/ecs.rs | n/a (host records in stable storage; Drongo keeps hosts in ecs config.db) |
| ModemInitializeImpl | RS232CCommon | 12 | src/ecs.rs | n/a (modem initialisation strings for the hardware lines) |
| MultiIndividualRS232CHeadDLionImpl1 | CIUMultiRS232CHeads/MultiRS232CIOHeadsDLion | 33 | n/a (CIU hardware) | n/a (Dandelion multi-port RS-232-C head (hardware)) |
| MultiIndividualRS232CHeadDLionImpl2 | CIUMultiRS232CHeads/MultiRS232CIOHeadsDLion | 6 | n/a (CIU hardware) | n/a (Dandelion multi-port RS-232-C head (hardware)) |
| MultiRS232CHeadDLion | CIUMultiRS232CHeads/MultiRS232CIOHeadsDLion | 35 | n/a (CIU hardware) | n/a (Dandelion multi-port RS-232-C head (hardware)) |
| MultiRS366HeadDLion | CIUMultiRS232CHeads/MultiRS232CIOHeadsDLion | 4 | n/a (CIU hardware) | n/a (RS-366 dialer head (hardware)) |
| MuxImpl | RS232CCommon/GateStreamPBSCDriver | 33 | src/ecs.rs | n/a (polled BSC (3270) multiplexer; Drongo reaches IBM hosts over TN3270) |
| PBSCDriverImpl | RS232CCommon/GateStreamPBSCDriver | 20 | src/ecs.rs | n/a (polled BSC driver; Drongo reaches IBM hosts over TN3270) |
| PortCIUStableDataImpl | RS232CCommon/RS232CMisc | 72 | src/ecs.rs | n/a (port and CIU records in stable storage (word 9 on a CIU, 10 use, 15 line type); Drongo keeps them in ecs config.db) |
| QImpl | RS232CCommon/GateStreamMisc | 23 | src/ecs.rs | n/a (queue plumbing for the line drivers) |
| RS232CDriverA | RS232CCommon/RS232CIO | 11 | src/ecs.rs | n/a (RS-232-C channel driver) |
| RS232CDriverB | RS232CCommon/RS232CIO | 17 | src/ecs.rs | n/a (RS-232-C channel driver) |
| RS232CHeadDLion | CIURS232CHeadsDLion/RS232CIOHeadsDLion | 25 | n/a (RS232C hardware) | n/a (Dandelion RS-232-C head (hardware)) |
| RS232CLoader | RS232CCommon | 3 | src/ecs.rs | n/a (loads the RS-232-C face and message file at boot) |
| RS232CSubDriver | CIURS232CHeadsDLion/RS232CIOHeadsDLion | 20 | n/a (RS232C hardware) | n/a (RS-232-C sub-driver (hardware)) |
| RS366HeadDLion | CIURS232CHeadsDLion/RS232CIOHeadsDLion | 6 | n/a (RS232C hardware) | n/a (RS-366 dialer head (hardware)) |
| RS366SubDriver | CIURS232CHeadsDLion/RS232CIOHeadsDLion | 4 | n/a (RS232C hardware) | n/a (RS-366 sub-driver (hardware)) |
| RSTransducerInstance | RS232CCommon/GateStreamMisc | 40 | src/ecs.rs | n/a (RS-232-C transducer (line plumbing)) |
| RemoteLineMonitorServer | RS232CCommon/RemoteLineMonitorService | 28 | src/ecs.rs | read (program 49 decoded; not served (no lines)) |
| RemoteLineMonitorSupport | RS232CCommon/RemoteLineMonitorService | 7 | src/ecs.rs | read (program 49 descriptions) |
| SDLCDriverImpl | RS232CCommon/SNADriver | 65 | src/ecs.rs | n/a (SDLC line driver; Drongo reaches IBM hosts over TN3270) |
| SNA3270NetMgtImpl | RS232CCommon/SNADriver | 5 | src/ecs.rs | read (SNA statistics record (users, devices, errors) read by Show RS232C Port Statistics; Drongo keeps its own counters) |
| SNABufferImpl | RS232CCommon/SNADriver | 9 | src/ecs.rs | n/a (SNA buffers) |
| SNABufferMgr | RS232CCommon/SNADriver | 37 | src/ecs.rs | n/a (SNA buffer manager) |
| SNADispatcherImpl | RS232CCommon/SNADriver | 36 | src/ecs.rs | n/a (SNA PU/LU dispatching over SDLC; Drongo uses TN3270) |
| SNAEventImpl | RS232CCommon/SNADriver | 27 | src/ecs.rs | n/a (SNA events) |
| SNALUExecImpl | RS232CCommon/SNADriver | 21 | src/ecs.rs | n/a (SNA LU sessions; Drongo uses TN3270) |
| SNALUManagerImpl | RS232CCommon/SNADriver | 18 | src/ecs.rs | n/a (SNA LU sessions; Drongo uses TN3270) |
| SNALUSessionImpl1 | RS232CCommon/SNADriver | 52 | src/ecs.rs | n/a (SNA LU sessions; Drongo uses TN3270) |
| SNALUSessionImpl2 | RS232CCommon/SNADriver | 41 | src/ecs.rs | n/a (SNA LU sessions; Drongo uses TN3270) |
| SNAPUImpl | RS232CCommon/SNADriver | 17 | src/ecs.rs | n/a (SNA physical unit) |
| SNAStateTableImpl | RS232CCommon/SNADriver | 9 | src/ecs.rs | n/a (SNA state table) |
| SNAStoppingImpl | RS232CCommon/SNADriver | 4 | src/ecs.rs | n/a (SNA shutdown) |
| SelectPollImpl | RS232CCommon/GateStreamPBSCDriver | 22 | src/ecs.rs | n/a (polled BSC select/poll; Drongo reaches IBM hosts over TN3270) |
| ShowPortImpl | RS232CCommon/RS232CMisc | 21 | src/ecs.rs | read (Describe RS232C Port and the statistics' port header lines (texts unmapped keys 0x2398-0x23b7); Drongo prints its own "Label: value" lines) |
| ShowPortMessagesImpl | RS232CCommon/RS232CMisc | 2 | src/ecs.rs | read (registers the ShowPort keys of CommunicationServicesArea) |
| SiemensHostMessagesImpl | ECServiceConfig | 2 | src/ecs.rs, src/exec/ecs.rs | read (keys 2820-2849 = msg 344-373) |
| SiemensHostStableDataImpl | ECServiceConfig | 30 | src/ecs.rs, src/exec/ecs.rs | n/a (host records in stable storage; Drongo keeps hosts in ecs config.db) |
| SiemensHostSvcUserInterfaceImpl | ECServiceConfig | 29 | src/ecs.rs, src/exec/ecs.rs | checked (Siemens 9750 host commands) |
| SiemensHostSvcUtilitiesImpl | ECServiceConfig | 35 | src/ecs.rs, src/exec/ecs.rs | checked (siemens9750HostData 20003 layout) |
| SiemensMSV1DriverImpl | RS232CCommon/GateStreamMSV1Driver | 28 | src/ecs.rs | n/a (Siemens MSV1 line driver; Drongo has no way out to a Siemens host) |
| SiemensMuxImpl | RS232CCommon/GateStreamMSV1Driver | 32 | src/ecs.rs | n/a (Siemens MSV1 multiplexer) |
| SiemensSelectPollImpl | RS232CCommon/GateStreamMSV1Driver | 18 | src/ecs.rs | n/a (Siemens MSV1 select/poll) |
| SiemensStateTableImpl | RS232CCommon/GateStreamMSV1Driver | 3 | src/ecs.rs | n/a (Siemens MSV1 state table) |
| StateTableImpl | RS232CCommon/GateStreamPBSCDriver | 3 | src/ecs.rs | n/a (polled BSC state table) |
| TellSccMicrocodeImpl | CIUMultiRS232CHeads/MultiRS232CIOHeadsDLion | 9 | n/a (CIU hardware) | n/a (SCC microcode for the multi-port head (hardware)) |
| UpdateCHImpl | RS232CCommon/RS232CMisc | 16 | src/ecs.rs | read (Clearinghouse add/change/delete for ports and hosts, failures as "Name could not be updated in Clearinghouse: <1> reports <2>" (msg 120-136), as Drongo prints) |
| X873AsynDrv | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873AsynNHdlcDrv | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873HayesDial | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU dialer microcode (data only)) |
| X873HdlcDrv | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873LF1 | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873LF2 | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873LF3 | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873LF4A | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873LF4B | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU microcode image (data only)) |
| X873RVadicDial | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU dialer microcode (data only)) |
| X873VenTelDial | ECServiceConfig | 0 | src/ecs.rs, src/exec/ecs.rs | n/a (873 CIU dialer microcode (data only)) |

## File Service (16/18)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AccessListImpl8 | ServicesBaseConfig/ScavOpsConfig | 3 | src/volumes/scavenge.rs | n/a (Services 8 access-list layout, used only to convert old volumes) |
| AutoCopyVolumeImpl | ServicesBaseConfig/NSVolumeSupport | 5 | src/volumes.rs | read (copies one physical drive onto another ("Copy Volume started at", "Copying volume on drive <n> to drive <m>", "<n> files copied.   <m> total pages.", "Copy volume finished at", "Command aborted.", "Unexpected Error.  Command aborted."); Drongo's Copy Volume copies one volume folder onto another with the same texts, naming volumes for drives) |
| BasicFileImpl | ServicesBaseConfig/BasicFileConfig | 69 | src/volumes.rs | n/a (NS file system file records on a Pilot volume (attributes, pages, children); Drongo keeps files on the host with .xns-attributes) |
| BasicFileScavImpl | ServicesBaseConfig/ScavOpsConfig | 27 | src/volumes/scavenge.rs | n/a (scavenger repair of NS file records on a Pilot volume; Drongo's scavenger checks its host folders and sidecars) |
| CommonVolumeOpsImpl | ServicesBaseConfig/NSVolumeSupport | 33 | src/volumes.rs | n/a (Pilot volume open/close/size helpers for the NS file system; Drongo's volumes are host folders) |
| ContainedFileAImpl | ServicesBaseConfig/BasicFileConfig | 32 | src/volumes.rs | n/a (NS file system contained-file storage (Pilot); Drongo keeps files on the host) |
| ContainedFileBImpl | ServicesBaseConfig/BasicFileConfig | 49 | src/volumes.rs | n/a (NS file system contained-file storage (Pilot); Drongo keeps files on the host) |
| ContainedFileCImpl | ServicesBaseConfig/BasicFileConfig | 40 | src/volumes.rs | n/a (NS file system contained-file storage (Pilot); Drongo keeps files on the host) |
| ContainedFileDImpl | ServicesBaseConfig/BasicFileConfig | 50 | src/volumes.rs | n/a (NS file system contained-file storage (Pilot); Drongo keeps files on the host) |
| CopyFilesImpl | ServicesBaseConfig/CopyVolumeConfig | 11 | src/volumes.rs (copy_volume) | n/a (page-level copy of Pilot files between volumes (File, Space, SpecialFile)) |
| CopyVolumeImpl | ServicesBaseConfig/CopyVolumeConfig | 5 | src/volumes.rs (copy_volume) | n/a (Pilot physical/logical volume copy (Volume, OthelloOps, SpecialVolume); Drongo copies a volume folder (Volumes::copy_volume)) |
| NSFileNameInternalImpl | ServicesBaseConfig/BasicFileConfig | 10 | src/volumes.rs | n/a (path names to NS file system file IDs inside a volume; Drongo resolves names in host directories) |
| NSScavEnumImpl | ServicesBaseConfig/ScavOpsConfig | 13 | src/volumes/scavenge.rs | n/a (scavenger file enumeration over the Pilot volume) |
| NSScavIndexImpl | ServicesBaseConfig/ScavOpsConfig | 18 | src/volumes/scavenge.rs | n/a (scavenger rebuild of the NS file index (B-tree)) |
| NSScavTableImpl | ServicesBaseConfig/ScavOpsConfig | 29 | src/volumes/scavenge.rs | n/a (scavenger file table) |
| NSScavengerImpl | ServicesBaseConfig/ScavOpsConfig | 5 | src/volumes/scavenge.rs | read (Scavenge of a Services volume (index, table, enumeration passes over Pilot files, "Volume Root"); Drongo's Scavenge checks its own folder layout and logs with ScavengerLogMessagesImpl's error numbers (volumes/scavenge tests)) |
| NSScavengerLogImpl | ServicesBaseConfig/ScavOpsConfig | 11 | src/volumes/scavenge.rs | n/a (writes the scavenger log file through NSSegment; Drongo writes its log as text) |
| Services8ConvertImpl | ServicesBaseConfig/ScavOpsConfig | 4 | src/volumes/scavenge.rs | n/a (converts Services 8 file records on a volume to Services 10/11 form) |

## Internetwork Routing (4/7)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| CommSvcHeaps | ServicesBaseConfig/InrConfig | 7 | src/irs.rs | n/a (heap zones for the communication software (Pilot memory management)) |
| INRImpl | ServicesBaseConfig/InrConfig | 37 | src/irs.rs | checked (Pilot internetwork router: a RIP request answered for the networks it names (16 when unknown), the all-networks tuple for the whole table, empty request empty response; entry 8 forwards: past 15 routers hopCountExceeded (1003B) and with no route destinationUnreachable (1002B) go back to the source (a_packet_the_router_cannot_take_on_goes_back_as_an_error) (a_rip_request_is_answered_for_the_networks_it_names)) |
| IRSUtilityImpl | CommSvcComSoft | 19 | src/irs.rs | read (formatting helpers for the IRS Executive (network numbers, addresses, statistics) whose texts are in message files; Drongo prints the booklet's words) |
| InrRoutingTableImpl | ServicesBaseConfig/InrConfig | 25 | src/irs.rs | read (routing table: delay per network, 16 unreachable, aged on a timer, advertised as delay + 1; Drongo stores the learned delay + 1 and ages routes after 90 s) |
| NetMgtMailImpl | CommSvcComSoft | 14 | src/irs.rs | read (posts a network-management report file as mail through MailTransportExtras to a name; Drongo mails no reports) |
| PathOpsImpl | CommSvcComSoft/StableFileConfig | 4 | src/irs.rs | n/a (opens a directory path on the local file system (NSFileNameInternal) for stable files) |
| StableFileImpl | CommSvcComSoft/StableFileConfig | 15 | src/irs.rs | n/a (stable configuration files (read, write, retrieve and store over NSDataStream for backup); Drongo keeps irs/config.db) |

## Librarian (9/15)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AccessCHImpl | LibrarianService/MesaServicesStubs | 18 | none yet | read (librarianService (10014) and adobeService (10013) registration and lookup, shared with Adobe; Drongo registers as COVERAGE Librarian says) |
| AccessCHUserImpl | LibrarianService/MesaServicesStubs | 7 | none yet | read (CH IsMember/lookups for the readers and writers groups at Logon) |
| BackupImpl | LibrarianService/MesaServicesStubs | 20 | none yet | read (stores and retrieves backup files on a remote File Service by NSFile; Drongo backs up to a file drawer (exec/librarian backup test)) |
| LibBCImpl | LibrarianService | 29 | none yet | read (program 20 version 1 dispatcher (registered through LibCourierServImpl entry 11 as version 1): same 13 cases as version 2, without version 2's empty-name check before Create/Destroy/Lock/Unlock; Drongo answers 11 for an empty name in both) |
| LibBackupImpl | LibrarianService | 29 | none yet | checked (automatic backup every 24 hours, half an hour after a failure, server credentials (librarian tests)) |
| LibCourierServImpl | LibrarianService | 35 | none yet | checked (program 20 v1/v2 export, 13-procedure dispatch, Logon, session checks, empty libject 11 (xns/librarian tests)) |
| LibCourierSvcImpl | LibrarianService | 19 | none yet | checked (argument and result descriptions of program 20 (xns/librarian tests)) |
| LibMessagesImpl | LibrarianService | 4 | none yet | read (LibrarianService message texts 0-12 registered; Drongo prints the same words) |
| LibPropList | LibrarianService | 35 | none yet | checked (ERROR codes as Courier errors without arguments; property CHOICE tags and limits (160 properties, 1500 words, 250 strings)) |
| LibServControl | LibrarianService | 60 | none yet | checked (the thirteen Executive commands and their texts (exec/librarian tests)) |
| LibServFileImpl | LibrarianService | 35 | none yet | n/a (database files (.Records, .BTree, .Log) on the Pilot volume; Drongo keeps a database in one SQLite file) |
| LibServImpl | LibrarianService | 60 | none yet | checked (workers: Create 13/6, Destroy 11, Lock 11/12, Unlock 11/14/15, Write merge by atom, Enumerate after/pattern/checkouts, Logon groups (xns/librarian tests)) |
| LibServUtils | LibrarianService | 16 | none yet | checked (atom table seeded with ChangeTime and CheckOutUser; procedures 10/11 (atoms test)) |
| LibrarianSDF | LibrarianSDF | 2 | none yet | read (AnnounceLib: announces the Librarian Service to NSService with its message file name; Drongo lists the service in its catalog) |
| XStringHashTableImpl | LibrarianService | 31 | none yet | n/a (in-memory XString hash table of libject names (full table raises 6); Drongo indexes libjects in SQLite) |

## Mail (26/51)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| InbasketCourierImpl | MailStubConfig | 18 | src/xns/mail.rs | checked (Inbasket 2 argument descriptions by procedure (GetSize at 9 with Logon's arguments)) |
| InbasketExtrasImpl | MailStubConfig | 16 | src/xns/mail.rs | n/a (client side of Inbasket (workstation and server-as-client calls through MailStubDispatcherImpl); Drongo serves Inbasket, checked against the server modules) |
| InbasketOldCourierImpl | DistSvcConfig/ProtocolConfig | 15 | src/xns/mail.rs | checked (Inbasket 1 layouts, List stream) |
| InbasketOldServerImpl | DistSvcConfig/ProtocolConfig | 52 | src/xns/mail.rs | checked (Inbasket 1 served (src/xns/mail/old.rs)) |
| InbasketServerImpl | DistSvcConfig/ProtocolConfig | 36 | src/xns/mail.rs | checked (procedures 0-9 (GetSize is 9: get_size_answers_as_procedure_9_and_10); Logon InbasketInUse (a_second_logon_to_a_mailbox_in_use_is_inbasket_in_use_with_the_holder); RetrieveEnvelope, ChangeBodyPartsStatus as SDS; GetSize credentials not dropped) |
| MSBackDoorImpl | DistSvcConfig/MSTransportConfig | 5 | src/mail.rs, src/xns/mail.rs | read (internal PostMail/ReadMail for the server's own mail (CH mailer)) |
| MSBackupImpl | DistSvcConfig/MSCommandConfig | 34 | src/exec/ms.rs, src/mail | read (backup to a File Service: parameters, force, auto, restore (Drongo: src/mail/backup.rs, Services 11.2 command names)) |
| MSDatabaseConversionImpl | DistSvcConfig/MSTransportConfig | 30 | src/mail.rs, src/xns/mail.rs | n/a (converts an older Mail Service database's queue files (MS.QInput, MS.QForward, MS.QPending, MS.Express, MS.PreGateway, MS.PostGWXNS1/2, MS.PostGWX4001/2) and mailbox table at restart) |
| MSExtInterfaceImpl | DistSvcConfig/MSCommandConfig | 68 | src/exec/ms.rs, src/mail | read (SDS Mail Service commands (Add/Delete/List Mailboxes with primary and secondary mailboxes and moving, Show Delays/Message Lengths/Other Servers/Protocol Usage/History/Session Activity/Status, Shutdown); texts external, Drongo follows Services 11.2's command set) |
| MSFormatConversionImplA | DistSvcConfig/ProtocolConfig | 50 | src/xns/mail.rs | read (old message to new (crate::mail::old::to_new)) |
| MSFormatConversionImplB | DistSvcConfig/ProtocolConfig | 62 | src/xns/mail.rs | read (new message to old; forwarded headings and report texts not done) |
| MSFormatConversionImplC | DistSvcConfig/ProtocolConfig | 34 | src/xns/mail.rs | checked (FormatForwardedHeader, AppendForwardedMessagesToNote (tests every_note_goes_into_the_old_note_a_blank_line_apart and others in mail::old)) |
| MSFormatConversionImplD | DistSvcConfig/ProtocolConfig | 18 | src/xns/mail.rs | read (format conversion helpers (within the C/D frames)) |
| MSHeapScavenger | DistSvcConfig/MSCommandConfig | 17 | src/exec/ms.rs, src/mail | n/a (Mail Service heap file repair) |
| MSInterserverBCImpl | DistSvcConfig/ProtocolConfig | 33 | src/xns/mail.rs | checked (program 126 v2 served, ForwardMessage's stream too (interserver_version_2_forward_message_delivers_the_counted_names_and_the_old_message); its sending side read) |
| MSInterserverCourierImpl | DistSvcConfig/ProtocolConfig | 8 | src/xns/mail.rs | read (program 126 descriptions (see Courier programs, 126)) |
| MSInterserverImpl | DistSvcConfig/ProtocolConfig | 33 | src/xns/mail.rs | read (program 126 v3 (see Courier programs, 126)) |
| MSLookupsImpl | DistSvcConfig/MSCommandConfig | 57 | src/exec/ms.rs, src/mail | read (Clearinghouse lookups for the Mail Service (mailboxes 31, access lists, membership closure)) |
| MSMessageKeysImpl | DistSvcConfig/MSCommandConfig | 6 | src/exec/ms.rs, src/mail | read (the Mail Service Executive's texts (MailService.messages defaults): Drongo's Shutdown printed a literal \n between two of them, fixed (test shutdown_says_the_service_stopped_and_shutdown_finished_on_two_lines); Add/Delete/List Mailbox wording still Drongo's (COVERAGE)) |
| MSMessageMgtImpl | DistSvcConfig/MSTransportConfig | 41 | src/mail.rs, src/xns/mail.rs | read (postmark, message ID, delivery and non-delivery reports, remail; Drongo reports only at Post) |
| MSNetMgtCourierImpl | DistSvcConfig/MSCommandConfig | 68 | src/exec/ms.rs, src/mail | checked (program 135 v2 (src/xns/mail/netmgt.rs); not exported yet) |
| MSPatternsImpl | MailStubConfig | 9 | src/xns/mail.rs | read (the mail stub's copy of PatternsImpl (same * matching and diacritic handling)) |
| MSPolicyImpl | DistSvcConfig/MSTransportConfig | 31 | src/mail.rs, src/xns/mail.rs | checked (operations, limits, session timers (src/mail/policy.rs, sessions.rs); willingness formula (Drongo at no load)) |
| MSQueueImpl | DistSvcConfig/MSTransportConfig | 29 | src/mail.rs, src/xns/mail.rs | n/a (input, pending and forward queue files) |
| MSQueueReaderImpl | DistSvcConfig/MSTransportConfig | 35 | src/mail.rs, src/xns/mail.rs | read (delivery by site kind, DL expansion, moderated lists, timeouts, forwarding (see Mail Service; Drongo delivers locally only)) |
| MSRestartImpl | DistSvcConfig/MSCommandConfig | 28 | src/exec/ms.rs, src/mail | read (start, profile, self-registration, degenerate (no local mailboxes) Mail Service, expunge) |
| MSScavengeImpl | DistSvcConfig/MSCommandConfig | 9 | src/exec/ms.rs, src/mail | n/a (Mail Service file check and rebuild) |
| MSServerCacheImpl | DistSvcConfig/MSTransportConfig | 16 | src/mail.rs, src/xns/mail.rs | checked (other Mail Services' up/down cache (Show Other Servers)) |
| MSSiteCacheImpl | DistSvcConfig/MSTransportConfig | 14 | src/mail.rs, src/xns/mail.rs | read (recipient site cache (local, forward, gateway, pending, bad) and cache flush) |
| MSSiteCacheInternalImpl | DistSvcConfig/MSTransportConfig | 15 | src/mail.rs, src/xns/mail.rs | n/a (site cache storage (within MSSiteCacheImpl)) |
| MSStatsImpl | DistSvcConfig/MSCommandConfig | 6 | src/exec/ms.rs, src/mail | checked (delay and message-length statistics (src/mail/stats.rs)) |
| MTBCImpl | DistSvcConfig/ProtocolConfig | 21 | src/xns/mail.rs | checked (MailTransport 4 served (src/xns/mail/old.rs)) |
| MailCommonCourierImpl | MailStubConfig | 7 | src/xns/mail.rs | read (mail socket 26 (GetSocket), mailbox property description, shared descriptions) |
| MailErrorsForBackwardCompatibilityImpl | DistSvcConfig/ProtocolConfig | 1 | src/xns/mail.rs | n/a (signals only (empty main body): Services 8 mail errors raised by MailStubSvs8vs10Impl) |
| MailErrorsForBackwardCompatibilityImpl | MailStubConfig | 1 | src/xns/mail.rs | n/a (signals only (empty main body): Services 8 mail errors raised by MailStubSvs8vs10Impl) |
| MailFormatImpl | MailStubConfig | 53 | src/xns/mail.rs | read (heading attributes 1 messageID, 2 originator, 3 authorizing, 4 to, 5 cc, 7 inReplyTo, 10 subject, 13 replyTo, lists <=500: src/mail heading the same) |
| MailServerDispatcherImpl | DistSvcConfig/ProtocolConfig | 6 | src/xns/mail.rs | read (exports MailTransport 4-5 and Inbasket 1-2 (see Mail Service)) |
| MailStreamImpl | MailStubConfig | 39 | src/xns/mail.rs | read (message serializers, old/new attribute and reason conversion (MapNewToOldReason, used by old.rs)) |
| MailStubDispatcherImpl | MailStubConfig | 16 | src/xns/mail.rs | read (client calls with and without a session, expedited calls, local short-cut) |
| MailStubSvs8vs10Impl | MailStubConfig | 7 | src/xns/mail.rs | n/a (client side: maps Services 8 and 10 mail errors to each other and finds a user's Mail Services from mailboxes (31) through CHCommonLookups) |
| MailTransportCourierImpl | MailStubConfig | 18 | src/xns/mail.rs | read (MailTransport 5 descriptions and GetError (within MailCommonCourierImpl's frame)) |
| MailTransportEnvelopeFormatImpl | MailStubConfig | 43 | src/xns/mail.rs | read (envelope and report encoding (X.400 report items read past by Drongo)) |
| MailTransportExtrasImpl | MailStubConfig | 39 | src/xns/mail.rs | n/a (client side of MailTransport (ServerPoll broadcast and expedited calls, Post with bulk data); Drongo serves MailTransport, checked against the server modules) |
| MailTransportServerImpl | DistSvcConfig/ProtocolConfig | 37 | src/xns/mail.rs | checked (procedures, ServerPoll, MailPoll asks only for the slot) |
| MailTransportServerInternalImpl | DistSvcConfig/ProtocolConfig | 28 | src/xns/mail.rs | read (internal plumbing of MailTransportServerImpl (no own wire behaviour)) |
| MailboxConversionImpl | DistSvcConfig/MSTransportConfig | 37 | src/mail.rs, src/xns/mail.rs | n/a (converts an older Mail Service mailbox file (MS.Mailboxes) at restart) |
| MailboxImpl | DistSvcConfig/MSTransportConfig | 82 | src/mail.rs, src/xns/mail.rs | read (mailbox file: entries, statuses (big/small, old status), body-part status, compaction; Drongo keeps its own store) |
| MailboxMgrImpl | DistSvcConfig/MSTransportConfig | 46 | src/mail.rs, src/xns/mail.rs | checked (ActOnACL: owner, alias, group members) |
| RNameExtrasImpl | MailStubConfig | 8 | src/xns/mail.rs | n/a (RName to and from strings for the client library) |
| RNameImpl | MailStubConfig | 37 | src/xns/mail.rs | read (RName CHOICE: 0 XNS name, 1 gateway record (4 XStrings, org units <=20, personal 0/1, GW info <=10 pairs): src/xns/mail.rs read_rname reads the same) |
| XStreamImpl | MailStubConfig | 36 | src/xns/mail.rs | n/a (client bulk data ("BulkDataTransfer") streams over Courier and SPP) |

## Mail Gateway (0/37)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| MGWBCImpl | DistSvcConfig/MailGatewayConfig | 20 | none yet | read (Mail Gateway port data kept in the CIU stable data, older layout converted (role from links)) |
| MGWCHImplA | DistSvcConfig/MailGatewayConfig | 34 | none yet | read (X.400 gateway Clearinghouse routing (squashed names, org lists)) |
| MGWCHImplB | DistSvcConfig/MailGatewayConfig | 35 | none yet | read (X.400 gateway Clearinghouse routing (continued)) |
| MGWControlImplA | DistSvcConfig/MailGatewayConfig | 40 | none yet | read (well-known gateway names) |
| MGWControlImplB | DistSvcConfig/MailGatewayConfig | 34 | none yet | read (X.400 gateway message processing (P1, X.409, MailFormat), role from links; X.400 not built) |
| MGWDescriptionsImpl | DistSvcConfig/MailGatewayConfig | 17 | none yet | read (X.400 gateway descriptions) |
| MGWExtInterfaceImplA | DistSvcConfig/MailGatewayConfig | 35 | none yet | read (Mail Gateway commands (X.400 partners, message domains, ports; texts in MGWMessageKeysImpl); X.400 commands not built) |
| MGWExtInterfaceImplB | DistSvcConfig/MailGatewayConfig | 56 | none yet | read (Mail Gateway info and statistics commands (X.25, HDLC, OSI addresses, Show Port Statistics, Observe Gateway Log); not built) |
| MGWExtInterfaceImplC | DistSvcConfig/MailGatewayConfig | 30 | none yet | read (address entry for the gateway commands ("Problem: Could not scan name or address", NSAP/X.121 conversion); not built) |
| MGWExtInterfaceImplD | DistSvcConfig/MailGatewayConfig | 7 | none yet | read (Expunge Mail Gateway (MSRestart, CIU port data); Drongo's Expunge Mail Gateway uses the same texts) |
| MGWForwardingMapImpl | DistSvcConfig/MailGatewayConfig | 27 | none yet | read (X.400 forwarding map (which partner routes a domain); not built) |
| MGWHayesImpl | DistSvcConfig/MailGatewayConfig | 21 | none yet | read (Hayes dialer: init " &F &S1 S7=20 E1 Q0 &W", answer "S0=1 E0", results CONNECT (0600/1200/2400), NO CARRIER, BUSY, ERROR, NO DIALTONE, NO ANSWER; Drongo dials TCP or Hercules digits by design) |
| MGWLogImpl | DistSvcConfig/MailGatewayConfig | 48 | none yet | read (gateway log lines (Observe Gateway Log: XNS and X.400 sent/received, reports, RTS associations); Drongo logs its own XNS gateway lines) |
| MGWMessageConversionImplA | DistSvcConfig/MailGatewayConfig | 54 | none yet | read (X.400 P2 to XNS message conversion (role from links); not built) |
| MGWMessageConversionImplB | DistSvcConfig/MailGatewayConfig | 27 | none yet | read (X.400 conversion helpers; not built) |
| MGWMessageConversionImplC | DistSvcConfig/MailGatewayConfig | 42 | none yet | read (X.400 O/R name attributes (FreeFormName, TelephoneNumber, X121Address, TerminalID, UAIdentifier) to RNames; not built) |
| MGWMessageConversionImplD | DistSvcConfig/MailGatewayConfig | 32 | none yet | read (XNS to X.400 P1 envelope conversion; not built) |
| MGWMessageConversionImplE | DistSvcConfig/MailGatewayConfig | 30 | none yet | read (XNS to X.400 P2 heading conversion; not built) |
| MGWMessageConversionImplF | DistSvcConfig/MailGatewayConfig | 25 | none yet | read (X.400 conversion of names and texts; not built) |
| MGWMessageConversionImplG | DistSvcConfig/MailGatewayConfig | 24 | none yet | read (X.400 P2 body parts; not built) |
| MGWMessageConversionImplH | DistSvcConfig/MailGatewayConfig | 9 | none yet | read (X.400 reports to XNS; not built) |
| MGWMessageKeysImpl | DistSvcConfig/MailGatewayConfig | 6 | none yet | read (MailGateway.messages texts: Drongo's foreign gateway commands use them; the CH comment "Mail Gateway to <domain>:<org>" for routing entries noted) |
| MGWOSIControlImpl | DistSvcConfig/MailGatewayConfig | 25 | none yet | read (OSI stack control for X.400 (ISO 8073, CLNP, X.25); not built) |
| MGWObjectImpl | DistSvcConfig/MailGatewayConfig | 28 | none yet | read (gateway message objects (.x409 files); not built) |
| MGWOrgCacheImpl | DistSvcConfig/MailGatewayConfig | 9 | none yet | read (cache of organizations from the Clearinghouse for gateway routing; not built) |
| MGWRTSImplA | DistSvcConfig/MailGatewayConfig | 39 | none yet | read (X.400 RTS sending ("Sending message to", retry when RTS too busy); not built) |
| MGWRTSImplB | DistSvcConfig/MailGatewayConfig | 17 | none yet | read (X.400 RTS receiving; not built) |
| MGWRTSImplC | DistSvcConfig/MailGatewayConfig | 16 | none yet | read (X.400 messages spooled to files; not built) |
| MGWStreamImpl | DistSvcConfig/MailGatewayConfig | 47 | none yet | read (dial-up XNS link: Hayes modem, HDLC, then a network stream (SPP); Drongo uses its own TCP framing by design) |
| MGWUtilitiesImpl | DistSvcConfig/MailGatewayConfig | 34 | none yet | read (X.400 gateway utilities) |
| MGWXNSBCImpl | DistSvcConfig/MailGatewayConfig | 20 | none yet | read (XNS gateway transfer to an old (Services 8) Mail Service through MSFormatConversionImplB (new to old), MailTransport descriptions) |
| MGWXNSPolicyImpl | DistSvcConfig/MailGatewayConfig | 24 | none yet | read (XNS gateway queue policy (when to call, MSPolicy load)) |
| MGWXNSQueueMgtImpl | DistSvcConfig/MailGatewayConfig | 17 | none yet | read (XNS gateway queue entries and recipient lists (more than 1000 recipients refused: "unreasonable Recipient List")) |
| MGWXNSQueueReaderImpl | DistSvcConfig/MailGatewayConfig | 25 | none yet | read (XNS gateway transfer: Courier MailTransport over the dial-up stream, old or new Mail Service at the other end, serialized-file contents only, refuses when the database is full) |
| MailGatewayImpl | DistSvcConfig/MailGatewayConfig | 53 | none yet | read (X.400 Mail Gateway database (partners, intervals, ports, code name); Drongo's gateway is the dial-up XNS one; X.400 not done) |
| P1Impl | DistSvcConfig/P1P2Config | 65 | none yet | read (X.400 P1 (message transfer envelope) X.409 encoding and decoding; not built) |
| P2Impl | DistSvcConfig/P1P2Config | 45 | none yet | read (X.400 P2 (interpersonal message) X.409 encoding and decoding; not built) |

## Pilot (104/115)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| BcdOpsImpl | ServicesPilotConfig/Loader | 14 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| Boss | ServicesPilotConfig/Base | 15 | n/a (operating system) | n/a (communication system processes and the list of drivers (Pilot plumbing)) |
| BufferMgr | ServicesPilotConfig/Base | 32 | n/a (operating system) | n/a (communication buffer pools (Pilot memory)) |
| ChecksumsImpl | ServicesPilotConfig/Level1 | 5 | n/a (operating system) | checked (IDP checksum: set (1), test (2: FFFFH = none, else the add-and-rotate sum over length words), software sum (3), hop increment update (4); Drongo now drops bad-checksum and short packets as RouterImpl.15 does (an_xns_packet_with_a_bad_checksum_or_length_is_dropped)) |
| CommunicationControl | ServicesPilotConfig/Base | 2 | n/a (operating system) | n/a (starting and stopping the communication software) |
| CourierImplC | ServicesPilotConfig/SubCourierConfig | 52 | n/a (operating system) | read (Courier marshalling (descriptors, read/write of words and blocks over streams); Drongo's courier Reader/Writer checked against SDS 14 per program) |
| CourierImplF | ServicesPilotConfig/SubCourierConfig | 13 | n/a (operating system) | n/a (Courier stream helpers over Pilot Stream (StreamImpl)) |
| CourierImplM | ServicesPilotConfig/SubCourierConfig | 30 | n/a (operating system) | read (Courier management: the exported-program registry, server processes per connection, call bookkeeping; Drongo dispatches by program and version (xns/mod Programs)) |
| CourierImplN | ServicesPilotConfig/SubCourierConfig | 12 | n/a (operating system) | n/a (Courier network glue: listening and connecting through NetworkStreamMgr/NewNetworkStreamImpl) |
| CourierImplS | ServicesPilotConfig/SubCourierConfig | 7 | n/a (operating system) | checked (Courier server connection: version pair written back whatever the client sent, connection deleted when 3 is outside its range (entry 4); reject messages by reason as Drongo (entry 1); 60 s stream wait noted, not built (versions_without_ours_get_our_pair_and_the_connection_ends)) |
| CourierImplU | ServicesPilotConfig/SubCourierConfig | 6 | n/a (operating system) | n/a (Courier client (user) side call sequence; Drongo's client (xns/client Courier) sends its pair 3-3 and one call at a time) |
| DiskBackingStoreImpl | ServicesPilotConfig/FileBasics | 16 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| DiskChannelResident | ServicesPilotConfig/DiskDrivers | 23 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| DiskChannelSwappable | ServicesPilotConfig/DiskDrivers | 16 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| DispatcherImpl | ServicesPilotConfig/Level0 | 23 | n/a (operating system) | n/a (communication dispatcher: driver input/output queues and the network list (Pilot process plumbing)) |
| EarlyVMAllocImpl | ServicesPilotConfig/ResMemMgr | 9 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| EchoServerImpl | ServicesPilotConfig/Level2 | 7 | n/a (operating system) | checked (echo server (socket 2): echo request answered; any other packet type or operation answered with Error Protocol protocolViolation (6) from the echo socket, as EchoServerImpl.1 via RouterImpl.2; type 5 (debugger request) not built) |
| ElevatorSchedulerImpl | ServicesPilotConfig/CoreCommonConfig | 9 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| EthernetDriver | ServicesPilotConfig/Level0 | 26 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| EthernetHeadDLion | BasicHeadsTriDLion | 13 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| EthernetOneHeadDLion | BasicHeadsTriDLion | 7 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| ExpeditedCourierImpl | ServicesPilotConfig/SubCourierConfig | 31 | n/a (operating system) | read (expedited Courier over PEX: a server answers only a request whose version range takes in 3, dropping others with no reply (entry 7), as Drongo's courier::expedited; client broadcast with PacketTimer retransmission) |
| FileImpl | ServicesPilotConfig/FileMgr | 54 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| FloppyChannelImpl | ServicesPilotConfig/DiskDrivers | 49 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| FloppyHeadDLion | BasicHeadsTriDLion | 28 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| FormatImpl | ServicesPilotConfig/CoreCommonConfig | 23 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| FrameImpl | ServicesPilotConfig/ResMemMgr | 5 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| HeadStartChainPlug | BasicHeadsTriDLion | 2 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| HeapCheckPack | ServicesPilotConfig/CoreCommonConfig | 6 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| HeapImpl | ServicesPilotConfig/CoreCommonConfig | 67 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| LabelTransferImpl | ServicesPilotConfig/FileBasics | 15 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| LoadStateImpl | ServicesPilotConfig/MesaRuntime | 41 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| LoadedMemImpl | ServicesPilotConfig/Loader | 34 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| LoaderCoreImplA | ServicesPilotConfig/Loader | 37 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| LoaderCoreImplB | ServicesPilotConfig/Loader | 27 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| LoaderImpl | ServicesPilotConfig/Loader | 2 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| MStoreImpl | ServicesPilotConfig/ResMemMgr | 27 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| MapLogImpl | ServicesPilotConfig/VMMgr | 8 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| NSDataStreamImpl | ServicesPilotConfig/SubCourierConfig | 52 | n/a (operating system) | read (bulk data streams (BulkData/NSDataStream source and sink over a Courier connection); Drongo's bulk data follows GlobalView NSDataStreamImpl (an abandoned transfer: subsequence type change), checked in xns/courier) |
| NetworkBindingClient | ServicesPilotConfig/SubCourierConfig | 37 | n/a (operating system) | read (finding a server's address for a Courier binding (Clearinghouse lookup, expanding ring broadcast with expedited Courier); Drongo's client finds servers through its own Clearinghouse) |
| NetworkBindingServer | ServicesPilotConfig/SubCourierConfig | 15 | n/a (operating system) | read (the server side of network binding (answers the expanding ring broadcast for exported programs); Drongo answers it on sockets 20 and 21 (xns tests the_expanding_ring_broadcast_finds_this_server)) |
| NetworkStreamImpl | ServicesPilotConfig/Level2 | 56 | n/a (operating system) | read (SPP stream: an Error Protocol packet on a connection: noSocket ends it, 3/4/10001 end it while opening, 1005B/1006B close it when enabled (entry 38; client side checked, a_no_socket_error_ends_a_connection_and_an_exchange_at_once); another packet type on a connection socket gets invalidPacketType (5); wait times in ms converted to pulses, infinite above 4294967 (entry 8); retransmission, allocation and close handshake timing not decoded (no symbols)) |
| NetworkStreamMgr | ServicesPilotConfig/Level2 | 15 | n/a (operating system) | checked (SPP listener (entry 12): drops a packet to or from a multicast host; another packet type gets invalidPacketType (5); a first packet with destination ID not 0, source ID 0, sequence not 0 or no system bit gets protocolViolation (6); a duplicate of an open connection is dropped (the_courier_and_expedited_sockets_answer_wrong_packets_with_errors)) |
| NewNetworkStreamImpl | ServicesPilotConfig/Level2 | 17 | n/a (operating system) | read (SPP negotiation (SppNegotiation) and the newer stream create/listen; listener checks as NetworkStreamMgr.12 (listenerReject 4 when refused, protocolViolation 6 for a bad opener); constants 1000, 2000, 5000 ms; not built) |
| ObjAllocImpl | ServicesPilotConfig/Misc | 13 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| OthelloOpsImpl | ServicesPilotConfig | 23 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| PacketExchangeImpl | ServicesPilotConfig/Level2 | 17 | n/a (operating system) | checked (Packet Exchange: a packet of another type on a PEX socket answered with invalidPacketType (5) (entry 7); a client request ends on an error packet about it (entry 8); default wait 2 s per try (main body 2000 ms), Drongo client resends each 1 s within the caller's wait (the_courier_and_expedited_sockets_answer_wrong_packets_with_errors, a_no_socket_error_ends_a_connection_and_an_exchange_at_once)) |
| PacketStreamMgr | ServicesPilotConfig/Level2 | 20 | n/a (operating system) | read (SPP connection table: connection IDs, lookup by remote address and ID, duplicate opening packets dropped (entry 11, used by NetworkStreamMgr.12); Drongo keys connections by remote address and ID the same way) |
| PacketTimerImpl | ServicesPilotConfig/SubCourierConfig | 11 | n/a (operating system) | read (expedited Courier retransmission timer: initial 10 s, adaptive interval held between 200 ms and 30 s (entry 5); Drongo's client resends each second within the caller's wait) |
| PageFaultImpl | ServicesPilotConfig/VMDriver | 14 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| PhysicalVolumeImpl | ServicesPilotConfig/FileMgr | 75 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| PhysicalVolumeScavengerImpl | ServicesPilotConfig/FileMgr | 35 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| PilotCommUtil | ServicesPilotConfig/Base | 11 | n/a (operating system) | n/a (communication utilities (signals, heaps)) |
| PilotControl | ServicesPilotConfig/Control | 13 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| PilotNub | ServicesPilotConfig/ResMemMgr | 28 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| PinningImpl | ServicesPilotConfig/VMDriver | 8 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| Processes | ServicesPilotConfig/MesaRuntime | 32 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| ProcessorHeadDLion | BasicHeadsTriDLion | 19 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| QuickSortImpl | ServicesPilotConfig/SubCourierConfig | 3 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| RealMemoryImplDLion | BasicHeadsTriDLion | 9 | n/a (processor heads) | n/a (Pilot virtual memory and real memory management) |
| ResidentHeapImpl | ServicesPilotConfig/ResMemMgr | 6 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| ResidentMemoryImpl | ServicesPilotConfig/ResMemMgr | 5 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| RouterImpl | ServicesPilotConfig/Level1 | 37 | n/a (operating system) | checked (Pilot router input and Error Protocol: noSocket (2) for a packet to this host on no socket (entry 15; bad checksum dropped silently); entry 2 builds errors (none to multicast or for an error packet; from socket 3, or for 4-6 from the socket hit; error, parameter, offending packet up to 542 bytes) (xns::error tests, a_packet_to_this_host_on_a_socket_nobody_serves_gets_a_no_socket_error)) |
| RoutingTableImpl | ServicesPilotConfig/Level1 | 36 | n/a (operating system) | read (Pilot's own routing table (the Services INR replaces it as router; INRImpl checked): its RIP socket takes only responses (operation 2) from other hosts and answers no requests (entry 20); a route of delay 16 or more fails a send with noRoute (entry 25); when forwarding with no route it sends Error Protocol 1002B (destination unreachable) to the source unless the source is itself (entry 15), and drops at hop 15 silently; timers 90 s, 25 s, 2.5 s, 2 s (main body, entry 14; uses not decoded). Drongo's router drops a packet with no route without an error: not built (the INR is the reference for Drongo's router)) |
| RunElevatorScheduler | ServicesPilotConfig/CoreCommonConfig | 1 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| RuntimeLoaderImpl | ServicesPilotConfig/Loader | 9 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| ScavengerConversionImplA | ServicesPilotConfig/FileMgr | 33 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| ScavengerConversionImplB | ServicesPilotConfig/FileMgr | 31 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| ScavengerImplA | ServicesPilotConfig/FileMgr | 22 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| ScavengerImplB | ServicesPilotConfig/FileMgr | 37 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| ScavengerImplC | ServicesPilotConfig/FileMgr | 33 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| ScavengerUtilitiesImpl | ServicesPilotConfig/FileMgr | 21 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| SelectAdmOrLFImpl | ServicesPilotConfig/SelectAdmOrLFConfig | 3 | n/a (operating system) | n/a (boot-time console choice and console TTY (Drongo's console is its own Executive)) |
| SetGMTUsingEthernet | BasicHeadsTriDLion | 6 | n/a (processor heads) | n/a (sets the Pilot clock at boot from a Time server on the Ethernet (a client); Drongo uses the host clock and serves Time) |
| Signals | ServicesPilotConfig/MesaRuntime | 12 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| SimpleFileImpl | ServicesPilotConfig/FileBasics | 23 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| SimpleTTY | ServicesPilotConfig/SelectAdmOrLFConfig | 20 | n/a (operating system) | n/a (boot-time console choice and console TTY (Drongo's console is its own Executive)) |
| SnapshotImpl | ServicesPilotConfig/MesaRuntime | 24 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| SocketImpl | ServicesPilotConfig/Level1 | 26 | n/a (operating system) | n/a (socket channels: buffer queues, address swap for replies (entry 17, used by RouterImpl.2: read), length setting (entry 5); Drongo has no socket objects) |
| SpaceAllocImpl | ServicesPilotConfig/VMMgr | 16 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| SpaceCheckPack | ServicesPilotConfig/AugmentedPilotKernel | 7 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| SpaceImpl | ServicesPilotConfig/VMMgr | 59 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| StartChainPlug | ServicesPilotConfig/DiskDrivers | 2 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| StartChainPlug | ServicesPilotConfig/UserTerminalDriver | 2 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| StatsHot | ServicesPilotConfig/Base | 6 | n/a (operating system) | n/a (communication statistics counters (Drongo keeps its own for Show Ethernet Statistics)) |
| StreamCoupleImpl | ServicesPilotConfig/SubCourierConfig | 11 | n/a (operating system) | n/a (couples two Pilot streams (copies one into another, a Pilot stream utility)) |
| StreamImpl | ServicesPilotConfig/Misc | 20 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| StringsImplA | ServicesPilotConfig/CoreCommonConfig | 16 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| StringsImplB | ServicesPilotConfig/CoreCommonConfig | 17 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| SubCourierImpl | ServicesPilotConfig/CourierConfig | 1 | n/a (operating system) | n/a (Courier configuration start (one entry calling CourierImplM)) |
| SupervisorImpl | ServicesPilotConfig/CoreCommonConfig | 18 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| SwapBufferImpl | ServicesPilotConfig/VMDriver | 5 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| SystemImpl | ServicesPilotConfig/Control | 22 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| TTYLearSiegler | ServicesPilotConfig/AdmConfig | 9 | n/a (operating system) | n/a (boot-time console choice and console TTY (Drongo's console is its own Executive)) |
| TTYPortChannel | ServicesPilotConfig/AdmConfig | 17 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| TTYPortHeadDLion | BasicHeadsTriDLion | 11 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| TimeImpl | ServicesPilotConfig/CoreCommonConfig | 12 | n/a (operating system) | n/a (Pilot control, supervisor, system clock and debugger nub (Drongo runs on the host clock and has no Mesa debugger)) |
| Traps | ServicesPilotConfig/MesaRuntime | 22 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |
| TridentHeadDLion | BasicHeadsTriDLion | 28 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| Unformatter | ServicesPilotConfig | 8 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| UnloaderCoreImpl | ServicesPilotConfig/Loader | 4 | n/a (operating system) | n/a (Pilot loader and runtime (BCD loading, load states, unloading)) |
| UserTerminalHeadDLion | BasicHeadsTriDLion | 25 | n/a (processor heads) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| UserTerminalImpl | ServicesPilotConfig/UserTerminalDriver | 19 | n/a (operating system) | n/a (Dandelion hardware heads and device drivers (disk, floppy, Ethernet, processor, terminal, TTY port)) |
| VMDataImpl | ServicesPilotConfig/ResMemMgr | 20 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| VMDataMapImpl | ServicesPilotConfig/ResMemMgr | 20 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| VMDataUtilities | ServicesPilotConfig/ResMemMgr | 12 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| VMImpl | ServicesPilotConfig/VMDriver | 58 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| VMUtilities | ServicesPilotConfig/VMDriver | 14 | n/a (operating system) | n/a (Pilot virtual memory and real memory management) |
| VolAllocMapImpl | ServicesPilotConfig/FileBasics | 15 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| VolBackingStoreImpl | ServicesPilotConfig/FileBasics | 3 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| VolFileMapImpl | ServicesPilotConfig/FileBasics | 37 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| VolTableImpl | ServicesPilotConfig/FileBasics | 79 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| VolumeImpl | ServicesPilotConfig/FileMgr | 69 | n/a (operating system) | n/a (Pilot file system, volumes and their scavenger (Drongo keeps its store on the host)) |
| XStreamImpl | ServicesPilotConfig/SubCourierConfig | 36 | n/a (operating system) | n/a (client bulk data ("BulkDataTransfer") streams over Courier and SPP) |
| ZoneImpl | ServicesPilotConfig/ResMemMgr | 24 | n/a (operating system) | n/a (Mesa runtime: processes, signals, traps, heaps, zones, strings, sorting) |

## Remote System Administration (2/8)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| GateDispatcher | ServicesBaseConfig/GateService | 17 | src/xns/gap.rs | read (Create: [service K or line K+32000, teletype] goes to the registered service, an unmatched service is serviceNotFound (as Drongo), anything else the default (ECS) handler or unimplemented) |
| GateStreamCourier | ServicesBaseConfig/GateStubConfig | 20 | src/xns/gap.rs | read (GAP argument and result marshalling for client and server; Drongo reads the same forms) |
| GateStreamInstance | ServicesBaseConfig/GateStubConfig | 18 | src/xns/gap.rs | n/a (gate stream plumbing between a session and its Courier connection (Drongo courier::Stream)) |
| GateStreamService | ServicesBaseConfig/GateService | 13 | src/xns/gap.rs | read (exports GAP (program 3) versions 2-3 and dispatches Reset, Create, Delete; Drongo serves the same versions) |
| GateStubImpl | ServicesBaseConfig/GateStubConfig | 22 | src/xns/gap.rs | read (GAP client (Create on another server); Drongo opens no GAP connections) |
| GreeterImpl | GreeterConfig | 14 | src/xns/gap.rs, src/exec | read (takes GAP Creates for the Greeter through GateStream and runs GreeterUserImpl per caller) |
| GreeterMessagesImpl | GreeterConfig | 2 | src/xns/gap.rs, src/exec | read (Greeter's built-in texts; the pattern listing, busy and GAP failure texts are for what Drongo does not build (COVERAGE: Greeter)) |
| GreeterUserImpl | GreeterConfig | 31 | src/xns/gap.rs, src/exec | checked (numbered service-type menu (ITS, Mesa Executive, Services Executive) and choice by number or Quit, as Drongo now does; pattern listing and remote GAP errors read) |

## Server (80/99)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AccessCacheImpl | ServicesBaseConfig/ClientOpsConfig | 27 | src/server.rs | read (per-session cache of up to 16 names and membership answers; Drongo asks its store each time) |
| AccessFloppyImpl | ServicesBaseConfig | 15 | src/server.rs | n/a (floppy drive access) |
| AccessListImpl | ServicesBaseConfig/ClientOpsConfig | 30 | src/server.rs | read (access entry matching part by part (equal or exactly *), then group membership via AccessCacheImpl; pattern validity as fsadm5; Drongo gives the same answers for valid entries) |
| BNodeImpl | ServicesBaseConfig/IndexConfig | 16 | src/volumes.rs | n/a (B-tree pages of the Pilot file store's directory index) |
| BWSMessagesImpl | ServicesBaseConfig/PFConfig | 3 | src/volumes.rs | n/a (product factoring texts (software options, out of scope)) |
| BackstopNubImplNS | ServicesBaseConfig | 4 | src/server.rs | n/a (backstop log writer) |
| CHAndAuthErrorMessagesImpl | ServicesBaseConfig/ServicesErrorConfig | 3 | src/server.rs | read (texts for Clearinghouse and Authentication errors at the Executive; Logon's "Invalid name and password." as Drongo) |
| CourierServerLogWatch | DistSvcConfig/LogConfig | 45 | src/server.rs (log) | checked (Courier program 32 export, dispatcher, procedures 2-6 and the CharsCallBack sender (src/xns/logwatch.rs)) |
| CpuIdleImpl | ServicesBaseConfig/NetMgtServiceConfig | 9 | src/exec (statistics commands) | n/a (processor idle measuring) |
| DMachineTypeHead | ServicesBaseConfig/NetMgtServiceConfig | 4 | src/exec (statistics commands) | n/a (machine type of the hardware) |
| DateImpl | ServicesBaseConfig | 22 | src/server.rs | n/a (date parsing library) |
| DescribePFOptionsImpl | ServicesBaseConfig/ServicesPFSupportConfig | 4 | src/volumes.rs | n/a (software options (out of scope)) |
| DummyPilotClientImpl | ServicesBaseConfig | 2 | src/server.rs | n/a (Pilot client stub) |
| ExtendedStringImpl | ServicesBaseConfig | 10 | src/server.rs | n/a (string library) |
| FSAndVolErrorMessagesImpl | ServicesBaseConfig/ServicesErrorConfig | 3 | src/server.rs | n/a (texts for Pilot file and volume errors) |
| FileOpsAImpl | ServicesBaseConfig/ClientOpsConfig | 67 | src/server.rs | read (Filing operations as JobImpl jobs; structure read, not traced procedure by procedure (Drongo follows SDS p10.v5)) |
| FileOpsBImpl | ServicesBaseConfig/ClientOpsConfig | 68 | src/server.rs | read (Filing operations as JobImpl jobs; structure read, not traced procedure by procedure (Drongo follows SDS p10.v5)) |
| FileOpsCImpl | ServicesBaseConfig/ClientOpsConfig | 27 | src/server.rs | read (Filing session and credentials side (logon via AuthInitiatorImpl, FilingSessionAImpl); structure read, not traced) |
| FilingSessionAImpl | ServicesBaseConfig/LockConfig | 24 | src/server.rs | n/a (local filing sessions over the Pilot file store) |
| FilingSessionBImpl | ServicesBaseConfig/LockConfig | 35 | src/server.rs | n/a (local filing sessions over the Pilot file store) |
| IeeeFloatA | DistSvcConfig/RealImpl | 8 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IeeeFloatB | DistSvcConfig/RealImpl | 8 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IeeeIOA | DistSvcConfig/RealImpl | 6 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IeeeIOB | DistSvcConfig/RealImpl | 9 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IeeeMode | DistSvcConfig/RealImpl | 6 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IeeeUtil | DistSvcConfig/RealImpl | 22 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| IndexAImpl | ServicesBaseConfig/IndexConfig | 19 | src/volumes.rs | n/a (Pilot file store directory index) |
| IndexBImpl | ServicesBaseConfig/IndexConfig | 20 | src/volumes.rs | n/a (Pilot file store directory index) |
| IndexEntryImpl | ServicesBaseConfig/IndexConfig | 18 | src/volumes.rs | n/a (Pilot file store directory index) |
| IndexMgrImpl | ServicesBaseConfig/IndexConfig | 47 | src/volumes.rs | n/a (Pilot file store directory index) |
| JobImpl | ServicesBaseConfig/LockConfig | 56 | src/server.rs | n/a (Pilot file store transactions (jobs)) |
| ListenerImpl | ServicesBaseConfig/NetMgtServiceConfig | 14 | src/exec (statistics commands) | checked (socket 24 WSInfo locate, pilotInfo, xdeInfo, rejects (GlobalView 2.3 WSInfo.mesa layouts; src/xns/wsinfo.rs)) |
| LockImpl | ServicesBaseConfig/LockConfig | 20 | src/server.rs | n/a (Pilot file store locks) |
| LogDisplayImpl | DistSvcConfig/LogConfig | 12 | src/server.rs (log) | read (log by name and LogWatch export (entries 2-4 only)) |
| LogFileImpl | ServicesBaseConfig | 11 | src/server.rs | n/a (server log file on a Pilot volume (Drongo keeps its log in SQLite)) |
| LogImpl | ServicesBaseConfig | 19 | src/server.rs | n/a (server log writer (Drongo keeps its log in SQLite)) |
| MemoryStreamImpl | ServicesBaseConfig | 11 | src/server.rs | n/a (memory stream library) |
| MessageImpl | ServicesBaseConfig/MessageConfig | 15 | src/exec | n/a (loads .messages files) |
| MsgOpsAImpl | ServicesBaseConfig/ServicesErrorConfig | 24 | src/server.rs | n/a (error-to-text library) |
| MsgOpsBImpl | ServicesBaseConfig/ServicesErrorConfig | 32 | src/server.rs | n/a (error-to-text library) |
| MsgOpsCImpl | ServicesBaseConfig/ServicesErrorConfig | 12 | src/server.rs | n/a (error-to-text library) |
| MsgOpsDImpl | ServicesBaseConfig/ServicesErrorConfig | 7 | src/server.rs | n/a (error-to-text library (elapsed time format used by Copy Volume and Scavenge)) |
| MsgOpsMessagesImpl | ServicesBaseConfig/ServicesErrorConfig | 3 | src/server.rs | n/a (error-to-text library texts) |
| NSAddressTranslationImpl | ServicesBaseConfig | 9 | src/server.rs | n/a (network address translation library) |
| NSBackstopCommonImpl | ServicesBaseConfig/SCSKernelConfig | 8 | src/server.rs | n/a (backstop (crash) log; Drongo has none, Show Backstop Log says "No Backstop log exists." as ServerCmdsImpl entry 24) |
| NSBackstopMessagesImpl | ServicesBaseConfig/SCSKernelConfig | 3 | src/server.rs | n/a (backstop texts) |
| NSBackstopUserImpl | ServicesBaseConfig/SCSKernelConfig | 9 | src/server.rs | n/a (backstop log reading) |
| NSHeraldImpl | ServicesBaseConfig | 8 | src/server.rs | read (herald "Series 8000 Network Services. Version"; Drongo names itself (deliberate)) |
| NSSessionImpl | ServicesBaseConfig/SCSComSoftConfig | 42 | src/server.rs | read (Executive session records: creation and last activity times (List Executives)) |
| NetMgtClientImpl | ServicesBaseConfig/NetMgtClientConfig | 4 | src/xns/client.rs | checked (Create program 30 version 0; poll call) |
| NetMgtServiceImplA | ServicesBaseConfig/NetMgtServiceConfig | 19 | src/exec (statistics commands) | checked (Courier program 30 v0 export and dispatcher table) |
| NetMgtServiceImplB | ServicesBaseConfig/NetMgtServiceConfig | 13 | src/exec (statistics commands) | read (procedures 1 and 2 served; 3, 6-8, 13, 14, 18 not) |
| NetMgtServiceImplC | ServicesBaseConfig/NetMgtServiceConfig | 12 | src/exec (statistics commands) | read (procedures 15-17 (program load), 8010 only; not served) |
| NetMgtServiceImplD | ServicesBaseConfig/NetMgtServiceConfig | 19 | src/exec (statistics commands) | checked (procedures 21-24 served; 10-12 reports read, not served) |
| NetMgtServiceImplE | ServicesBaseConfig/NetMgtServiceConfig | 10 | src/exec (statistics commands) | checked (procedures 21-24 (netmgt tests)) |
| NetMgtServiceSupportImpl | ServicesBaseConfig/NetMgtServiceConfig | 9 | src/exec (statistics commands) | read (support for program 30) |
| NetMgtSupport | ServicesBaseConfig/NetMgtServiceConfig | 34 | src/exec (statistics commands) | checked (result descriptions) |
| OptionFileImpl | ServicesBaseConfig/PFConfig | 17 | src/volumes.rs | n/a (software options (out of scope)) |
| OptionFileTextImpl | ServicesBaseConfig/PFConfig | 27 | src/volumes.rs | n/a (software options (out of scope)) |
| PilotErrorMessagesImpl | ServicesBaseConfig/ServicesErrorConfig | 3 | src/server.rs | n/a (texts for Pilot errors) |
| ProductFactoringAImpl | ServicesBaseConfig/PFConfig | 20 | src/volumes.rs | n/a (software options (out of scope)) |
| ProductFactoringBImpl | ServicesBaseConfig/PFConfig | 25 | src/volumes.rs | n/a (software options (out of scope)) |
| ProductFactoringCImpl | ServicesBaseConfig/PFConfig | 12 | src/volumes.rs | n/a (software options (out of scope)) |
| ProductFactoringDImpl | ServicesBaseConfig/PFConfig | 13 | src/volumes.rs | n/a (software options (out of scope)) |
| RealControl | DistSvcConfig/RealImpl | 18 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| RealFnsImpl | DistSvcConfig/RealImpl | 17 | n/a (Mesa floating point) | n/a (Mesa floating point) |
| SCSMsgsImpl | ServicesBaseConfig/SCSKernelConfig | 6 | src/server.rs | n/a (holds the message table handles) |
| SegmentOpsImpl | ServicesBaseConfig/ClientOpsConfig | 43 | src/server.rs | n/a (Pilot file store segments) |
| SelfRegImpl | ServicesBaseConfig/SelfRegConfig | 43 | src/server.rs (register_server) | read (self-registered properties: 4, 10066, 8, own property with description) |
| SelfRegMessagesImpl | ServicesBaseConfig/SelfRegConfig | 3 | src/server.rs (register_server) | read (self-registration texts (entry exists, overwrite?, updated); Drongo registers itself without asking) |
| ServerInfoImpl | ServicesBaseConfig/NetMgtClientConfig | 20 | src/xns/client.rs | read (client of 1-8, 18, 21-24) |
| ServerLogImpl | DistSvcConfig/LogConfig | 20 | src/server.rs (log) | read (log file format, logging on/off, observers and start pages (LogWatch)) |
| ServerLogWatchImpl | DistSvcConfig/LogConfig | 8 | src/server.rs (log) | read (activity-character watchers (LogWatch kind 1; Drongo writes none)) |
| ServiceDomainNamesImpl | ServicesBaseConfig/MessageConfig | 1 | src/exec | n/a (message domain names) |
| ServicesErrorImpl | ServicesBaseConfig/ServicesErrorConfig | 9 | src/server.rs | n/a (error-to-text dispatch) |
| ServicesPFConverterImpl | ServicesBaseConfig/PFConfig | 3 | src/volumes.rs | n/a (software options (out of scope)) |
| ServicesPFSupportImpl | ServicesBaseConfig/ServicesPFSupportConfig | 26 | src/volumes.rs | n/a (software options (out of scope)) |
| ServicesPFSupportMessagesImpl | ServicesBaseConfig/ServicesPFSupportConfig | 5 | src/volumes.rs | n/a (software options (out of scope)) |
| StableDataImpl | ServicesBaseConfig/UserProfileConfig | 16 | src/prefix/profile.rs | n/a (profile storage on the Pilot volume (Show/Change Profile compared through UserProfileNSExecEditorImpl)) |
| StartIncludedBcds | StartServiceBcds | 4 | src/server.rs | n/a (starts the bound configurations) |
| StartThem | StartServiceBcds | 2 | src/server.rs | n/a (starts the bound configurations) |
| StreamOpsAImpl | ServicesBaseConfig/ClientOpsConfig | 59 | src/server.rs | n/a (Pilot file store byte streams) |
| StreamOpsBImpl | ServicesBaseConfig/ClientOpsConfig | 47 | src/server.rs | n/a (Pilot file store byte streams) |
| TextInputImpl | ServicesBaseConfig/SCSKernelConfig | 61 | src/server.rs | read (echo stars (4e42768); Confirm (entry 51/21): Y or N offered or none; (More) is NSTTYB's) |
| TextInputMessagesImpl | ServicesBaseConfig/SCSKernelConfig | 3 | src/server.rs | read (prompt texts ((More), Y/N, Enter choice number, Invalid Choices, name limits) as Drongo) |
| TurnOnMPUsageDisplay | ServicesBaseConfig/NetMgtServiceConfig | 1 | src/exec (statistics commands) | n/a (maintenance panel usage display) |
| UserProfileImpl | ServicesBaseConfig/UserProfileConfig | 48 | src/prefix/profile.rs | n/a (profile storage (sections, entries, values)) |
| UserProfileStableDataImpl | ServicesBaseConfig/UserProfileConfig | 17 | src/prefix/profile.rs | n/a (profile storage) |
| UserProfileTextImpl | ServicesBaseConfig/UserProfileConfig | 23 | src/prefix/profile.rs | n/a (profile file text form) |
| VolumeOpsImpl | ServicesBaseConfig/ClientOpsConfig | 42 | src/server.rs | n/a (Pilot file store volume operations) |
| XComSoftMessageImpl | ServicesBaseConfig/SCSKernelConfig | 5 | src/server.rs | n/a (date and time texts (XComSoft.Messages; Drongo's format.rs uses them)) |
| XFormatImpl | ServicesBaseConfig/BWSComSoftConfig | 34 | src/server.rs | n/a (format library (entry 21 writes n blanks, entry 4 n new lines)) |
| XMessageImpl | ServicesBaseConfig/SCSKernelConfig | 16 | src/server.rs | n/a (message table lookup) |
| XStringCompareImpl | ServicesBaseConfig/BWSComSoftConfig | 24 | src/server.rs | n/a (string library) |
| XStringCourierImpl | ServicesBaseConfig/BWSComSoftConfig | 4 | src/server.rs | n/a (string library) |
| XStringImplA | ServicesBaseConfig/BWSComSoftConfig | 33 | src/server.rs | n/a (string library) |
| XStringImplB | ServicesBaseConfig/BWSComSoftConfig | 23 | src/server.rs | n/a (string library) |
| XTimeImpl | ServicesBaseConfig/BWSComSoftConfig | 12 | src/server.rs | n/a (time format library) |
| XTimeImplB | ServicesBaseConfig/BWSComSoftConfig | 27 | src/server.rs | n/a (time format library) |

## Server Monitor (6/12)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| AsynMessagesImpl | SMServiceConfig/ServerMonitorConfig | 16 | none yet | read (exports Courier program 34 (events, immediate notices; not built)) |
| SMEventsIRSImpl | SMServiceConfig | 3 | none yet | read (IRS event record (19 words); field meanings inferred) |
| SMFunXMessagesImpl | SMServiceConfig/ServerMonitorConfig | 4 | none yet | read (Server Monitor texts; those Drongo shows are from SMS.messages) |
| SMOperatorImpl | SMServiceConfig/SMOperatorConfig | 68 | none yet | read (commands and prompts from SMS.messages (Drongo sms)) |
| SMOperatorSupport | SMServiceConfig/SMOperatorConfig | 31 | none yet | checked (name-length messages say the kind of name (Server, User, Workstation) as Drongo now does; error table read) |
| SMSPFImpl | SMServiceConfig/SMOperatorConfig | 16 | none yet | n/a (Server Monitor software option (out of scope)) |
| SMXMessagesImplA | SMServiceConfig/SMOperatorConfig | 4 | none yet | read (Server Monitor texts) |
| SMXMessagesImplB | SMServiceConfig/SMOperatorConfig | 2 | none yet | read (Server Monitor texts) |
| ServerMonitorImpl | SMServiceConfig/ServerMonitorConfig | 50 | none yet | checked (poll by Network Management procedure 1; poll states (entry 23); Last restart) |
| ServerMonitorNotify | SMServiceConfig/ServerMonitorConfig | 16 | none yet | checked (IRS event notice lines (src/xns/esr.rs tests)) |
| ServerMonitorSDF | ServerMonitorSDF | 2 | none yet | n/a (service descriptor file) |
| ServerMonitorSupport | SMServiceConfig/ServerMonitorConfig | 14 | none yet | n/a (Courier descriptions of the Server Monitor records for its database and backup (Drongo keeps sms/config.db)) |

## Test (12/22)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| CIUTestImpl | DiagnosticsConfig | 7 | src/exec/test.rs | n/a (CIU hardware test) |
| DiagClient | DiagnosticsConfig/CommDiagClient | 28 | src/exec/test.rs | read (program 51 decoded; not served) |
| DiagDescriptions | DiagnosticsConfig/CommDiagClient | 22 | src/exec/test.rs | read (Courier descriptions of programs 50 and 51 (see DiagServer)) |
| DiagDescriptions | DiagnosticsConfig/CommDiagServer | 22 | src/exec/test.rs | read (Courier descriptions of programs 50 and 51 (see DiagServer)) |
| DiagMessageImplA | DiagnosticsConfig | 9 | src/exec/test.rs | read (Test texts; List Servers' "Press Break key to cancel." added) |
| DiagMessageImplB | DiagnosticsConfig | 4 | src/exec/test.rs | n/a (floppy test texts) |
| DiagSDF | DiagnosticsConfig | 3 | src/exec/test.rs | n/a (service descriptor file) |
| DiagServer | DiagnosticsConfig/CommDiagServer | 24 | src/exec/test.rs | read (program 50 decoded; not served) |
| DiagnosticsImpl | DiagnosticsConfig | 17 | src/exec/test.rs | read (Test commands registered; Terminal is Drongos) |
| DialerTestImpl | DiagnosticsConfig | 5 | src/exec/test.rs | n/a (dialer hardware test) |
| EchoTestImpl | DiagnosticsConfig | 22 | src/exec/test.rs | read (questions as Drongo asks them (checked earlier); result lines use DiagnosticsImpl.16 layout but their texts were not decoded) |
| EtherDiagEchoImpl | DiagnosticsConfig/CommDiagServer | 20 | src/exec/test.rs | read (echo test and Ethernet statistics workers) |
| FloppyOnlineDiagnosticsImpl | DiagnosticsConfig/OnlineDiagnosticsConfig | 46 | src/exec/test.rs | n/a (floppy hardware diagnostics) |
| FloppyTestImpl | DiagnosticsConfig | 15 | src/exec/test.rs | n/a (floppy hardware test) |
| FloppyTestSupportImpl | DiagnosticsConfig | 5 | src/exec/test.rs | n/a (floppy hardware test) |
| ListNetworkServersImpl | DiagnosticsConfig | 3 | src/exec/test.rs | read (Clearinghouse enumeration of servers with address and description, as Drongo List Servers) |
| ListServersImpl | DiagnosticsConfig | 8 | src/exec/test.rs | checked ("Press Break key to cancel." then "Enquiring Network Servers from Clearinghouse..." (entry 2; exec::test tests)) |
| OnlineKeyboardDiscriptionsImpl | DiagnosticsConfig/OnlineDiagnosticsConfig | 1 | src/exec/test.rs | n/a (keyboard hardware test) |
| OnlineKeyboardDisplayDiagImpl | DiagnosticsConfig/OnlineDiagnosticsConfig | 16 | src/exec/test.rs | n/a (keyboard and display hardware test) |
| RS232CDiagnosticImpl | DiagnosticsConfig/CommDiagServer | 22 | src/exec/test.rs | read (RS-232-C and dialer tests; no hardware) |
| RS232CTestImpl | DiagnosticsConfig | 24 | src/exec/test.rs | n/a (RS-232-C hardware test) |
| ShowEtherStatImpl | DiagnosticsConfig | 13 | src/exec/test.rs | checked (heading, elapsed time, count lines (number in 10 columns, 12 blanks, name), only non-zero counters, rates only for increments, Reset shows the increment first) |

## Time (2/3)

| Module | Configuration | Entries | Drongo | Status |
|---|---|---|---|---|
| TimeServerClockImpl | ServicesBaseConfig/NSTimeServerImpl | 23 | src/time.rs, src/lib.rs | read (tolerance from ErrorInternal; surveyor not served (Drongo uses the host clock)) |
| TimeServerImpl | ServicesBaseConfig/NSTimeServerImpl | 30 | src/time.rs, src/lib.rs | checked (response fields and order; wedged before 1968; packet types (SDS 14 GVDS)) |
| TimeServerLogDummy | ServicesBaseConfig/NSTimeServerImpl | 8 | src/time.rs, src/lib.rs | n/a (seven empty logging procedures) |

