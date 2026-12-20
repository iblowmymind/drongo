# Mail interserver (Courier program 126): what SDS 14 GVDS does

Services 11.2 exports program 126 versions 2-3 (`MSInterserverImpl`, DistSvcConfig). SDS 14's
GVDS Distributed Services Common Software (elf2) has it with names: `MSInterserverImpl`
(server and client), `MSInterserverCourierImpl` (version 3 descriptions) and
`MSInterserverBCImpl` (version 2, "BC" for older servers: `ForwardMsgToOldServer`,
`QueryUpOldServer`, `ReceiveForwardedMsg`). Drongo does not serve it yet; this is what has been
read so far, for building it.

## Version 3 (`MSInterserverCourierImpl`)

`Dispatcher` (`MSInterserverImpl` P720) takes version 3 through
`MSInterserverCourier.DescribeArguments` and version 2 through `MSInterserverBC.DescribeArguments`
after `SetOldParamRecord`. Arguments are a choice on the procedure (`DescribeArguments`):

| Procedure | Arguments | Results (`DescribeResults`) | Worker |
|---|---|---|---|
| 0 QueryUp | [Name, Name, BOOLEAN] (`DescribeQueryUpArgs`) | BOOLEAN | `DoQueryUp` |
| 1 SendCacheFlush | Name | none | `DoSendCacheFlush` |
| 2 ForwardMessage | [Name, SLInfo (0x2c-byte record, `DescribeSLInfo`), AuthPair, XStream source] (`DescribeForwardArgs`) | enumeration | `DoForwardMessage` |
| 3 RemoteCreateMailbox | [Name, NSAddr address, AuthPair] (`DescribeRemoteCreateArgs`) | enumeration | `DoRemoteCreateMailbox` |

`ValidProcedureNumber` takes procedures 0-3 in version 3 and 0-2 in version 2 (kept
internally as 0x20-0x22); any other is NoSuchProcedure. Procedure 2 is ForwardMessage and 3
RemoteCreateMailbox, not the other way round as the workers' order suggests: `DescribeArguments`
case 2 takes the descriptor at 0xa94cc, which points at `DescribeForwardArgs`, case 3 the one at
0xa94bc (`DescribeRemoteCreateArgs`), the dispatcher's case 2 runs `DoForwardMessage`, and the
client `RemoteCreateMailbox` puts 3 in its call (read 2026-12-20; the table above was corrected).
ForwardMessage's second argument's descriptor (0xa94c4) points at `DescribeSLInfo`. The client (`QueryUp` P120) calls version 3 first, through
`MailStubInternal.CallWithoutSession`, and falls back to `MSInterserverBC.QueryUpOldServer` (version
2) when the server is an old one. AuthPair is
MailCommonCourier's credentials and verifier. `DescribeSLInfo` (a forwarded message's
envelope: [Name, LONG, Postmark, MessageID, CARDINAL, enumeration, BOOLEAN]) describes what
travels in the stream.

`DoQueryUp`: refused (answers FALSE) unless `MSPolicy.CheckOperation(3)` allows it; counts the
call; answers TRUE when the first Name is this server (or its alias) and the heap has more
than 15% free (`used * 85 / 100 <= free`), and logs the query when logging is on.

