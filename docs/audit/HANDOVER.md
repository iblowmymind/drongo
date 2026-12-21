# Code audit handover (2026-12-20)

What the code audit of Drongo against the real Services code has done, what is left, and where
everything it used lives. Read with `docs/COVERAGE.md` (the ledger: every row says checked, read,
done, missing or open) and the other notes in `docs/audit/`.

## Goal and rules

- Every behaviour, protocol, procedure, error and timing of every Drongo service is checked at code
  level against Services 11.2 (Mesa floppies), SDS 12 and SDS 14 (GVDS GlobalView apps and the
  SCSX UNIX file server), the PARC archive and the GlobalView 2.3 sources, then fixed with a test
  that fails without the fix, and recorded in `docs/COVERAGE.md`.
- Keep compatibility with older clients (Filing 4, older Clearinghouse property numbers, Auth v1).
- Out of scope: Services software options (licensing keys). Never copy the SDS file server's
  master-key backdoor (a simple verifier of the single word 0x0F0F gives local admin).
- Also deliberately not copied from SDS: filter type `none` evaluating TRUE, List count overrun
  with depth > 1, ChangeControls with an invalid lock setting the timeout, the 3 s lock-retry sleeps.
- **Never implement the organization password** (owner, 2026-12-20): SDS 14 checks a password
  derived from a new organization's name in Add Domain; Drongo does not, and must not, ask for,
  derive, set or check one.

