# Interactive Terminal Service (ITS) against ITS 10.0

ITS 10.0's own code is on the Services 10 floppies (`ITServiceConfig.bcd`, November 1985, with
`InteractiveTerminalService.messages`): 40 modules, disassembled and decompiled with mesatools. ITS 5.0 (Services 5,
August 1984) is there too. Drongo's ITS follows ITS 10.0. The user guide (610E0290) and the booklet (610E02890) are
used for what is outside the code. The guide's wording differs from the code in places; the code wins.

| Modules | What they do | In Drongo |
|---|---|---|
| ITSTtyImpl, ITSTtyStreamImpl, ITSKeyImpl, ITSDisplayImpl, ITSTranslateImpl | keys, line ends, width, height, flow control, idle terminals | `src/its/tty.rs` |
| ITSParseImpl, ITSParsersImpl | commands, options, menus, message sets | `src/its/parse.rs`, `src/its/mail.rs` |
| ITSEditParserImpl | the field editor | `src/its/edit.rs` |
| ITSAccessImpl, ITSUserProfileImpl | logon, logoff, the user's profile | `src/its.rs`, `src/its/profile.rs` |
| ITSMailImpl, ITSMailInternalImpl, ITSRcvCmdsImpl, ITSSendCmdsImpl | mail | `src/its/mail.rs` |
| ITSFileCmdsImpl, ITSFilingImpl, ITSFileNameImpl, ITSFileMgrImpl | filing | `src/its/files.rs` |
| ITSXModemImpl, ITSReceiverImpl | XModem | `src/its/xmodem.rs` |
| ITSAscii860Impl | Xerox 860 documents to and from text | `src/its/x860.rs` |
| ITSPrintCmdsImpl, ITSPrintingImpl, ITSPrintFormatInfoImpl, ITSTextToIPressImpl, ITSInterpresserImpl | printing | `src/its/print.rs`, `src/print/pages.rs` |
| ITSOperatorImpl, ITSStableDataImpl | the service's own commands | `src/exec/its.rs` |
| ITSHelpCmdsImpl | help | `src/its.rs` |

## Session

- A new session begins on a line of its own: the banner, then `Type "?" and press RETURN to see the list of available
  commands.` The prompt is `> `.
- A command's words may be shortened. SPACE or ESC completes a word, RETURN runs the command once it is the only one
  left. `?` lists what fits what was typed. A command that can't be read stays after the prompt, to be mended.
- BACKSPACE or DEL shows `\` and the character taken back; CTRL-W the word in parentheses; CTRL-R shows the line again; CTRL-X
  drops it (`XXX`); CTRL-C cancels the command (` Cancelled.`). What is offered stands until something is typed over it.
- A page is Set Height lines, then `More text? (Y/N): `. A key counts from the last page on.
- CTRL-C stops output between lines. With flow control on, CTRL-S holds it and CTRL-Q lets it go. A line delay writes
  a few characters, then waits: 300 baud 5 and 4/20 s, 600 4 and 2/20, 1200 4 and 1/20, 2400 12, 4800 24, 9600 48.
- A terminal left alone is warned after 15 seconds before a logon and after 5 minutes after one, and disconnected
  after as long again. In the editor there are two more warnings' time.
- Logoff ends the session and leaves the terminal for the next one; Quit disconnects. Messages marked for deletion are
  counted first, `Confirm end of session? (Y/N): `. A session cut off deletes nothing.
- The profile is a file named by the user's full name, type 4310, in "ITS User Profiles" on their home File Service,
  lines of `name:value`. It is stored only when something changed.

## Mail

- `Message number(s): ` takes Current, Next, All, `-` (deleted), Undeleted, `*` (not displayed), Old, X (can't be
  shown), a number, `ntom`, up to 20 of them between commas. Ranges leave deleted messages out (for Undelete Message,
  the others). Delete, Undelete, Answer and Forward offer the current message. After a logon the current message is
  the last one listed.
- New mail is looked for every 30 seconds, before a prompt.
- Display shows To, Copies, Sender (when it is not whom the message is from), From, Subject, Answer to, In reply to,
  then `Note: ` and `Content:`. Names leave out the domain and organization the user has too.
- ITS makes messages in the old format: a mail note (up to 8000 characters), an 860 document or a text file. Drongo's
  Mail Service turns them into the new one as for any old client.
- Names no mailbox is found for, that can't be checked, and that are illegal are listed apart, then
  `Deliver anyway? (Y/N): `.

## Filing

- `(File Service:Domain:Organization)dir/dir/file!version`; `'` quotes a character. The current directory is shown as the
  File Service names it, with versions, and the service's domain and organization are left out where they are the user's:
  `(FS:)Notes!1`. A directory made again is another version. Delete File takes the lowest
  version unless one is named, the rest the highest.
- A file is stored as text or as an 860 document, with its note.
- XModem options: checksum or CRC, and whether an incomplete file is kept.

## Printing

- Printers are found through the Clearinghouse, on any server. What a printer has decides what is asked: paper sizes,
  stapling, two sides.
- Text is laid out with an inch of margin on every side, in Terminal15 (48 units of 1/720 inch a character, 90 a line),
  Elite12 and LetterGothic12 (60, 120), Pica10 (72, 135) or BoldfacePS (its own widths, 120). With line formatting
  None, a long line runs off the page.
- Interpress, text, 860 and Memorywriter files print. Errors that may pass are tried again every 15 seconds.

## Beside the real one

Services 10.0 with ITS 10.0 ran on an 8010 in Dunnock on Drongo's network, reached through an External Communication
Service port (see [GUESTS.md](../GUESTS.md)), and the same keys were typed to it and to Drongo's ITS: logon, logoff,
settings, help, every mail command, every file command but the transfers, Set Printing Options, Set Formatting Options
and Print File. Both used Drongo's Clearinghouse, Mail, File and Print Services. What the two showed is now the same but
for the version in the banner and what is listed below. The files of the two profiles have the same lines.

What the code alone had not shown: an offered value and its replacement stand apart as ` | `; a list to choose from is
shown again after a wrong answer; a yes-or-no answer ends at its twentieth character; mail is new until a logon lists
it, and `*` until it is displayed; a message's length counts its file and its note; dates are written out
(`Saturday, December 27, 1997 10:11 am`).

XModem, Print Local File and the idle warnings were not tried there.

## Where Drongo differs, on purpose

- A text file can be edited. ITS's help says so; its code refuses.
- XModem's filler at the end of a text file is dropped.
- The profile is written over. ITS deletes it and makes it again, so the real one needs the right to remove files from
  the drawer, which the guide doesn't give: without it the second logoff says `Storing user information...failed`.
- The help texts are shorter.
- `ASCII` is the only terminal type. ITS reads others from a terminal description file, which no source has.
- Mail is read from this server's Mail Service only.
- A Memorywriter document prints as its text, without its formatting codes.
- The trace, List Users and the resources are as in ITSOperatorImpl; Set Resources is Drongo's own name for the
  questions Run Service asks.

## ITS 5.0

ITS 5.0 is the same program without printing (Set Printing Options, Set Formatting Options, Print File, Print Local
File). It says "File Note" where 10.0 says "Mail Note", and asks `Send as a Xerox 860 Document? (Y/N): `. A terminal
can't tell the two apart, so there is nothing to keep.
