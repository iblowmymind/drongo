# Mail interserver (Courier program 126): what SDS 14 GVDS does

Services 11.2 exports program 126 versions 2-3 (`MSInterserverImpl`, DistSvcConfig). SDS 14's
GVDS Distributed Services Common Software (elf2) has it with names: `MSInterserverImpl`
(server and client), `MSInterserverCourierImpl` (version 3 descriptions) and
`MSInterserverBCImpl` (version 2, "BC" for older servers: `ForwardMsgToOldServer`,
`QueryUpOldServer`, `ReceiveForwardedMsg`). Drongo serves it (see "Served" below); it does not send
to another Mail Service.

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

## Still to read (as it stood before the sections below)

The two stored objects' layout, `MSQueue.DescribeSLName`, the error enumerations,
`DoRemoteCreateMailbox`, version 2's layouts and when a Mail Service forwards rather than delivers.
All but the error enumerations' names are read below.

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
content. `DoRemoteCreateMailbox`, version 2's layouts and when a Mail Service forwards are read in
the sections below; the result enumerations' names were not found (only their numbers).

## Served (2026-12-20)

Drongo serves program 126 versions 2 and 3 (`src/xns/mail/interserver.rs`, tests
`interserver_query_up_answers_for_this_mail_service_only`,
`interserver_remote_create_mailbox_makes_the_mailbox_the_clearinghouse_names`,
`interserver_forward_message_reads_slinfo_with_a_message_id`,
`interserver_forward_message_delivers_the_forwarded_stream_here`,
`interserver_version_2_forward_message_answers_a_wrong_server_and_a_long_message`,
`a_mail_service_answers_interserver_query_up_on_the_mail_socket`):

