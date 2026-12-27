# Mail interserver (Courier program 126)

How Mail Services pass mail to each other: what SDS 14 does, and what Drongo does.

Services 11.2 exports program 126 versions 2 and 3 (`MSInterserverImpl` in DistSvcConfig), without names. SDS 14's
GVDS Distributed Services Common Software (elf2) has the same code with names: `MSInterserverImpl` (server and
client), `MSInterserverCourierImpl` (version 3's descriptions) and `MSInterserverBCImpl` (version 2, "BC" for older
servers). Services 5.0 (`ReceiveInput`) and 11.0 export 1 and 2. Drongo serves all three (`src/xns/mail/interserver.rs`) and sends 3 and 2 (`src/xns/mail/forward.rs`).
Function by function: [functions/gvds-common-software.tsv](functions/gvds-common-software.tsv).

No Xerox Mail Service has been tried against it: only Drongo servers with each other, and the tests.

## Procedures

| Procedure | Version 3 arguments | Version 3 results | Worker |
|---|---|---|---|
| 0 QueryUp | [server Name, asker Name, BOOLEAN whether the asker takes mail] | BOOLEAN | `DoQueryUp` |
| 1 SendCacheFlush | Name | one word, 0 | `DoSendCacheFlush` |
| 2 ForwardMessage | [server Name, SLInfo, AuthPair, source] | enumeration | `DoForwardMessage` |
| 3 RemoteCreateMailbox | [Name, NSAddr address, AuthPair] | enumeration | `DoRemoteCreateMailbox` |

- `ValidProcedureNumber` takes 0-3 in version 3 and 0-2 in version 2 (kept internally as 0x20-0x22); any other is
  noSuchProcedure.
- The order of the workers in the code suggests 2 and 3 the other way round. `DescribeArguments` settles it: case 2
  takes the descriptor at 0xa94cc (`DescribeForwardArgs`), case 3 the one at 0xa94bc (`DescribeRemoteCreateArgs`).
- Version 2's QueryUp takes only the server's name, and its SendCacheFlush returns nothing
  (`MSInterserverBC.DescribeResults` has no case for 0x21).
- Version 1 (Services 5.0 `MailCourierDescriptions` 17 and 6): QueryUp has no arguments; ForwardMessage is version 2's
  without the server's name and the length hint, returns nothing, and is refused with an error: 0 authentication, 1
  service [1 busy, 2 closed, 3 no room], 2 transfer, 3 anything else.
- QueryUp and SendCacheFlush also go over the Packet Exchange on the mail socket, in every version
  (`ExpeditedCheck`).
- AuthPair is MailCommonCourier's credentials and verifier.
- SLInfo (`DescribeSLInfo`) is [sender's server Name, LONG CARDINAL length hint, Postmark, MessageID, CARDINAL
  number of body parts, enumeration priority, BOOLEAN report every failure]. The Postmark (`MailTransportCourier` item
  6, `#10`) is [RName, Time]. The MessageID (item 5, `#9`, descriptor 0x253ec) is ten bytes in a 12-byte slot; it is
  not a Recipient (item 9), which takes 16 (test `interserver_forward_message_reads_slinfo_with_a_message_id`).

### QueryUp and SendCacheFlush

QueryUp is TRUE when the server named is this one or its alias, forwarded mail is allowed
(`MSPolicy.CheckOperation(3)`) and more than 15% of the heap is free. Drongo has no heap limit and checks the rest.

SendCacheFlush drops the name from SDS's site cache (`MSSiteCache` 8). Drongo keeps no such cache and has nothing to
drop, but sends the call to a server that forwarded mail for a user who has moved.

### ForwardMessage's answers

| Answer | Meaning |
|---|---|
| 0 | taken |
| 1 | the sender stopped |
| 2 | forwarded mail is closed |
| 3 | too busy |
| 10 | the server named (the first name in version 3, the second in version 2) is another |
| 11, 12 | bad credentials, expired verifier |
| 20 | the stream can't be read |
| 21 | short of heap; Drongo never answers it |
| 22, 23 | no room now for a message that long; longer than is ever taken (`MSPolicy.CheckLengthHint`; for the length hint Drongo answers only 23) |
| 30 | anything else |

### RemoteCreateMailbox

`DoRemoteCreateMailbox` opens a mail session with the caller's AuthPair and calls `Mailbox` item 14, which is
`MailboxMgrImpl.RemoteCreateMailbox` (not `ValidateMailbox`, which program 126 never calls):

- 0: the name is an individual and its first or second mailbox server is this one; the mailbox is made, or was there.
- 1: refused by the policy, bad credentials, or an individual whose first two mailbox servers are others.
- 2: anything else (a group, an alias, a name the Clearinghouse does not have). The client takes a failed call as 2.

Drongo answers the same (test `interserver_remote_create_mailbox_makes_the_mailbox_the_clearinghouse_names`). What
`MSLookups.Expand` gives for a user with no mailboxes property was not read; Drongo answers 2.

## The forwarded stream, version 3

`ForwardMsg` and `SendData` write it, `ReceiveForwardedMsg` and `CopyStream` read it:

1. the recipients, each an `SLName` (`DescribeSLName`): a tag, a Recipient [RName, recipientID CARDINAL, report
   enumeration], then by the tag an RName (0), a LONG CARDINAL (1) or an enumeration (2);