`DoForwardMessage`: results are the enumeration's variant 2 with a code. `MSPolicy.CheckOperation(3,
1)` refusing gives 3, 21 or 2 by its answer (1, 2, 3); a first Name that is not this server or
its alias gives 10; `MSPolicy.CheckLengthHint` on the length hint gives 22 or 23; 0 is
accepted, after which the worker opens a mail session (`MailServerInternal.NewSession` with the
caller's AuthPair) and reads the stream (`NSSession` 12). Counts are kept of 21, 22 and 23.

Taking the message in (`ReceiveForwardedMsg` P1140, its body Q6252, `CopyStream`, `Accept`):
the receiver writes a queue header (`MSQueue.WriteSLHeader`: the SLInfo above, with the
sender's name as an RName and the time received) and copies the bulk-data stream as it comes
into an object of its own message store (`ObjectStream.CreateWriterStream`), then queues it
(`MSQueue.Write`, priority 0, or 3 when the interserver queue is in use) and logs it. So the
stream is a Mail Service's stored message in its own object format, which only the sender
(`SendObject`, `SendData`, `CopyTOC`, `CheckOutTOC`) shows; that is the next thing to read.

The sender (`SendData` P1668 and its body Q4392, `SendObject` P1836) writes the bulk data as:
the first stored object's bytes as they are (read through the object stream until it ends),
then an `MSQueue.DescribeSLName` record in Courier form (`Courier` 12, serialize), then the
second stored object's bytes. It tries three times. The two objects are the Mail Service's own
store (`MSMessageMgt`, `ObjectStream`): their layout is the last piece needed before Drongo can
forward to, or take forwarded mail from, a Services mail server.

## Still to read

The two stored objects' layout (`MSMessageMgt`, `ObjectStream`, `CopyTOC`, `CheckOutTOC`) and
`MSQueue.DescribeSLName`, the error enumerations, `DoRemoteCreateMailbox`, version 2's layouts
(`MSInterserverBC.DescribeArguments/Results`), and when a Mail Service forwards rather than
delivers (`ForwardMsg`, `DoesRemoteWantOldVersion`).

## The forwarded stream (read 2026-12-20, paused here)

`ForwardMsg` (called from `MSQueueReaderImpl` with the queue entry's stream, just after
`ReadSLHeader`, and an `ObjectStream` reader on the message object) sends, through `SendData`:
the rest of the queue entry (its `SLName` records), one more `SLName` (the end marker), then
the message object's bytes. The receiver (`ReceiveForwardedMsg`, `CopyStream`) makes two new
objects (kind 20, the queue entry, and kind 1, the message), writes its own SL header into the
first, deserializes `SLName` records from the stream into it until one whose first two words
are zero, then copies the rest of the stream into the message object, and queues it (`Accept`).

GVX Courier notes, by byte offset in the notes record (calibrated on RName, Recipient, Time,
Boolean, MessageID): +8 site; +0x10 CARDINAL (site, n); +0x18 enumeration (site, n); +0x1c LONG
CARDINAL (site, n); +0x24 BOOLEAN; +0x28 record (site, description); +0x2c choice tag; +0x38
bytes (site, n); +0x3c sequence (site, element size, maximum, description); +0x44 disjoint data.

- `SLHeaderDesc`: 12 bytes (0,0,0,0,0,2 as words; likely a version), the variant's tag (+0x2c),
  MessageID, 4 bytes (+0xc), RName (+0x10), two LONG CARDINALs, a CARDINAL, an enumeration, a
  BOOLEAN; when the tag is 0, an RName (+0x30) and a LONG CARDINAL (+0x38).
- `DescribeSLName`: the tag (+0x10), a `MailTransportCourier` item 9 record, then by tag: 0 an
  RName, 1 a LONG CARDINAL, 2 an enumeration.

`MailTransportCourier` item 9 is `DescribeRecipient` (its export, desc 0x253e4, is what
`DescribeRecipArray` gives each element): [RName, recipientID CARDINAL, report enumeration]. So an
`SLName` on the wire is: the variant's tag, a Recipient, then by the tag an RName (0), a LONG
CARDINAL (1) or an enumeration (2). An RName is a choice: 0 an XName (three strings, 0x30 bytes in
memory; an all-empty one reads back as NIL), 1 another 0x54-byte form. The end marker is the
sender's empty `SLName`: the receiver stops at one whose Recipient name reads back NIL.

The message object (`MSMessageMgt`): Post (`MailTransportServerImpl`) computes
`SizeOfVariantEnvelope`, `BeginWriteMessage` makes a kind-1 object and writes that many zero
words, the posted bulk data goes in after them as it comes, and `EndWriteMessage` goes back to
position 0 and writes the envelope there (`EncodeVariantEnvelope`, then `DescribeEncodedList`:
MailTransport's encoded attribute list), and writes the queue entry (kind 20) with its SL header.
`EnvelopeFromStream` reads it back the same way. So a stored message, and the tail of a
forwarded stream, is the Courier-encoded envelope followed straight by the content as posted.

The forwarded stream is then complete: `SLName`s, an empty `SLName`, the encoded envelope, the
content. Not yet read: `DoRemoteCreateMailbox`, the result enumerations' names, version 2's
layouts (`MSInterserverBC`), and when a Mail Service forwards rather than delivers
(`DoesRemoteWantOldVersion`, the `MSQueueReader` routing). Drongo does not serve or send program
126 yet.

## Served (2026-12-20)

Drongo serves program 126 versions 2 and 3 (`src/xns/mail/interserver.rs`, tests
`interserver_query_up_answers_for_this_mail_service_only`,
`interserver_remote_create_mailbox_makes_the_mailbox_the_clearinghouse_names`,
`a_mail_service_answers_interserver_query_up_on_the_mail_socket`):

- Results (`DescribeResults`): QueryUp a BOOLEAN; SendCacheFlush in version 3 one word (case 1
  describes a one-word local holding 0 with the notes' +0xc procedure, taken as a size note), in
  version 2 nothing (`MSInterserverBC.DescribeResults` has no case for 0x21); ForwardMessage and
  RemoteCreateMailbox an enumeration.
- QueryUp: TRUE when the server named is this one or its alias. SDS also checks its heap
  (`Object` 33, 85 per cent); Drongo has no heap limit. Version 2 takes only the server's name.
- SendCacheFlush: SDS drops the name from its site cache (`MSSiteCache` 8); Drongo keeps none.
- RemoteCreateMailbox: `DoRemoteCreateMailbox` refuses with 1 when the policy says so, opens a
  mail session with the caller's AuthPair, then `Mailbox.ValidateMailbox(name, address)`
  (`MailboxMgrImpl`), which expands the name and makes the mailbox agree with the Clearinghouse.
  Drongo: bad credentials 2, a user whose mailboxes property names this server gets the
  mailbox, answer 0. The result codes for a failed session and `ValidateMailbox`'s other
  branches (groups and aliases are queued for the remote queue, `RQEnqueue`) were not read.
- Expedited (`ExpeditedCheck`): QueryUp and SendCacheFlush in both versions on the mail socket.
- ForwardMessage, version 3: the arguments are [server Name, SLInfo, AuthPair, source]. SLInfo
  (`DescribeSLInfo`) is [Name, LONG CARDINAL length hint, Postmark (MailTransportCourier item 10,
  the description `InbasketServerImpl.LookForPostmark` uses: [RName, Time]), Recipient (item 9),
  CARDINAL, enumeration, BOOLEAN]. Answers: another server's name 10, a length hint past the
  service's message limit 22 (`MSPolicy.CheckLengthHint`'s first refusal; SDS's 23 is its
  second, whose cause was not read), bad credentials or a source that is not immediate 2 (SDS
  opens the session after answering 0; the failure path was not read), and 0 once the stream is
  taken and delivered.
- The stream (`ReceiveForwardedMsg`, `CopyStream`; sender `ForwardMsg`, `SendData`): `SLName`s
  [tag, Recipient, then by tag an RName, a LONG or an enumeration] up to one whose recipient's
  name is empty; then the stored envelope, which `EncodeVariantEnvelope` makes as MailTransport's
  item list: it asks item 12 of MSFormatConversion for each type 0-8, then 1000 (a report starts
  at 1000), and keeps those that have a value, at most ten; then the content as posted, which
  the table of contents (item 3) cuts into body parts. Drongo delivers to each `SLName`'s
  recipient that resolves here (groups expanded), keeping the originator (5) and contents type
  (2), and the items other than 0-5 as the poster's. Recipients that don't resolve here are
  dropped; SDS's reports for them were not read.
- ForwardMessage, version 2: the second name, after the AuthPair and the sender's server, must
  be this server (10 otherwise); the rest is refused (2): `MSInterserverBC.DescribeArguments` 0x22
  goes on with a LONG length hint, a Name, a LONG, a Recipient and two records by descriptors
  0xaafdc and 0xaafc4, not read.
- Sending: Drongo does not forward to another Mail Service yet. SDS's `MSQueueReader` sends a
  message for a mailbox on another server with `ForwardMsg` (version 3, falling back to
  `ForwardMsgToOldServer` when the other is old), three tries (`SendData`).
