# Interactive Terminal Service (ITS): what the manuals say

No ITS code survives in Services 11.2, SDS 12 or SDS 14, so Drongo's ITS follows
the Interactive Terminal Service User Guide 10.0 (610E0290) and the ITS
booklet (610E02890). Page references are to the user guide.

## Session

- Banner: "Interactive Terminal Service x.x." Prompt `>`. "?" lists commands.
- Line editing is teletypewriter style: BACKSPACE (or CTRL-H) echoes `\` and
  the character taken back (`>lig\g\i\l`); CTRL-W takes back a word and
  echoes it in parentheses (`>lig(lig)`).
- Logon: "Your name please:" then "Your password:" (stars). Then
  "Retrieving user information for <name>... done", "Current filing
  directory set to: (<FS>)<dir>", "Current printer set to:<PS>", "Checking
  your mail box. Your mail box is empty." / "You have new mail." with the
  list of new messages. Only the first 200 messages are reachable.
- User profile: a file on a File Service keeps the display settings, the
  printer and the current directory; stored at logoff ("Storing user
  information").
- Logoff keeps the connection; Quit ends it: "Storing user information",
  "Good-bye."
- Display format: Set Height (2-200 or 0, default 24), Set Width (10-200 or
  0, default 79), Set Flow Control ("On (Y/N):", "Line delay needed
  (Y/N):", "Line Speed (300, 600, 1200, 2400, 4800, 9600): 1200"), Set
  Padding (1-100, default 0).

## Mail (after logon, with a mailbox)

Commands: Answer, Create Message, Delete Message, Display Message, Forward,
List Mailbox, Undelete Message.

- Message numbers are fixed for the session. "Enter message number(s):"
  takes Current, Next, All, Deleted, Undeleted, `*` (undisplayed), Old
  (displayed), `x` (undisplayable), a number, `n to m` (no spaces, may
  decrease), and comma lists ("c,11to14,*"). Words may be shortened.
  Ranges skip deleted messages except for Undelete. Delete offers the last
  displayed number as a default; typing replaces it, shown as `2 _ 1`.
- Create Message: "To:" (comma list; own domain by default), "Copies:",
  "Subject:" (required), "Text (press ESC to terminate):", then
  "(Display, Append, Edit, Help, or RETURN to Deliver):", then "Send as
  (Xerox 860, Mail Note, Text): Text", then "Parsing... sending... message
  sent." A bad recipient: told, with the choice to send anyway.
- List Mailbox: "<n> * <date> <From or To: name> <subject> (<chars>)"; `*` =
  not yet displayed.
- Display Message: "Message <n>:", "Date:", "To:", "Copies:", "Sender:",
  "From:", "Subject:", "Answer to:", then "Note:" (text) or "Content:"
  (860 document), then the text; paged with "More text? (Y/N):".
- Delete Message: default = last message worked on; "2 messages marked for
  deletion: 1, 3." Deletion happens at logoff; numbers change next session.
  List shows a deleted message with `-` after its number.
- Undelete Message: "Message 1 no longer marked for deletion."
- Answer: "Enter message number(s): <last>"; shows the message line, then
  "Copies: <you>" (prefilled, may add), then "Enter message text (press ESC
  to terminate):", then the deliver menu. Subject "Re: <subject>".
- Forward: "Message number(s): <last>", shows the message line, "To:",
  "Copies:", "Text (press ESC to terminate):" (a comment before the
  forwarded message), then the deliver menu.
- Edit (from the deliver menu): "Field (All, Subject, To, From, Copies,
  Answer to, Text, Help):", then the field's text to edit; CTRL-F find
  (space, a character, or "Pattern (press ESC to terminate):", RETURN = end
  of line), CTRL-W delete word before (echoed in parentheses), typing
  inserts, CTRL-R redisplays; ESC ends: "Continue editing? (Y/N):".
- Append: "Text (press ESC to terminate):" adds to the end.
- Display (from the deliver menu): the message as it will be received.
- Send as: Xerox 860 (shown as "Content:"), Mail Note, Text (shown as
  "Note:").

## Filing

- Pathnames: "(File Service:Domain:Organization)dir/dir/file"; partial
  pathnames are relative to the current directory. Name characters other
  than `! # * , /` are allowed; they may be quoted with `'`. Versions are
  `!n`; Delete takes the lowest version unless one is named, everything else
  the highest.
- Commands: Copy Directory, Create Directory, Delete Directory, List
  Directory, Move Directory, Set Current Directory, Copy File, Create File,
  Delete File, Display File, Edit File, Move File, Retrieve File, Store File,
  List File Attributes, Set XModem Options.
- Set Current Directory: "Directory Name:" -> "Current Directory set to:
  (Franklin:West:Greatco)Publications!1/Guide to Usage!1" (kept in the
  profile).
- Create File: "File Name:", "Note (press ESC to terminate):" (up to 8000
  characters, may be empty), "Content (press ESC to terminate):", then
  "(Display, Append, Edit, Store): Store"; Edit asks "Field (All, Name,
  Note, Content, Help):"; Store asks "Store file as a (text, Xerox 860)
  file:text" -> "<name> has been created."
