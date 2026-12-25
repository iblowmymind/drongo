## The client's words.  Few of them, and each says one thing.

# What this language calls itself.
language-name = English
app-client = Drongo Client
app-not-kept = The server's address was not kept: { $why }

page-home = Home
page-files = File Manager
page-files-short = Files
page-mail = Mail Manager
page-mail-short = Mail
page-print = Print Manager
page-print-short = Print
page-desktop = Desktop
page-settings = Settings
page-document = Document
top-log-off = Log Off

logon-server = Server
logon-ended = Your session has ended.

home-recent = Recent Documents
home-mail = Mail
home-new = { $count } new
home-no-mail = No mail
home-printing = Printing
home-nothing-printing = Nothing is printing
home-documents = { $count ->
    [one] { $count } document
   *[other] { $count } documents
}
home-pages = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}

job-queued = Queued
job-formatting = Formatting
job-completed = Completed
job-warnings = Completed with warnings
job-unknown = Unknown
job-aborted = Aborted
job-canceled = Canceled
job-held = Held

problem-unreachable = The server does not answer. Trying again…
problem-logged-off = Your session has ended.
problem-wrong-password = The name or password is incorrect.
problem-not-understood = The server is of another version.
problem-not-found = It is no longer there.
problem-not-allowed = You don't have access to it.
problem-in-use = It is in use.
problem-not-a-folder = It is not a folder.
problem-name-taken = The name is taken.
problem-bad-name = The name is not allowed.
problem-drawer-full = The drawer is full.
problem-disk-full = The disk is full.
problem-into-itself = A folder does not go into itself.
problem-too-large = It is too large.
problem-damaged = It is damaged.
problem-no-mailbox = You have no mailbox on this server.
problem-no-mail-service = The Mail Service is not running.
problem-mailbox-in-use = A workstation is reading your mail. Try again in a moment.
problem-no-recipient = The message is to nobody.
problem-unknown-names = Not found: { $names }
problem-unknown-characters = Xerox mail has no { $characters }
problem-too-long = The message is too long.
problem-document-password = The password is incorrect.
problem-unknown-type = It can't be opened here.
problem-too-late = It has printed already.
problem-held = It is held.
problem-not-kept = It is no longer kept.
problem-unknown-font = A font is missing.
problem-empty = It is empty.
problem-queue-full = The printer's queue is full.
problem-failed = The server could not do it.

form-pcfa = PC File Access
form-raw = Raw files

transfer-upload = Upload { $name }
transfer-download = Download { $name }
transfer-copy = Copy { $name }
transfer-move = Move { $name }
transfer-saved = Saved as { $name }
transfer-stored = Stored as { $name } (version { $version })

files-volumes = Volumes
files-upload = Upload
files-upload-menu = Upload…
files-download = Download
files-download-as = Download as
files-filter = Filter
files-inspector = Inspector
files-activity = Activity
files-clear = Clear
files-waiting = Waiting
files-under-way = Under way
files-so-far = { $done } of { $size }
files-list = List
files-icons = Icons
files-refresh = Refresh
files-up = Up
files-path = Path
files-opening = Opening…
files-empty = Empty
files-none-match = No matches
files-no-access = You don't have access to this drawer.
files-name = Name
files-size = Size
files-type = Type
files-folder = Folder
files-mail-note = Mail Note
files-version = Ver
files-version-long = Version
files-modified = Modified
files-owner = Owner
files-access = Access
files-access-owner = Owner
files-access-none = None
files-access-read = read
files-access-write = write
files-access-add = add
files-access-remove = remove
# $shown is $count with its thousands apart.
files-pages = { $count ->
    [one] { $shown } page
   *[other] { $shown } pages
}
files-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}
files-items-selected = { $some } of { $count ->
    [one] { $count } item
   *[other] { $count } items
} selected
files-drawers = { $count ->
    [one] { $count } drawer
   *[other] { $count } drawers
}
files-drawers-selected = { $some } of { $count ->
    [one] { $count } drawer
   *[other] { $count } drawers
} selected
files-many = { $count } items
files-failed = { $count } failed
files-no-selection = No selection
files-save = Save
files-revert = Revert
files-created = Created
files-created-by = Created by
files-modified-by = Modified by
files-read = Read
files-read-by = { $when } by { $who }
files-where = Where
files-open = Open
files-print = Print…
files-cut = Cut
files-copy = Copy
files-paste = Paste
files-new-folder = New Folder…
files-new-folder-title = New Folder
files-create = Create
files-rename = Rename
files-rename-title = Rename
files-rename-menu = Rename…
files-delete = Delete
files-delete-title = Delete
files-delete-menu = Delete…
files-delete-one = Delete { $name } (version { $version })? This cannot be undone.
files-delete-many = Delete { $count } items? This cannot be undone.

document-back = Back
document-before = Previous page
document-next = Next page
document-page = { $page } of { $count }
document-damaged = This document is damaged.
document-fit-width = Fit width
document-fit-page = Fit page
document-two-pages = Two pages
document-entries = Entries
document-print-title = Print { $name }
document-print-button = Print
document-all-pages = All
document-from = From
document-to = to
document-paper = Paper
document-own-paper = The document's
document-sides = Sides
document-one-side = One side
document-both-sides = Both sides

desktop-none = You have no stored desktop.
desktop-stored = Stored { $when }
desktop-close = Close

mail-messages = { $count ->
    [one] { $count } message
   *[other] { $count } messages
}
mail-messages-new = { $count ->
    [one] { $count } message
   *[other] { $count } messages
}, { $new } new
mail-from = From
mail-to = To
mail-copies = Copies
mail-date = Date
mail-damaged = Damaged
mail-new = New Message
mail-subject = Subject
mail-files = Files
mail-text = Text
mail-send = Send
mail-sent = Sent
mail-reply = Reply
mail-reply-all = Reply All
mail-forward = Forward
mail-forwarded = Forwarded message
mail-leave-out = Leave out { $name }
mail-discard = Discard
mail-discard-title = Discard Message
mail-discard-words = Discard this message?
mail-delete-title = Delete Message
mail-delete-words = Delete { $subject }? This cannot be undone.
mail-delete-no-subject = Delete this message? This cannot be undone.

print-all-printers = All Printers
print-idle = Idle
print-none-waiting = No documents waiting
print-waiting = { $count ->
    [one] { $count } document waiting
   *[other] { $count } documents waiting
}
print-queue = Queue
print-history = History
print-document = Document
print-printer = Printer
print-status = Status
print-pages = Pages
print-copies = Copies
print-submitted = Submitted
print-finished = Finished
print-cancel = Cancel Document…
print-cancel-title = Cancel Document
print-cancel-one = Cancel { $name }?
print-release = Release…

settings-appearance = Appearance
settings-system = System
settings-light = Light
settings-dark = Dark
settings-language = Language
settings-follow-system = Follow the system
settings-printing = Printing
settings-one-pane = One pane
settings-two-panes = Two panes
settings-downloads = Downloads
settings-save-as = Save files as