- Results (`DescribeResults`): QueryUp a BOOLEAN; SendCacheFlush in version 3 one word (case 1
  describes a one-word local holding 0 with the notes' +0xc procedure, taken as a size note), in
  version 2 nothing (`MSInterserverBC.DescribeResults` has no case for 0x21); ForwardMessage and
  RemoteCreateMailbox an enumeration.
- QueryUp: TRUE when the server named is this one or its alias. SDS also checks its heap
  (`Object` 33, 85 per cent); Drongo has no heap limit. Version 2 takes only the server's name.
- SendCacheFlush: SDS drops the name from its site cache (`MSSiteCache` 8); Drongo keeps none.
- RemoteCreateMailbox: see the section on it below. Drongo answers as SDS does, less the policy.
- Expedited (`ExpeditedCheck`): QueryUp and SendCacheFlush in both versions on the mail socket.
- ForwardMessage, version 3: the arguments are [server Name, SLInfo, AuthPair, source]. SLInfo
  (`DescribeSLInfo`) is [Name, LONG CARDINAL length hint, Postmark, MessageID, CARDINAL,
  enumeration, BOOLEAN]. The Postmark is `MailTransportCourier.#10` (interface item 6, item = k - 4),
  the description `InbasketServerImpl.LookForPostmark` uses: [RName, Time]. The MessageID is
  `#9`, item 5, which `MailTransportCourierImpl` exports as `DescribeMessageID` (descriptor
  0x253ec, `.text` 0xf694 in elf0): ten bytes, five words, in a 12-byte slot (+0x14 to +0x20).
  This was first read as a Recipient (item 9), which takes 16 bytes (`DescribeRecipArray`'s
  stride) and does not fit the slot; Drongo read an RName and two words there, so a real
  Mail Service's call, whose message ID starts 0x4D53, would have been refused as invalid
  arguments. Fixed 2026-12-20 (test `interserver_forward_message_reads_slinfo_with_a_message_id`).
  The same `#9` is the MessageID at the start of `SLHeaderDesc`, and version 2's arguments carry
  it too. Answers: another server's name 10, a length hint past the service's message limit 22
  (`MSPolicy.CheckLengthHint`'s first refusal; SDS's 23 is its second, whose cause was not read),
  bad credentials or a source that is not immediate 2 (SDS opens the session after answering 0;
  the failure path was not read), and 0 once the stream is taken and delivered.
- The stream (`ReceiveForwardedMsg`, `CopyStream`; sender `ForwardMsg`, `SendData`): `SLName`s
  [tag, Recipient, then by tag an RName, a LONG or an enumeration] up to one whose recipient's
  name is empty; then the stored envelope, which `EncodeVariantEnvelope` makes as MailTransport's
  item list: it asks item 12 of MSFormatConversion for each type 0-8, then 1000 (a report starts
  at 1000), and keeps those that have a value, at most ten; then the content as posted, which
  the table of contents (item 3) cuts into body parts. Drongo delivers to each `SLName`'s
  recipient that resolves here (groups expanded), keeping the originator (5) and contents type
  (2), and the items other than 0-5 as the poster's. Recipients that don't resolve here are
  dropped; what SDS does with them is in "When a Mail Service forwards" below.
- ForwardMessage, version 2: answered 10, 22 and 2 as version 3, and its stream taken; see the next section.

## Version 2 ForwardMessage (`MSInterserverBCImpl`, read 2026-12-20)

`MSInterserverBC.DescribeArguments` case 0x22 describes, in this order (frame words 8 to 0x16):
an AuthPair (MailCommonCourier's, word 8), the sender's server Name (0xb), this server's Name
(0xc), a LONG CARDINAL length hint (0xd), the postmark's server Name (0xe), the postmark's time
LONG CARDINAL (0xf), a MessageID (`MailTransportCourier.#9`, item 5, words 0x10-0x12), an old
encoded list (descriptor 0xaafdc, `.text` 0x7f968: `DescribeOldEncodedList`, a SEQUENCE of at most
500 [LONG CARDINAL type, SEQUENCE OF UNSPECIFIED value] items, the same wire form as the version 3
envelope) and the bulk data (descriptor 0xaafc4, `DescribeBulkData`: the frame's tag picks
`DescribeSink` 0 or `DescribeSource` 1, with no tag on the wire, so it is XStream's source as in
version 3). The results are one enumeration (`DescribeResults` 0x22).

`DoForwardMessage` (P60, Q3744) checks the policy as version 3 does (3, 21 or 2), then the second
name (word 0xc) against the server's name and its alias (10), then `MSPolicy.CheckLengthHint` on
word 0xd (22, 23), and with 0 takes the stream (`ReceiveForwardedMsg` P540). The receiver writes
a queue header from the arguments: the MessageID, the postmark server as an RName and the postmark
time, the length hint, CARDINAL 0xffff, enumeration 1, FALSE, tag 0 with the sender's server as
an RName, and the time now.

The sender (`ForwardMsgToOldServer` P240, Q3924, `SendData` P1776, Q4104) shows the stream:

1. the recipients' names: `MSFormatConversion` item 14 calls `EachName` for each name in the
   queue entry, which serializes an XName (`XName.#23`) into a scratch NS file; the file is then
   copied into the bulk data by `CopyData` (P1200) with its last argument 0, which calls the
   sink's object procedure at +0x2c with each block's length before the block and with 0 at the
   end. The receiver's `CopyStream` (Q4644) mirrors it: it asks the source's +0x28 procedure for a
   length, stops at 0, reads exactly that many bytes (an error otherwise) and copies them into a
   scratch object, then reads XNames back from it and writes each into the queue entry as an
   `SLName` with tag 0;
2. the old envelope: `MSFormatConversion` item 16 turns the stored envelope into the old one,
   item 24 sets its contents size, and it is serialized with `DescribeOldEncodedList`;
3. the content: for contents types 4 and 6 `MSFormatConversion` item 1 makes the old serialized
   file; any other content is copied as it is stored.

The arguments' own encoded list is not the envelope: `ConstructInbasketEnv` makes it one item,
type 1000 with one word 0. The receiver hands the rest of the stream to `MSFormatConversion` item
20, `OldEnvelopeAndContentsToNew` (`MSFormatConversionImplA`, P1800, Q5724): it deserializes the
envelope list (`MailTransportCourier` item 4), decodes it as an old envelope
(`DecodeVariantEnvelope` variant 0: postmark 0, MessageID 1, contents type 2 at +0x14, contents
size 3, originator 4, return-to name 6 through `LookupEnvelopeAttribute`) and, for contents type
0 (the old standard message), reads the serialized file with `MailStreamConversion` and converts
it to MailFormat body parts (the same conversion `crate::mail::old::to_new` does for MailTransport
4's Post); other contents are copied as they are.

The lengths are 16-bit words, high byte first (read 2026-12-21). The object procedures at +0x28 and
+0x2c are a `Stream.Handle`'s getWord and putWord: `Stream.Object` (GlobalView 2.3 `Stream.mesa`) is
eight option BOOLEANs, getByte, putByte, getWord, putWord, then in GVX a 32-bit pair, get and put; and
GVX's `StreamImpl.DefaultPut16` (GVXPackage 0xa2284) puts the high byte then the low byte through
+0x24, or two bytes at once through +0x3c, which is the put `CopyData` itself calls.

Drongo takes version 2's stream (`accept_forwarded_old`): it joins the segments, reads the plain names
from them, takes the originator and contents type from the old envelope, converts an old standard
message as MailTransport 4's Post does, and delivers to the recipients that resolve here (tests
`interserver_version_2_forward_message_delivers_the_counted_names_and_the_old_message`,
`a_damaged_forwarded_stream_is_refused_without_a_panic`). No older Mail Service has been tried
against it.

## RemoteCreateMailbox (read 2026-12-20)

`DoRemoteCreateMailbox` (P1020, Q5832) answers its procedure's tag (3) and one code. A policy
refusal (`MSPolicy.ReadOperationControl(3, 1)` answering 1, 2 or 3) is 1. Otherwise it opens a
mail session with the caller's AuthPair (`MailServerInternal.#6`); a Courier error (`Courier.#20`)
or an authentication error (`Auth.#6`) there is 1 (Q7332), and MailTransport's error item 14
anywhere in the procedure is 1 too (Q7272). With a session it calls `Mailbox.#18`, which is
Mailbox item 14: `MailboxMgrImpl` exports item 14 (0x4080e02) as descriptor 0xa567c, whose
relocation is `.text` 0x35764, `RemoteCreateMailbox` (P300), not `ValidateMailbox` as first
written here. Its answer is the code:

- `MSLookups.Expand` of the name gives a kind and the individual's two mailbox servers. Kind 0 (an
  individual): when the first or the second mailbox server is this one (`CheckMailboxName`:
  `MSServerCache` 11, then `XName` equality), the mailbox is made (`MSSiteCache` 8 drops the name
  from the site cache, `Instantiate(name, 1)`, `LogMailboxChange(name, 0)`) and the answer is 0;
  when neither is, 1.
- Any other kind (a group, an alias or a name the Clearinghouse does not have) is 2.

`ValidateMailbox` (P540), which the earlier note described, is what queues names for the remote
queue (`RQEnqueue`): a group or other non-individual that the server cache lacks, or an
individual whose mailboxes moved here, and it answers 1 when the Clearinghouse entry changed in
the last 20 minutes (1200 seconds) after what the cache knows. It is not called from program 126.

The client (`MSInterserver.RemoteCreateMailbox` P240) calls procedure 3 with this server's
AuthPair and keeps 0 and 1; any other answer, or a failed call, is 2.

Drongo, before: bad credentials 2, an unknown name 2, and 0 for an individual whose mailboxes were
all elsewhere. Now (test `interserver_remote_create_mailbox_makes_the_mailbox_the_clearinghouse_names`):
bad credentials 1; an individual whose mailboxes property names this server first or second gets
the mailbox (0, also when it is already there); one named only third or later, or not at all, 1;
a name with no mailboxes property (a group, a name that is not there) 2. Drongo has no policy to
refuse with. Whether `Expand` gives kind 0 with no servers, or another kind, for a user with no
mailboxes property was not read; Drongo answers 2.

## When a Mail Service forwards (read 2026-12-20)

`MSQueueReaderImpl.Deliver` (P1260) takes each recipient of a queued message, looks it up in the
site cache (`MSSiteCache.SingleFlush` when the entry is stale) and acts on the kind it gets, writing
one trace letter for each (`PutChar`):

- 0: "F" (forward). The recipient goes into a bucket (`MSBuckets` item 5 with bucket 0) keyed by
  the mailbox's server, which the forward queue then sends; taken to be a mailbox on another Mail
  Service from the letter and from `ForwardMessage` below reading that queue.
- 2: `Mailbox` item 4 delivers it here, "L"; when that answers 0 the recipient goes to bucket 3.
- 4: bucket 1, "X" (taken to be the gateway's queue, for a foreign domain).
- 5: `DeliverToDL` expands a distribution list. Kinds 1, 3, 5 and 6 are first checked, and 1, 3
  and 6 go through `ProcessModerateDL`, which gives the kind acted on.
- 7 and 9: bucket 3, "P" (pending: tried again later).
- 8 and 10, and a name with wildcards that cannot be expanded: "B". `MakeBad` adds it to the
  message's invalid-recipient list (`AppendToInvalidRecipientList`: [RName, reason, ...] records,
  grown 16 at a time); when the message is done the originator gets a report naming them
  (`MSMessageMgt`'s report; the report texts are `MSFormatConversionImplB`'s, see
  HANDOVER item 1). `GenerateReportForTooComplex` reports every recipient with reason 8 when the
  expansion is too complex.

`MSQueueReader.ForwardMessage` (P1500, Q7656) sends one forward-queue entry: it reads the queue
header, finds the destination server's address in the server cache and calls
`MSInterserver.ForwardMsg` (P60). `ForwardMsg` opens a mail session at that server
(`MailStubInternal` 7, with this server's own AuthPair, so the other server must accept the
forwarding server's credentials), calls program 126 version 3 procedure 2 with the SLInfo built
from the queue header and sends the stream with `SendData` (P1668), which Courier may call up to
three times, rewinding both objects each time. When the call is rejected with noSuchVersion and
`DoesRemoteWantOldVersion` says the range wants the old one (highest below 3, lowest above 1, that
is [2, 2]), or fails with `Courier.#20`, it rewinds and calls `MSInterserverBC.ForwardMsgToOldServer`
(version 2, above). No answer is 2; a session that fails is 2.

The answer decides what happens to the entry (state at +0x34, `Cleanup` P4296): 0 is done and the
entry is deleted (state 3), unless the stream was short, which is treated as a failure; 3 (the
other server's policy refuses) waits and requeues it with 1; 21 (the other server takes no
forwarded mail) asks the server cache again and requeues with 2; 22 and 23 (too long) requeue with
2; any other answer, 10 included, asks the server cache again and requeues with 2; an expansion
too complex (signal 0x10) reports and deletes. What requeue 1 and 2 mean in `MSQueue` (back to the
input queue to be routed again, or the same server's queue later) was not read.

## What Drongo needs to send to another Mail Service

Drongo does not forward: a recipient whose mailbox is not here is "no mailbox" when posting, and
a forwarded `SLName` for one is dropped. Sending needs, beyond what is above:

1. Routing: `resolve` (src/xns/mail.rs) to look at the recipient's mailboxes property and, when the
   first server is another Mail Service, give a forward target instead of `NoMailbox`.
2. A forward queue in the store (`crate::mail::Store`), kept across restarts like the gateway
   queue (`queue_for_gateway`): message, destination server, recipients, tries.
3. A sender: open a Courier session to the server's address (the Clearinghouse's address
   property; `crate::xns::client::Courier` has calls with an immediate source), call 126 version 3
   procedure 2 with [server, SLInfo, AuthPair, source] and send `SLName`s (tag 0, Recipient), an
   empty `SLName`, the encoded envelope (`EncodeVariantEnvelope`'s item list) and the content;
   then act on the answer as `MSQueueReader.ForwardMessage` does.
4. Credentials: SDS calls with the forwarding server's own AuthPair. Drongo would need a key for its
   server's own name in the Clearinghouse that the other server checks (with Authentication's
   strong credentials for an SDS server); Drongo's Mail Service has no credentials of its own now,
   only users' (Executive sessions carry the logged-on user's key).
5. Reports for recipients that cannot be delivered, which Drongo does not make for local
   delivery either.

A test with two Drongo servers (as `src/xns/netmgt/tests.rs` runs them) would need both to share a
Clearinghouse database, or Clearinghouse replication, which Drongo does not have (COVERAGE program
16), since each server must find the other's users and their mailboxes properties. That and items
1-5 make it larger than one contained change, so it is recorded here and not built.
