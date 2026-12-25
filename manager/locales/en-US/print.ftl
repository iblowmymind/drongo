### The Print Service page

## The page

print-add-printer = Add Printer…
print-tab-queue = Queue
print-tab-history = History
print-tab-files = Files
print-tab-settings = Settings
print-tab-statistics = Statistics
print-status-printers = { $count ->
    [one] { $count } printer
   *[other] { $count } printers
}, { $stopped } stopped
print-status-waiting = { $count ->
    [one] { $count } document waiting
   *[other] { $count } documents waiting
}

## The printers

print-col-printer = Printer
print-col-type = Type
print-col-condition = Condition
print-col-printing = Printing
print-col-queuing = Queuing
print-col-waiting = Waiting
# When the first document waiting was submitted.
print-col-oldest = Oldest
print-col-paper = Paper
print-model-4045 = 4045 Laser CP
print-model-color = True Color Laser Printer
print-low-power = Low power mode
print-printing-stopped = Printing stopped by { $by }
print-printing-stopped-because = Printing stopped by { $by }: { $reason }
print-queuing-stopped = Queuing stopped by { $by }
print-queuing-stopped-because = Queuing stopped by { $by }: { $reason }

## A printer's menu

print-start-printing = Start Printing
print-start-queuing = Start Queuing
print-stop-printing-ask = Stop Printing…
print-stop-queuing-ask = Stop Queuing…
print-shut-down = Shut Down Printer
print-wake-up = Wake Up Printer
print-diagnostic = Start Diagnostic
print-rename-ask = Rename Printer…
print-delete-printer = Delete Printer…

## Queue and History

# The column of document numbers.
print-col-number = #
print-col-document = Document
print-col-sender = Sender
print-col-status = Status
print-col-priority = Priority
print-col-pages = Pages
print-col-copies = Copies
print-col-submitted = Submitted
# A document's status and what the server says of it.
print-status-because = { $status }: { $message }

## A document's status

print-job-queued = Queued
print-job-formatting = Formatting
print-job-completed = Completed
print-job-completed-with-warnings = Completed with warnings
print-job-unknown = Unknown
print-job-rejected = Rejected
print-job-aborted = Aborted
print-job-canceled = Canceled
print-job-held = Held

## A document's priority, as the Executive names them

print-priority = Priority
print-priority-sa-low = SALow
print-priority-low = Low
print-priority-normal = Normal
print-priority-high = High
print-priority-sa-high = SAHigh
print-priority-system-higher = System Higher

## A document's buttons

print-print = Print
print-print-dialog = Print Dialog
print-save-pdf = Save PDF
print-release-ask = Release…
print-cancel-ask = Cancel Document…
print-cancel-all-ask = Cancel All…
print-delete-document-ask = Delete Document…
print-delete-all-ask = Delete All…

## The preview

print-preview = Preview
print-preview-open = Open
print-preview-none = No selection
print-preview-unavailable = Not supported by this server's version
print-preview-unreadable = The picture cannot be read

## Files

print-file-filter = Filter files
print-add-files = Add Files…
# The file picker's title.
print-add-files-title = Add Files
print-add-folder = Add Folder…
# The folder picker's title.
print-add-folder-title = Add Folder
print-adding-files = Adding files
print-added-files = { $count ->
    [one] Added { $count } file.
   *[other] Added { $count } files.
}
print-col-file = File
print-col-size = Size
print-col-added = Added
# In red beside a font whose characters are encrypted.
print-font-encrypted = Encrypted
print-test-pattern-ask = Print Test Pattern…
print-test-pattern-title = Print Test Pattern { $name }
print-printed-pattern = Sent test pattern { $name } to the printer
print-delete-file-ask = Delete File…
print-delete-file-title = Delete File
print-delete-file-text = Delete { $name } from { $printer }?
print-deleted-file = Deleted { $name }

## The folders

print-folder-bp = Break Pages
print-folder-fnt = Fonts (FNT)
print-folder-frm = Forms (FRM)
print-folder-img = Raster Images (IMG)
print-folder-lib = Printing Utilities (LIB)
print-folder-lgo = Logos (LGO)
print-folder-seq = Sequential Media (SEQ)
print-folder-spl = Special Features (SPL)
print-folder-tp = Test Patterns
print-folder-xcs = Print Masters (XCS)

## Settings

