# A workstation's own clock

The workaround **Clock Offset** on a workstation's Clearinghouse entry says how far that machine's
clock is from the server's: years, months, days, hours, minutes and seconds, each with a sign, on top
of the server's own Clock Offset (the Time Service's in the profile). A Star that must believe it is
1998 can then share a server with machines of today.

Drongo keeps every time by the server's clock. This is the list of every place a time goes to a
workstation or comes from one. "Out" is moved to the workstation's clock, "back" to the server's.
Tests are named by their module.

## How a machine is known

| Comes by | Known by | Where |
|---|---|---|
| Courier, Packet Exchange, the Time and boot protocols (XNS) | the processor number its packets come from | `Directory::for_caller`, `Database::clock_of` |
| Pup on the 10 Mb Ethernet | the processor number its Pup host number was heard from | `PupNet::clock_of` |
| Pup on the 3 Mb Ethernet | the processor number its XNS packets gave; before it sent any, the one entry whose processor number ends in the Pup host number, if only one does | `Pup3::know`, `Database::clock_of_pup` |
| A PC of the PC File Service | the board's number its session came from | `pcfs::service` |

The offset is turned into a number of seconds once, when it is set. So a time goes out and comes back
the same to the second, whatever the calendar does. It is kept in property 0x44520002 of the entry,
the seconds first and then the offset as it was typed. 28 years are always 10,227 days. Another number
of years can be a day off after the next 29 February, until the offset is set again.

