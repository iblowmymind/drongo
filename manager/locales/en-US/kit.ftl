## What the pages share: src/ui/kit.rs

kit-remove-server-title = Remove Server
kit-remove-server-text = Stop managing { $server }? The server keeps running and nothing on it changes; its token is forgotten here.
kit-remove-server-button = Remove

## Why a control is off. $scope is the access a token needs (read, operate, admin).
kit-needs-scope = Your token can't do this. It needs { $scope } access.
kit-too-old = This server's Drongo is too old for this.
kit-waiting-for-server = Waiting for the server.

kit-asking-server = Asking the server…
kit-collecting = Collecting…
kit-dismiss = Dismiss

## Spans of time, in the largest two units: "4 h 12 m".
kit-duration-s = { $s } s
kit-duration-m = { $m } m
kit-duration-m-s = { $m } m { $s } s
kit-duration-h-m = { $h } h { $m } m
kit-duration-d-h = { $d } d { $h } h
# $span is a span of time, such as "4 h 12 m".
kit-ago = { $span } ago

## Sizes. $n is the number, already formatted.
kit-bytes-b = { $n } B
kit-bytes-kb = { $n } KB
kit-bytes-mb = { $n } MB
kit-bytes-gb = { $n } GB
kit-bytes-tb = { $n } TB
# Between the whole number and its fraction: "1.4 MB".
kit-decimal-point = .
# Between groups of three digits: "2,341".
kit-thousands-separator = ,

## A part of a page that is missing. $subject says which part, so each
## language can word the whole sentence; $scope is the access a token needs.
kit-unavailable-scope = { $subject ->
    [backups] Your token can't see backups. It needs { $scope } access.
    [boot-requests] Your token can't see boot requests. It needs { $scope } access.
    [circuits] Your token can't see circuits. It needs { $scope } access.
    [executive] Your token can't see the Executive. It needs { $scope } access.
    [executives] Your token can't see Executives. It needs { $scope } access.
    [files] Your token can't see files. It needs { $scope } access.
    [fonts] Your token can't see fonts. It needs { $scope } access.
    [mailboxes] Your token can't see mailboxes. It needs { $scope } access.
    [messages] Your token can't see messages. It needs { $scope } access.
    [ports] Your token can't see ports. It needs { $scope } access.
    [printers] Your token can't see printers. It needs { $scope } access.
    [sessions] Your token can't see client sessions. It needs { $scope } access.
    [tokens] Your token can't see tokens. It needs { $scope } access.
    [volumes] Your token can't see volumes. It needs { $scope } access.
    [monitored] Your token can't see monitored servers. It needs { $scope } access.
    [terminal] Your token can't see the Interactive Terminal Service. It needs { $scope } access.
    [databases] Your token can't see Librarian databases. It needs { $scope } access.
    [remote-batch] Your token can't see the Remote Batch Service. It needs { $scope } access.
    [gateway] Your token can't see the 850/860 Gateway Service. It needs { $scope } access.
    [monitoring] Your token can't see the Communications Monitoring Service. It needs { $scope } access.
    [ar-systems] Your token can't see AR systems. It needs { $scope } access.
   *[other] Your token can't see this. It needs { $scope } access.
}
kit-unavailable-old = { $subject ->
    [backups] This server's Drongo is too old to show backups.
    [boot-requests] This server's Drongo is too old to show boot requests.
    [circuits] This server's Drongo is too old to show circuits.
    [executive] This server's Drongo is too old to show the Executive.
    [executives] This server's Drongo is too old to show Executives.
    [files] This server's Drongo is too old to show files.
    [fonts] This server's Drongo is too old to show fonts.
    [mailboxes] This server's Drongo is too old to show mailboxes.
    [messages] This server's Drongo is too old to show messages.
    [ports] This server's Drongo is too old to show ports.
    [printers] This server's Drongo is too old to show printers.
    [sessions] This server's Drongo is too old to show client sessions.
    [tokens] This server's Drongo is too old to show tokens.
    [volumes] This server's Drongo is too old to show volumes.
    [monitored] This server's Drongo is too old to show monitored servers.
    [terminal] This server's Drongo is too old to show the Interactive Terminal Service.
    [databases] This server's Drongo is too old to show Librarian databases.
    [remote-batch] This server's Drongo is too old to show the Remote Batch Service.
    [gateway] This server's Drongo is too old to show the 850/860 Gateway Service.
    [monitoring] This server's Drongo is too old to show the Communications Monitoring Service.
    [ar-systems] This server's Drongo is too old to show AR systems.
   *[other] This server's Drongo is too old to show this.
}
kit-unavailable-none = { $subject ->
    [backups] No backups reported yet.
    [boot-requests] No boot requests reported yet.
    [circuits] No circuits reported yet.
    [executive] No Executive reported yet.
    [executives] No Executives reported yet.
    [files] No files reported yet.
    [fonts] No fonts reported yet.
    [mailboxes] No mailboxes reported yet.
    [messages] No messages reported yet.
    [ports] No ports reported yet.
    [printers] No printers reported yet.
    [sessions] No client sessions reported yet.
    [tokens] No tokens reported yet.
    [volumes] No volumes reported yet.
    [monitored] No monitored servers reported yet.
    [terminal] Nothing reported yet about the Interactive Terminal Service.
    [databases] No Librarian databases reported yet.
    [remote-batch] Nothing reported yet about the Remote Batch Service.
    [gateway] Nothing reported yet about the 850/860 Gateway Service.
    [monitoring] Nothing reported yet about the Communications Monitoring Service.
    [ar-systems] No AR systems reported yet.
   *[other] Nothing reported yet.
}

## Files sent one after another. $title says what is being done ("Installing fonts").
kit-batch-progress = { $title }: { $at } of { $total }
kit-batch-failed = { $failed } of { $total } could not be added:
# $what is a file's name, $why the reason it failed.
kit-batch-failure = { $what }: { $why }

## Boot file numbers, typed. $text is what was typed.
kit-not-hexadecimal = { $text } is not a hexadecimal number.
kit-not-octal = { $text } is not an octal number.
kit-number-radix = End a hexadecimal number with H (or start it with 0x) and an octal one with B.
kit-number-too-big = { $text } is more than 48 bits.

## Files of this computer. $error is the system's reason.
kit-cannot-read = { $file } cannot be read: { $error }
kit-file-too-big = { $file } is { $size }; the server takes at most { $most }.
# The Save As dialog for a document's PDF.
kit-save-pdf-title = Save PDF
kit-pdf-filter = PDF document
kit-damaged-file = The server sent a damaged file.
kit-cannot-write = The file could not be written: { $error }
kit-cannot-save-in = The file could not be saved in { $folder }: { $error }
kit-too-many-copies = Too many copies of { $file } in { $folder }.

# In a graph's legend, the most a line reached: $value with its unit.
kit-peak = peak { $value }
kit-batch-change = { $batch }: { $item }
kit-day-and-time = { $day } { $time }