print-row-default-action = Print on this computer
print-action-none = Never
print-action-print = Automatically
print-action-dialog = With the print dialog
print-row-papers = Other papers
print-paper-letter = Letter
print-paper-legal = Legal
print-paper-a4 = A4
# A sheet of no named size, in millimeters.
print-paper-other = { $width } × { $length } mm
# The page prints on the paper of its document.
print-paper-document = The document's
print-add-paper = Add Paper
print-remove-paper = Remove
print-other-size = Other Size…
print-paper-size-title = Other Size
print-paper-width = Width (mm)
print-paper-length = Length (mm)
print-row-plex = Sides
print-plex-simplex = One side
print-plex-duplex = Two sides
print-plex-tumble = Two sides, short edge
print-row-on-run = Start printing
print-on-run-start = With the service
print-on-run-wait = Manually
print-row-substitution = Font substitution
print-substitution-modern = Modern
print-substitution-classic = Classic
print-change = Change…
print-set-button = Set
print-saved-settings = Saved the settings of { $name }

## Settings: the banner page and the error page

print-row-banner = Banner page
print-banner-copy = Every copy
print-banner-set = Every set of copies
print-banner-none = None
print-row-banner-detail = Banner page shows
print-detail-terse = Terse
print-detail-verbose = Verbose
print-row-banner-paper = Banner page paper
print-row-banner-master = Banner page design
# Drongo's own banner page, not a file of the printer.
print-banner-built-in = Built in
print-row-error-page = Error page
print-row-error-paper = Error page paper

## Settings: the remote directory and the target Print Service

print-row-directory = Remote directory
print-directory-none = None
print-directory-as = { $path } as { $user }
print-directory-path = Directory
print-directory-user = User
print-password = Password
print-set-directory = Set the remote directory of { $name }
print-row-target = Target Print Service
print-target-none = None
print-target-name = Name or address
print-set-target = Set the target Print Service
print-target-unreached = The target Print Service is set but did not answer

## Statistics

print-col-count = Count
print-col-since-reset = Since reset
print-col-since-start = Since start
print-col-total = Total
print-last-reset = Last reset
print-never-reset = Never
print-reset-statistics = Reset Statistics
print-statistics-reset = Reset the statistics of { $name }

## Add, Rename and Delete Printer

print-add-printer-title = Add Printer
print-add-printer-name = Name
print-add-printer-button = Add
print-added-printer = Added printer { $name }
print-rename-title = Rename Printer
print-rename-button = Rename
print-renamed = Renamed { $name } to { $to }
print-delete-printer-title = Delete Printer
print-delete-printer-text = Delete the printer { $name }, its queue, history and files? This cannot be undone.
print-delete-printer-button = Delete
print-deleted-printer = Deleted printer { $name }

## Stop Printing and Stop Queuing

print-stop-printing-title = Stop Printing
print-stop-queuing-title = Stop Queuing
print-stop-when = Stop
print-stop-after = After the current document
print-stop-now = Immediately
print-stop-reason = Reason
print-stop-button = Stop

## Cancel, release and delete documents

print-cancel-document = Cancel Document
# $id is the document's number, $name its name, $sender who sent it.
print-cancel-document-text = Cancel document { $id } ({ $name }) from { $sender }?
print-cancel-all = Cancel All
print-cancel-all-text = Cancel every document waiting on { $name }?
print-release-title = Release { $name }
print-release-button = Release
print-delete-document = Delete Document
print-delete-document-text = Delete document { $id } ({ $name }) and its printed copy? This cannot be undone.
print-delete-all = Delete All
print-delete-all-text = Delete the whole history of { $name }, with its printed copies? This cannot be undone.

## What Activity says. $name is the printer's name, $id a document's number.

print-started-printing = Started printing on { $name }
print-started-queuing = Started queuing on { $name }
print-stopped-printing = Stopped printing on { $name }
print-stopped-queuing = Stopped queuing on { $name }
print-shut-down-done = Shut down { $name }
print-woken-up = Woke up { $name }
print-diagnostic-passed = { $name } passed the interface test
# $path is where the PDF was saved.
print-saved-pdf = Saved { $path }
print-canceled-document = Canceled document { $id }
print-canceled-all = Canceled every document waiting on { $name }
print-released = Released document { $id }
print-set-priority = Set document { $id } to { $priority } priority
print-deleted-document = Deleted document { $id }
print-deleted-all = Deleted the history of { $name }

## Documents printed on this computer. $name is the document's name.

# $name is the document's name.
print-here-printed = Printed { $name } on this computer's default printer
print-here-dialog-opened = Opened the print dialog for { $name }
print-here-failed = { $name } could not be printed here: { $error }
print-here-no-answer = the server did not answer
print-here-no-folder = there is no folder for it ({ $error })
# $program is a system command, such as lpr.
print-here-cannot-run = { $program } could not be run ({ $error })