Two times mean "none" and are never moved: 0 and 1 January 1968 (Pilot's `System.gmtEpoch`).

## The checklist

| What | Way | Handled in | Test |
|---|---|---|---|
| **Clocks** | | | |
| Time Protocol, versions 1 and 2 (XNS socket 8) | out | `time_shift` in `lib.rs` | `ether3 a_workstation_with_a_clock_offset_is_told_the_time_by_it_in_xns_and_pup` |
| Pup time: string, Alto and new Alto | out | `misc` in `lib.rs` | the same |
| Workstation information: now, started, built (socket 24) | out | `xns/mod.rs` | `xns::tests a_call_is_answered_by_the_clock_of_the_machine_it_came_from` |
| **Signing in** | | | |
| Strong credentials: when they expire | out | `authentication::now` | `authentication a_workstation_with_a_clock_offset_is_known_by_its_own_time` |
| Strong verifiers: whether they are fresh, for every service | by the workstation's clock | the same | the same |
| Simple credentials | have no time | | the same |
| **Files** (Filing 4 to 6 and the subset) | | | |
| createdOn, modifiedOn, readOn, backedUpOn and filedOn got, listed and found | out | `filing::Service::told` | `filing::clocks` (all) |
| The same given to Store, Create, Replace, Change Attributes, Copy, Move and Deserialize | back | `filing::Service::given` | `a_file_dated_1997_on_a_star_is_kept_as_2025_and_is_of_1997_there_again` |
| Dates a List or Find looks for | back | `Filter::shift` | `a_star_finds_a_file_by_the_date_it_has_there` |
| Serialized files and folders, and every file in them | both | `filing/serial.rs` | `a_folder_goes_from_a_star_to_another_machine_whole_with_its_times_moved` |
| On top of the server's own offset | both | | `a_workstations_offset_is_on_top_of_the_servers` |
| **Mail** (MailTransport, Inbasket, the older versions, MailCheck) | | | |
| Postmark | out | `mail/clock.rs` | `mail::clock mail_from_a_star_is_kept_by_the_servers_clock_and_read_by_each_readers_own` |
| Expiry date and reply-by date in the heading | both | the same | `every_time_of_an_envelope_a_heading_and_a_file_is_moved_and_nothing_else` |
| Messages forwarded in a message: their postmarks and headings, to any depth | both | the same | the same |
| Delivery reports and the envelope they quote | both | the same | `a_reports_times_are_moved_those_of_the_envelope_it_quotes_too` |
| Files sent in mail, and the files in them | both | the same | `mail_from_a_star_…`, `a_large_file_in_mail_is_moved_where_it_is_on_disk` |
| When the Mail Service started (mail network management) | out | `mail/netmgt.rs` | none, one line |
| **Printing** | | | |
| The master's creation date | back | `printing.rs` | `printing a_request_from_a_workstation_with_a_clock_offset_is_dated_by_its_clock` |
| Completion Date in a request's status | out | `status_message` | the same |
| Submitted and printed on the banner page | by the sender's clock | `spooler/render.rs` | the same (the document keeps the offset) |
| **The Clearinghouse** | | | |
| When a user's mailboxes were set | both | `clearinghouse::shift_item` | `clearinghouse a_mailbox_items_time_is_the_callers_and_kept_by_the_servers_clock` |
| The time in records of the old property numbers | out | `now_words` | `the_time_in_an_old_port_record_is_the_callers` |
| **Pup** | | | |
| FTP: Creation-Date, Write-Date and Read-Date | out | `ftp::plist_for` | `store a_date_is_written_by_another_clock` |
| FTP: Creation-Date of a file stored | back | `store_command` | the same |
| Leaf: the dates of a file's leader page | out | `leaf::leader_page` | `leaf a_leader_page_has_its_dates_by_the_machines_clock` |
| LookupFile: the creation date | out | `ftp::lookup_file` | `tests a_looked_up_file_has_its_date_by_the_askers_clock` |
| Boot directory: the date of each boot file | out | `Boot3::directory` | `boot3 the_boot_directory_has_its_dates_by_the_askers_clock` |
| **PC File Service** | | | |
| A file's date: open, attributes, search | out | `pcfs::service::pc_time` | `pcfs a_pc_with_a_clock_offset_gives_and_gets_a_files_date_by_it` |
| A file's date: create, close, attributes | back | `xerox_time` | the same |
| **Terminals from a workstation** (the Directory's Executive and ITS, the GVX form Executives, Chat) | | | |
| Every date the Executive and ITS write, Show Time too | out | `exec::format::for_clock` | `exec::format dates_are_for_the_clock_of_whoever_reads_them_and_what_is_kept_is_not` |
| A date typed as an answer | back | `exec/input.rs` | `exec::tests a_date_typed_at_a_workstation_with_a_clock_offset_is_by_its_clock` |
| **Server administration from a workstation** | | | |
| Network management: booted, now, built | out | `netmgt::Context::time` | `netmgt a_workstation_with_a_clock_offset_is_told_the_times_by_it` |
| Diagnostics: the time with the counters | out | `xns/mod.rs` | none, one line |
| Server log watched from a workstation | out | `logwatch.rs` | `logwatch a_watcher_with_a_clock_offset_gets_the_log_by_its_own_clock` |
| Event reports | back | `esr::notify` | `esr an_irs_change_from_a_machine_with_a_clock_offset_is_logged_by_the_servers_clock` |
| **Librarian and Adobe** (XDE) | | | |
| A libject's ChangeTime | out | `librarian::Property::for_clock` | `librarian change_time_is_told_by_the_callers_clock` |
| Adobe: when a system starts and stops taking ARs | both | `adobe::procedure` | `adobe a_systems_start_time_is_kept_by_the_servers_clock_and_told_by_the_callers` |

## Not moved, and why

| What | Why |
|---|---|
| Dates typed in a document, a note or an AR | they are the writer's words. The text of a file is never changed |
| Attributes of an application's own | Drongo does not know which of them are times |
| The date a printed page itself shows | the workstation writes it in the master, so it is already the workstation's |
| Message numbers, the Inbasket's anchor and the name an old post is known by | made from a time, but they say which message, not when |
| Creation-Date written to a leader page over Leaf | Drongo gives it back while the file is open and does not keep it, for any machine: the file is dated when it was written |
| The time for boot files other than in the Pup boot directory | the boot protocols carry none |
| Other servers: Clearinghouse replicas, mail between servers, Routing Information | they set their clocks by each other. A server keeps the real one |
| A server that is not a Drongo with this entry | it does not know the offset. A Star at 1998 that signs in to a real Xerox server of today is refused by it |
| Logs, traces, the Manager, the web client, Telnet over TCP | they are the server's own, or no workstation's |
| Dates before 1996 with -28y | they would fall before 1968, where Xerox software has no dates, and show as after 2036 there. They come back as they were |

## Seen on real workstations

Star OS 5.2 (8010, `--tod -28y`) and ViewPoint 2.0 (6085, `--tod -29y`) in Dunnock on one Drongo with
no Clock Offset of its own, each with this workaround (27 December 2026):

| | Star at 1998 | ViewPoint at 1997 | On the server |
|---|---|---|---|
| Logon | taken | taken, with strong credentials | |
| A document the Star made and stored | 12/22/98 | 22-Dec-97 | 22 December 2026 |
| A file of 14 June 2025 put in the drawer by another machine | 06/14/97 | 14-Jun-96 | 14 June 2025 |
| That file copied to the Star and stored again | 06/14/97 | 14-Jun-96 | 14 June 2025 |
| Mail the Star posted to both | 12/27/98 14:12 | 27-Dec-97 14:12 | 27 December 2026 14:12 |
| The banner of what the Star printed | Submitted and Printed 1998-12-27 | | |

Mail already on a workstation's own disk keeps the date it was fetched with.