2. an `SLName` whose recipient's name is empty, which ends them;
3. the stored envelope (`EncodeVariantEnvelope`): MailTransport's encoded list of [type, value] items, of types 0-8
   and from 1000 (a report starts at 1000), at most ten;
4. the content as it was posted, which the envelope's table of contents (item 3) cuts into body parts.

An RName is a choice: 0 an XNS name of three strings, 1 a gateway name.

Steps 3 and 4 are the Mail Service's stored message as it is: Post makes an object of kind 1, leaves room for the
envelope (`SizeOfVariantEnvelope`), writes the posted data after it and then the envelope at the start
(`EndWriteMessage`). Step 1 is the rest of the message's queue entry, an object of kind 20 whose header
(`MSQueue.WriteSLHeader`) carries what SLInfo says and the time received.

## Version 2's ForwardMessage

Arguments (`MSInterserverBC.DescribeArguments` 0x22): [AuthPair, sender's server Name, this server's Name, LONG
CARDINAL length hint, postmark server Name, LONG CARDINAL postmark time, MessageID, old encoded list, source]. The old
encoded list (`DescribeOldEncodedList`) is a SEQUENCE of at most 500 [LONG CARDINAL type, SEQUENCE OF UNSPECIFIED
value]. In the arguments it is not the envelope: `ConstructInbasketEnv` makes it one item, type 1000 with one word 0.
The answers are version 3's. The queue header gets 0xFFFF, 1 and FALSE where version 3 has SLInfo's last three fields.

The stream (`ForwardMsgToOldServer`, `SendData`, `CopyData`; read by `CopyStream`):

1. the recipients' names, plain XNS names in Courier form, cut into segments. Each has its length before it as a
   16-bit word, high byte first, and a length of 0 ends them. The lengths go through a `Stream.Handle`'s getWord and
   putWord (GlobalView 2.3 `Stream.mesa`; `StreamImpl.DefaultPut16` puts the high byte first);
2. the old envelope, an old encoded list (`DecodeVariantEnvelope` variant 0): postmark 0, MessageID 1, contents type 2,
   contents size 3, originator 4, return-to name 6;
3. the content: for contents types 4 and 6 the old serialized file made by `MSFormatConversion` item 1, any other as it
   is stored.

The receiver turns the rest into a new message with `OldEnvelopeAndContentsToNew`: an old standard message (contents
type 0) becomes MailFormat body parts, as MailTransport 4's Post makes them (`crate::mail::old::to_new`), other contents
are copied.

## When a Mail Service forwards

`MSQueueReaderImpl.Deliver` looks each recipient up in the site cache and acts on its kind, with one letter in the log:

- "L", a mailbox here: delivered.
- "F", a mailbox on another Mail Service: on the forward queue, by server (`MSBuckets`).
- "X", a foreign domain: the gateway's queue.
- a distribution list: expanded (`DeliverToDL`), after `ProcessModerateDL` for a moderated one.
- "P", can't be told now: the pending queue.
- "B", no such recipient, or a pattern that can't be expanded: `MakeBad`, and the sender gets a report.

`MSQueueReaderImpl.ForwardMessage` sends one entry of the forward queue: it finds the server's address and calls
`MSInterserver.ForwardMsg`, which opens a session with this server's own AuthPair and calls version 3. When that is
rejected with noSuchVersion and 2 is among the versions named, as in Services 11.0's 1 to 2 (`DoesRemoteWantOldVersion`), it calls
version 2. The answer decides what comes next: 0 takes the entry off the queue; 3 leaves it there a minute; any other
answer, or none, moves it to the pending queue. A message that the old form can't hold goes back with reason 8
(`GenerateReportForTooComplex`).

## What Drongo does

- Taking mail in: it goes through the same routing as posted mail (`src/xns/mail/routing.rs`), with the originator,
  return-to name, contents type, message ID, priority and optional items it came with, and the sender hears of those who
  can't have it. A recipient whose mailbox has moved is sent on to the new server, at most three times for one message,
  since two servers that each name the other would pass it round for ever. Contents type 3 addressed to this server
  says that a mailbox moved (`src/xns/mail/moving.rs`).
- Sending: the forward queue (`src/mail/forward.rs`) holds each recipient with its server, and one call carries all of a
  message's recipients on a server. The calls carry this server's strong credentials
  (`authentication::own_credentials`).
- A server that can't be reached, or gives an answer other than 0, 3, 22 or 23, is down until it answers QueryUp; each
  server spoken to is asked every 45 minutes. Its mail is pending meanwhile, and the pending queue is read every
  150 minutes and when a server comes up. Mail waits at most 4 hours when it is urgent, 24 normally, 36 for bulk mail
  and 48 without a priority, and then goes back to its sender (`Store::timed_out`).
- Different from SDS: a stream is sent once a call, where SDS tries three times.

Tests: `interserver_*` and `forward_message_says_what_went_wrong` in `src/xns/mail/tests.rs`, those in
`src/xns/mail/forward/tests.rs` and `src/mail/forward.rs`, and
`a_mail_service_answers_interserver_query_up_on_the_mail_socket` in `src/xns/tests.rs`.
