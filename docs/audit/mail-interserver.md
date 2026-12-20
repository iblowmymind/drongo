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
| 2 RemoteCreateMailbox | [Name, NSAddr address, AuthPair] (`DescribeRemoteCreateArgs`) | enumeration | `DoRemoteCreateMailbox` |
| 3 ForwardMessage | [Name, Name list (0x2c-byte record), AuthPair, XStream source] (`DescribeForwardArgs`) | enumeration | `DoForwardMessage` |

`ValidProcedureNumber` takes procedures 0-3 in version 3 and 0-2 in version 2 (kept
internally as 0x20-0x22); any other is NoSuchProcedure. The names come from the order of the
`Do*` workers and the result shapes (QueryUp's worker sets the BOOLEAN result; SendCacheFlush
has no result). The client (`QueryUp` P120) calls version 3 first, through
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