## Where the audit stopped (2026-12-20, 17:20 UTC)
- On main (e5ec04e): everything through the second sweep: GVDS, Filing 5/4, Print, Time, Mail,
  Executive, Services 11.2 CH/Mail/Time/Executive/Server/Comm Server/Librarian, SDS programs. Counts in
  docs/audit/GAPS.md and docs/coverage/*.md (statuses in docs/coverage/status.tsv).
- Not merged, pushed for review: `claude/audit-sweep-rest` (5 commits: Greeter menu, Show Ethernet
  Statistics, Server Monitor name errors, List Volumes layout, floppy/FileOps coverage; tested by its
  worker) and `claude/audit-sweep-net` (5 tested commits: Error Protocol, bad checksums dropped,
  Courier version reject, Error Protocol ending SPP/PEX, Pilot coverage; plus a last WIP commit of
  unfinished edits). Rebase each on main, rerun clippy and tests, then merge.
- Next: the ~50 open Services 11.2 modules those branches don't close; then build what is only
  "read" (GAPS.md section 3: Filing 2 and 3, Mail Service mailbox texts, Run Service "Normal startup?",
  CHS-context CIU/3270/RS232C commands, program 142/135/49/50/35). The sweep brief used for workers
  is kept in /mnt/project-files/audit-handoff/sweep-brief.md.

## State

All audit commits are on main (up to e9f59b5), plus the owner's mail fixes 108ece9 and 83c6fac.
Done in this pass, latest first:

- Inbasket: deletions are kept per session and made permanent at MakePermanent or Logoff (83c6fac; procedure 9 is MakePermanent with a Session, GetSize with a name and credentials);
  ChangeBodyPartsStatus deletes, RetrieveEnvelopes past the end answers an empty envelope (108ece9).
  Checked against `Inbasket2.cr` and SDS 14 `RetrieveEnvelope`.
- Filing 4 Serialize writes version 2 with Filing 4 attributes (sizes in pages), and version 2 files
  deserialize through Filing 4's form (e9f59b5). SDS `GetSerInterpretedAttributes` lists:
  v3 = [19, 23, 0, 2, 3, 16, 5, 9, 17], v2 = [19, 23, 0, 2, 3, 5, 9, 16, 26, 27, 17], directories
  add [1, 20, 11, 28].
- Interpress font masters whose character masks are an encrypted "Xerox/LCE" sequence (type 14)
  report `Error::Encrypted` and still install from a floppy; printing falls back with a warning
  (6567f29). 47 of 85 GVX CD type-4499 masters are encrypted; list in
  `/mnt/project-files/audit-handoff/gvx-ip-fonts-encryption.tsv`.
- Mail interserver (program 126) forwarded stream, SLName and stored message layout written down in
  `docs/audit/mail-interserver.md` (ecd60d2). Not served yet.
- Earlier: Filing 4/5 procedure by procedure vs SDS p10.v4/p10.v5/fsadm5 (`docs/audit/filing.md`),
  deserialize keeps modifiedOn, host error mapping, Auth times and key rules, CH argument-before-rights
  order, Time before 1968, Librarian and Adobe services, Executive line editor and prompts.

## Continued 2026-12-20 (branch `claude/audit-mail-format`)

- 1 done: old clients' Note as `ConvertBodyParts` builds it (every note, 8000 characters,
  "[...]." once per cause) and forwarded headings as `AppendForwardedMessagesToNote` and
  `FormatForwardedHeader` write them. Open: the Mail Service message file's words (not on the
  CDs), the "Undeliverable Mail" default subject's condition.
- 2 mostly done: program 126 served (QueryUp, SendCacheFlush, RemoteCreateMailbox, version 3
  ForwardMessage delivered here); procedure numbers corrected (2 Forward, 3 RemoteCreate). Open:
  version 2 ForwardMessage's arguments, and Drongo sending to another Mail Service
  (`MSQueueReader`, `ForwardMsg`). See `docs/audit/mail-interserver.md`.
- Sources: the five archives that fit the 11 MB limit were fetched from the Dunnock & Drongo
  project Library (`audit-handoff/`); `decomp-svc11-sds12-sds14.tgz` and `xde5-projmgmt.tgz` are
  too big to fetch that way.

## What is left

In the order I would do them (mail first, since GlobalView uses it now):

1. **MSFormatConversionImplB**: forwarded headings and report texts (how the Mail Service rewrites
   a message it forwards or reports on). Source: GVDS Common Software, `MSFormatConversionImplB`.
2. **Mail interserver (126) send and accept.** *Read and served 2026-12-20 (branch
   `claude/audit-wt-mail`):* SLInfo's fourth field is a MessageID (Drongo read a Recipient there
   and would have refused a real server's ForwardMessage); RemoteCreateMailbox answers as
   `Mailbox.RemoteCreateMailbox` (item 14, not `ValidateMailbox`); version 2 ForwardMessage's
   arguments decoded and answered 10/22, its stream still refused; `MSQueueReader` routing,
   `ForwardMsg` and the version 2 fallback recorded. Open: version 2's stream needs `XStreamImpl`'s
   segment framing (Services 11.2 MailStubConfig); Drongo sending to another Mail Service is not
   built (routing, a forward queue, a sender, the server's own credentials, and a shared
   Clearinghouse to test two servers); the result enumerations' names. See
   `docs/audit/mail-interserver.md`.
3. **Print**: password release key, medium check, printing instructions (GVDS Print,
   `PSExecutive*.messages`, `PSCommandEImpl`). Optional: use an encrypted font's clear
   character metrics for the fallback face's spacing (offered, not answered).
4. **File Service**: Deserialize field by field against SDS `deserialize_main_file` (merges the bulk
   attributes over the modification defaults, then the override attributes). Streaming >64 MiB on
   Retrieve/Deserialize/ReplaceBytes is Network services' item (see project memory). *Done 2026-12-20: filed by/on, positions inside the tree, a data file's children.*
5. **Authentication**: badKey for weak strong keys (check SDS/GVDS Auth key rules). *Done 2026-12-20: even-parity byte is badKey, before the Clearinghouse is asked.*
6. **Clearinghouse**: CHReader details, internal procedures, `CHPolicyImpl`, replication between
   servers; compare `Clearinghouse3_*` in scsx `Register` procedure by procedure. *Done 2026-12-20: compared against CHOps3; IsMember of an item is FALSE; CHPolicy limits read, not copied; replication recorded, not served.*
7. **Network management**: program 142 (CH, `CHNetMgtServerImpl`), 135 (Mail, `MSNetMgtCourierImpl`; *layouts of every procedure recorded in COVERAGE 2026-12-20, not served*),
   the rest of program 30 (Drongo serves 1 and 2), 35 (`TomPImpl`).
8. **LogWatch** (program 32, GVDS native p32.v1), **ESR** (139/140, ESRConfig), **Server Monitor**
   (34) procedures. *LogWatch done 2026-12-20: decoded from Services 11.2's `CourierServerLogWatch`
   and `ServerLogImpl` and served (src/xns/logwatch.rs); what is left open is in COVERAGE.*
9. **ECS**: host procedures, SNA/BSC statistics; `siemens9750HostData` layout. *The layout is in
   ECServiceConfig (SiemensHostSvcUtilitiesImpl), not scsx, which has no Clearinghouse properties or
   Siemens code. Done 2026-12-20: every family's Add, Change, Delete, List, Assign, Start and Stop read
   and followed (Delete and Change choose the host from the list, List is "name   description", the
   later families' XID and buffer prompts and Start/Stop words, quiescing), the Fujitsu-family
   registration (types 10029-10032, property 60 in ibm3270HostData's layout), Verify (IBM and Siemens
   hosts only), 20002/20003 and Show RS232C Port Statistics. The labelled controller layout is Describe
   RS232C Port's, not List's. Still open: whether the Fujitsu-family ports are bit-synchronous or BSC
   (set inside RS232CCommon's AskPortInfo, not found), 20103, Describe's IBM and Fujitsu-family default
   hosts, Rename Service.*
10. **49** remote line monitor, **50/51** diagnostics, the time surveyor, Services 11 Executive texts
    and prompt help where only manual words are used.
11. Cannot be done (no code anywhere): X.400 gateway commands, 850/860 Memorywriter, FPS
    formatting, SNA/X.25, IRS/RBS/ITS internals (manual-sourced).

## Where the sources are

The container's `/home/user/ref` is gone with the container. Everything needed is in project files
`/mnt/project-files/audit-handoff/` (see its `README.md`):

- `decomp-svc11-sds12-sds14.tgz`: mesatools info/dis of Services 11.2 BCDs, gvxtranslate C of SDS.
- `ghidra/dec14-gvds.tgz`: GVDS SDS 14 decompiled, interface calls named (`elfN.r.c`); tools also in
  `tools/gvds/` (how-to `docs/audit/gvds.md`; Ghidra 11.4.2 headless).
- `gvds-carved-sds12-sds14.tgz`, `gvds-messages/`: carved objects and Print/Services message texts.
- `fsdec-scsx-file-server.tgz`: SDS file server p10.v5/p10.v4/fsadm5 decompiled (SPARC `unimp`
  words patched to nop first, `notes.md` has the findings).
- `sds14-c-and-txt.tgz`, `svc11-binaries-and-messages.tgz`, `xde5-projmgmt.tgz`.
- Scripts: `ann.py` (objdump with strings), `dn.sh`/`st.sh`
  (Dunnock harness for the live Services 11.2 server), `regionstr.py`, `dmk2imd.py`, `xprobe.py`.
- GlobalView 2.3 Mesa sources: the owner's `fx_sources.zip` (CR line ends; `tr '\r' '\n'`).
  Courier client notes: APilot `Courier.mesa`; Filing client `AServices/NSFileCourierClientImpl`.
- PARC archive `.cr` files: Inbasket2, MailTransport5, MailFormat3, Filing5, Printing3, CHOps3,
  Adobe2 (`<dir>/.index.html`, files `<name>%21<v>`).
- Original media: bitsavers `bits/Xerox/Services/Services_11.2_imd.zip`,
  `bits/Xerox/XSoft/GVX/` (SDS 14 ISO, GVX 1.0 ISO with p10.v4/p10.v5 and InterpressPrinterFonts).

## Reading tips

- GVX Courier notes by byte offset: +8 site, +0x10 CARDINAL, +0x18 enumeration, +0x1c LONG
  CARDINAL, +0x24 BOOLEAN, +0x28 record, +0x2c choice tag, +0x38 bytes, +0x3c sequence, +0x44
  disjoint data. Interface item k = offset/4 - 4.
- Services 11.2 Mesa has no symbols: find the module in GVDS SDS 14 (named) first, then confirm in
  the BCD. Mesa GMT = Xerox seconds; 0x7E059280 is the 1968 epoch.
- CH internal result codes map to Courier problems by range (1-5, 70 CallError; 10-16 Argument;
  20-21 Property; 30-33 Update; 50 WrongServer; 60-65 Auth).
- Checks before each commit: `cargo clippy --all-targets -- -D warnings`, `cargo test --lib --bins`.
