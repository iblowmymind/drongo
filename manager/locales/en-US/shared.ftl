### What several pages share: buttons, times, sizes, files, and why a control is off

## Buttons

shared-save = Save
shared-revert = Revert
shared-cancel = Cancel
shared-copy-command = Copy command
shared-clear = Clear
shared-dismiss = Dismiss
# In a list nothing is picked from yet.
shared-choose = Choose…

## Lists

# Rows shown of a long list, "1–100 of 3,122".
shared-page-of = { $first }–{ $last } of { $total }
# One page of a document at a time.
shared-page-one = { $page } of { $total }
shared-every-row = Every row

## Why a control is off, or a part of a page is empty. $scope is the access it needs (read, operate, admin).

shared-needs-scope = Needs { $scope } access
shared-too-old = Not supported by this server's version
shared-waiting-for-server = Waiting for the server
shared-nothing-reported = Nothing reported
shared-asking-server = Asking the server…
shared-collecting = Collecting…

## Times, in the largest two units: "4 h 12 m"

shared-duration-s = { $s } s
shared-duration-m = { $m } m
shared-duration-m-s = { $m } m { $s } s
shared-duration-h-m = { $h } h { $m } m
shared-duration-d-h = { $d } d { $h } h
# $span is a span of time, such as "4 h 12 m".
shared-ago = { $span } ago
shared-day-and-time = { $day } { $time }

## Sizes and numbers. $n is the number, already formatted.

shared-bytes-b = { $n } B
shared-bytes-kb = { $n } KB
shared-bytes-mb = { $n } MB
shared-bytes-gb = { $n } GB
shared-bytes-tb = { $n } TB
# Between the whole number and its fraction: "1.4 MB".
shared-decimal-point = .
# Between groups of three digits: "2,341".
shared-thousands-separator = ,
# Between the names in a list of rights.
shared-list-separator = {", "}
# In a graph's legend, the most a line reached: $value with its unit.
shared-peak = peak { $value }

## Files sent one after another. $title says what is being done ("Installing fonts").

shared-batch-progress = { $title }: { $at } of { $total }
shared-batch-change = { $batch }: { $item }
shared-batch-failed = { $failed } of { $total } could not be added:
# $what is a file's name, $why the reason it failed.
shared-batch-failure = { $what }: { $why }

## Files of this computer. $error is the system's reason.

shared-cannot-read = { $file } cannot be read: { $error }
shared-file-too-big = { $file } is { $size }; the server takes at most { $most }.
# The Save As dialog for a document's PDF.
shared-save-pdf-title = Save PDF
shared-pdf-filter = PDF document
shared-damaged-file = The server sent a damaged file.
shared-cannot-write = The file could not be written: { $error }
shared-cannot-save-in = The file could not be saved in { $folder }: { $error }
shared-too-many-copies = Too many copies of { $file } in { $folder }.

## Numbers typed: boot files and networks

shared-not-hexadecimal = { $text } is not a hexadecimal number.
shared-not-octal = { $text } is not an octal number.
shared-number-radix = End a hexadecimal number with H and an octal one with B.
shared-number-too-big = { $text } is more than 48 bits.
# $max is the largest one.
shared-network-number-range = A network number is 1 to { $max }.