- Copy File: "From File:", "To File:" -> "<a> has been copied to <b>."
- Delete File: "File Name:" -> "<name> has been deleted." (lowest version
  unless one is named).
- List File Attributes: "File Name:" -> "File Name: <n>!<v>", "File Type:
  <Xerox 860|...>", "Content Size: <n> Bytes", "Creation Date: 23-May-84
  13:03:36 PDT", "Modification Date: ...".
- Display File: "File Name:" then the contents (860 files, text; a 6085/8010
  document's cover sheet only; unspecified files cannot be shown).
- Edit File: "File Name:" then "(Display, Append, Edit, Store):".
- Move File: "From File:", "To File:" -> "<a> has been moved to <b>." (also
  renames).
- Create Directory: "Directory Name:" -> "<name> has been created."
- Copy Directory: "From Directory:", "To Directory:" -> "<a> has been copied
  to <b>."
- Delete Directory: "Directory Name:" -> "<name> has been deleted."; not
  empty: "Directory is not empty. Proceed anyway?"
- List Directory: "Directory Name: <current>" (prefilled) -> "Directories:"
  list, "Files:" list with `!v`.
- Move Directory: "From Directory:", "To Directory:" -> "<a> has been moved
  to <b>."
- Set XModem Options: "(CRC or Checksum): Checksum", "Delete incomplete
  files on end of transmission (Y/N):" (defaults checksum, yes).
- Retrieve File: "From File:"; an 860 file asks "This document is in Xerox
  860 format. Do you want it converted to plain text (Y/N)?"; "Ready to
  retrieve file, start receiver." (XModem send), RETURN when done -> "File
  transferred."
- Store File: "To File:", "File Type (Interpress,Xerox 860, Memorywriter,
  Mail Note, Text, Unspecified): Unspecified"; 860: "Do you wish to convert
  this file from plain text to Xerox 860 format (Y/N)?"; "Ready to store
  file, start sender." (XModem receive), RETURN -> "File transferred."

## Printing

- Print File (a File Service file), Print Local File (sent from the
  terminal), Set Formatting Options, Set Printing Options (kept in the user
  profile).
- Set Printing Options: "Printer Name:", "Message:" (banner; telecopier
  numbers between `//`), then page numbers, copies, paper size, stapling,
  two-sided (stored in the profile).
  Exact prompts: "Pages to be Printed: (Specified, All): All", "Copies to be
  printed: 1", "Paper Size set to: US Letter" (a list when the printer has
  several; stapling and two-sided asked when it has them).
- Set Formatting Options: "Paper Orientation (Vertical, Horizontal):
  vertical", "Line Formatting (Justify, Auto Carriage Return, None): None",
  "Font (Terminal15, Elite12, LetterGothic12, Pica10, BoldfacePS): Elite12".
- Print File: "From File:" -> "File is in interpress format...sending to
  the printer... sent." or "File is being converted to Interpress
  format... sending to printer... sent." Only Interpress, Memorywriter and
  text print; not 6085/8010 or 860 documents.
- Print Local File: "File Type (Interpress, Memorywriter, Text):", "Ready to
  store file. Start sender.", "Press RETURN when file transfer is
  complete." -> "File transferred." then the sending line.

## Help

- `?` at the prompt: "Possible commands are: help, logoff, quit, set height,
  set width, set padding, set terminal, set flow control, list mailbox,
  display message, delete message, undelete message, create message,
  answer, forward, set current directory, create directory, delete
  directory, copy directory, move directory, list directory, create file,
  edit file, delete file, copy file, move file, display file, retrieve
  file, list file attributes, set XModem options, store file, set printing
  options, print file, print local file, set formatting options."
- Help: "Available help options are:" 1-15 (General information on dealing
  with ITS; How messages are organized; Logon, Logoff, and Quit commands;
  Set Height, Set Width, Set Padding, and Set Terminal commands; Check your
  mail: List Mailbox and Display Message commands; Deleting and undeleting
  messages; Creating messages to send: Create Message, Answer, and Forward
  commands; Editing, displaying, or appending to a message before delivery;
  Basics about files and directories; Creating, editing, displaying, and
  copying files; Creating, copying, and listing directories; Transfer file
  from terminal; Basics about printing; Printing files; Printing files from
  your personal computer), "Enter choice number (or enter 0 to exit):",
  paged with "More text? (Y/N):".
- Delete of a range counts only those newly marked: "4 messages marked for
  deletion: 1, 2, 4, 5."

## Messages (chapter 8, selected)

"Ambiguous." / "Possible commands or options are: <names>"; "Cancel command
without delivering message? (Y/N):"; "Cancel Forward command? (Y/N):";
"Cannot establish connection to file service."; "Clearinghouse problem.";
"Command timed out. Type any character to maintain connection.";
"Connection terminated by operator."; "Directory name required.";
"Failed: Could not find a mail service. Try later."; "Failed: Could not
find your mailbox."; "Failed: Could not find your user name."; "Failed:
Current directory not set."; "Failed: Name given is not a directory.";
"Failed: Name given is not a file."; "Failed: n: message number reference
invalid."; "Failed: n: message out of range."; "Failed: No room in Mail
Service for your message."; "Failed: You have no mail folder."; "File
already in use."; "File in use by another user."
