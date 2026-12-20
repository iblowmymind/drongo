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
| CHAdminBImpl | 19 | read (locked add of organizations and domains, sibling-domain copy and local destroy (replication); n/a to a single server) |
| CHAdminDataImpl | 5 | n/a (server name and expunging flag kept in the CH profile; Drongo keeps its own configuration) |
| CHAntiEntropyImpl | 50 | n/a (replica reconciliation (checksums, global timestamps); Drongo keeps one replica per domain by design) |
| CHDBImpl | 40 | n/a (in-memory index of the object store (name hashes, keys, entry cache, domain and organization tables); Drongo uses SQLite) |
| CHDBRestart | 9 | n/a (database restart: version check (no downgrade), scavenging dead, duplicate and invalid objects) |
| CHDomainAccessImpl | 26 | read (lookup/enumerate/update/insert with retries; GetReturnCode not-found codes as Drongo for local domains; WrongServer never arises (no glue)) |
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
| CHTimeImpl | 16 | n/a (update timestamps [GMT, host, sequence] for replication, zombie discard; Drongo keeps no timestamps) |
| ChSvcAddOrChangeMisc | 16 | read (Add Alias/Service/Workstation/Server, Change Workstation, Change Password (UserOk compares the name with the server's own)) |
| ChSvcAddOrChangeUser | 11 | read (Add/Change User; lastNameIndex where the last word starts, as Drongo) |
| ChSvcAuthGlossImpl | 3 | read (Executive text for Authentication call and authentication problems) |
| ChSvcAuthMessagesFileImpl | 0 | n/a (reads the Authentication message file (no procedures)) |
| ChSvcBackup | 24 | read (Backup and Restore to a file service, two versions kept, as Drongo) |
| ChSvcDatabase | 34 | checked (Add Domain: organization password from MakePassword, creator administers the new organization and domain) |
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

## Distributed Services Common Software (6/74)

| Module | Procedures | Status |
|---|---|---|
| CompactorImpl | 29 | **open** |
| FileCommon | 2 | **open** |
| InbasketCourierImpl | 68 | **open** |
| InbasketImpl | 15 | **open** |
| InbasketOldCourierImpl | 21 | checked (Inbasket 1 layouts, List stream) |
| InbasketOldServerImpl | 52 | checked (Inbasket 1 served (src/xns/mail/old.rs)) |
| InbasketServerImpl | 82 | **open** |
| LKAMImpl | 28 | **open** |
| LogDisplayImpl | 10 | read (log by name and LogWatch export (entries 2-4 only)) |
| MCHBitmapImpl | 6 | **open** |
| MCHVolumeImpl | 24 | **open** |
| MGWCHImplA | 29 | **open** |
| MGWCHImplB | 30 | **open** |
| MGWControlImplA | 7 | **open** |
| MGWDescriptionsImpl | 19 | **open** |
| MGWUtilitiesImpl | 3 | **open** |
| MSBackDoorImpl | 4 | **open** |
| MSBackupImpl | 41 | **open** |
| MSBucketsImpl | 24 | **open** |
| MSCommandExtrasImpl | 14 | **open** |
| MSExtInterfaceImpl | 103 | **open** |
| MSFormatConversionImplA | 0 | read (old message to new (crate::mail::old::to_new)) |
| MSFormatConversionImplB | 0 | read (new message to old; forwarded headings and report texts not done) |
| MSFormatConversionImplC | 0 | **open** |
| MSFormatConversionImplD | 0 | **open** |
| MSHeapScavenger | 16 | **open** |
| MSHelpImpl | 22 | **open** |
| MSInterserverBCImpl | 34 | **open** |
| MSInterserverCourierImpl | 0 | **open** |
| MSInterserverImpl | 45 | **open** |
| MSLookupsImpl | 51 | **open** |
| MSMessageMgtImpl | 39 | **open** |
| MSMsgsImpl | 9 | **open** |
| MSNetMgtCourierImpl | 75 | read (program 135 v2 layouts recorded (SDS 14 GVDS); not served (no client)) |
| MSPolicyImpl | 53 | checked (willingness formula (Drongo at no load)) |
| MSQueueImpl | 37 | **open** |
| MSQueueReaderImpl | 41 | **open** |
| MSRestartImpl | 77 | **open** |
| MSScavengeImpl | 6 | **open** |
| MSServerCacheImpl | 15 | **open** |
| MSSiteCacheImpl | 30 | **open** |
| MSSiteCacheInternalImpl | 0 | **open** |
| MSStatsImpl | 7 | **open** |
| MTBCImpl | 22 | checked (MailTransport 4 served (src/xns/mail/old.rs)) |
| MailCommonCourierImpl | 31 | **open** |
| MailErrorsForBCImpl | 192 | **open** |
| MailFormatImpl | 54 | **open** |
| MailGatewayImpl | 47 | **open** |
| MailServerDispatcherImpl | 0 | **open** |
| MailStreamImpl | 40 | **open** |
| MailStubDispatcherImpl | 16 | **open** |
| MailTransportCourierImpl | 0 | **open** |
| MailTransportEnvelopeFormatImpl | 0 | **open** |
| MailTransportImpl | 43 | **open** |
| MailTransportServerImpl | 0 | checked (procedures, ServerPoll, MailPoll asks only for the slot) |
| MailTransportServerInternalImpl | 0 | **open** |
| MailboxImpl | 77 | **open** |
| MailboxMgrImpl | 51 | checked (ActOnACL: owner, alias, group members) |
| NSFileSystem | 36 | **open** |
| ObjectDirImpl | 20 | **open** |
| RNameImpl | 46 | **open** |
| Reader | 11 | **open** |
| ReaderAlloc | 14 | **open** |
| SharedKeysKeysImpl | 0 | **open** |
| StableStorageImpl | 25 | **open** |
| StableStorageRestart | 11 | **open** |
| VMCacheMgr | 22 | **open** |
| VMCacheOps | 21 | **open** |
| VMControl | 2 | **open** |
| VMFile | 29 | **open** |
| VMPageMgr | 3 | **open** |
| VMPageOps | 8 | **open** |
| Writer | 29 | **open** |
| XPatternsImpl | 4 | **open** |

## Mail Service (0/1)

| Module | Procedures | Status |
|---|---|---|
| MSStarter | 0 | **open** |

## Network Initialization Utility (0/3)

| Module | Procedures | Status |
|---|---|---|
| GenesisUtilImpl | 13 | **open** |
| GenesisUtilMessagesFileImpl | 0 | **open** |
| GenesisUtilWinImpl | 10 | **open** |

## Print Service (2/38)

| Module | Procedures | Status |
|---|---|---|
| CheckAlpineFileImpl | 2 | **open** |
| ForLocalPrinting | 1 | **open** |
| NSPrintCourierServerImpl | 0 | checked (Printing 3 dispatcher (procedures 0-3), NSPrintError mapping) |
| NSPrintCourierUtilityImpl | 0 | read (Courier descriptions of the Printing 3 arguments and results: same layout as Printing3.cr; enums unchecked) |
| NSPrintImpl | 28 | checked (Print (client limit 10, priority, options onto the job, error mapping), GetPrinterProperties, GetPrinterStatus, GetPrintRequestStatus status and messages) |
| NSPrintMessagesFileImpl | 0 | read (loads the "XNS Printing Protocol" message domain (NSPrint.3.2g texts used by NSPrintImpl)) |
| PSChoicesImpl | 26 | **open** |
| PSCommandAImpl | 21 | **open** |
| PSCommandBImpl | 31 | **open** |
| PSCommandCImpl | 14 | **open** |
| PSCommandDImpl | 23 | **open** |
| PSCommandEImpl | 24 | **open** |
| PSDataImpl | 9 | **open** |
| PSExecAImpl | 30 | **open** |
| PSExecCImpl | 30 | **open** |
| PSExecClientDataImpl | 3 | **open** |
| PSExecContextImpl | 6 | **open** |
| PSExecDImpl | 24 | **open** |
| PSExecEImpl | 40 | **open** |
| PSExecHelpImpl | 1 | **open** |
| PSExecHelpMessagesFileImpl | 0 | **open** |
| PSExecInitImpl | 14 | **open** |
| PSExecInitializeImpl | 6 | **open** |
| PSExecLockImpl | 8 | **open** |
| PSExecMessagesFileImpl | 5 | **open** |
| PSExecMsgUtilitiesImpl | 6 | **open** |
| PSExecStatusImpl | 17 | **open** |
| PSExecSvcProfileImpl | 14 | **open** |
| PSExecSwapSpaceMonitorImpl | 0 | **open** |
| PSExecTestPatternImpl | 10 | **open** |
| PSStatusWatcherImpl | 9 | **open** |
| PSSvcDefsImpl | 17 | **open** |
| PSSvcProfileImpl | 15 | **open** |
| PSSvcUtilitiesImpl | 31 | **open** |
| SEUIApplicationFolderImpl | 0 | **open** |
| StatusHandlerMessagesFileImpl | 0 | **open** |
| StatusHandlerMsgUtilityImpl | 0 | **open** |
| StatusQueueImpl | 21 | **open** |

## SE Core (0/31)

| Module | Procedures | Status |
|---|---|---|
| CoreMessageFileImpl | 3 | **open** |
| LogWatch1ClientImpl | 4 | **open** |
| LogWatch1Description | 15 | **open** |
| LogWindowImpl | 30 | **open** |
| NSClientTableImpl | 48 | **open** |
| NSDeviceDescription | 60 | **open** |
| NSDeviceImpl | 14 | **open** |
| NSDeviceObjectImpl | 55 | **open** |
| NSDeviceServerStubImpl | 17 | **open** |
| NSDeviceTableImpl | 27 | **open** |
| NSExecImpl | 31 | **open** |
| NSProfileImpl | 3 | **open** |
| NSUtilityImpl | 32 | **open** |
| NSVerbsMsgFileImpl | 3 | **open** |
| SCDataImpl | 7 | **open** |
| SCImpl | 61 | **open** |
| SCMessageFileImpl | 3 | **open** |
| SESharedKeysImpl | 0 | **open** |
| SelfRegImpl | 22 | read (self-registered properties: 4, 10066, 8, own property with description) |
| SendMsg2DescImpl | 4 | **open** |
| SendMsgClient2Impl | 14 | **open** |
| SendMsgClientImpl | 14 | **open** |
| SendMsgDescImpl | 4 | **open** |
| ServerCharWatchImpl | 24 | **open** |
| ServerLogImpl | 40 | read (log file format, logging on/off, observers and start pages (LogWatch)) |
| StartTimeoutCacheImpl | 0 | **open** |
| SvsLogWatch1Description | 0 | **open** |
| SvsLogWatch1Impl | 8 | **open** |
| SvsLogWatch1ServerImpl | 9 | **open** |
| TextIOImpl | 33 | **open** |
| XStringUtilityImpl | 2 | **open** |

## Time Service (1/4)

| Module | Procedures | Status |
|---|---|---|
| TimeServerClockImpl | 41 | read (tolerance from ErrorInternal; surveyor not served (Drongo uses the host clock)) |
| TimeServerImpl | 43 | checked (response fields and order; wedged before 1968; packet types (SDS 14 GVDS)) |
| TimeServerLogDummy | 7 | **open** |
| TimeServerMessagesImpl | 3 | **open** |

## Time Service Adjust Time Tool (0/2)

| Module | Procedures | Status |
|---|---|---|
| AdjustTimeToolImpl | 16 | **open** |
| AdjustTimeToolMsgFileImpl | 0 | **open** |
