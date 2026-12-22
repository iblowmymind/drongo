## The Print Service page (src/ui/pages/print.rs).

print-title = Print Service
print-add-printer = Add Printer…

## A printer's queuing and printing switches.

## A printer's card.
print-delete-printer = Delete Printer…
print-delete-printer-title = Delete Printer
print-delete-printer-text = Delete the printer { $name }, its queue, history and files? This cannot be undone.
print-delete-printer-button = Delete
print-deleted-printer = Deleted printer { $name }
print-paper-letter = Letter
print-paper-legal = Legal
print-paper-a4 = A4
print-row-substitution = Font substitution
print-substitution-modern = Modern
print-substitution-classic = Classic
print-started-printing = Started printing on { $name }
print-started-queuing = Started queuing on { $name }

## A printer's documents.
print-tab-queue = Queue
print-tab-history = History
# The column of document numbers.
print-col-number = #
print-col-document = Document
print-col-sender = Sender
print-col-status = Status
print-col-pages = Pages
print-col-copies = Copies
print-col-submitted = Submitted
print-cancel-document = Cancel Document
# $id is the document's number, $name its name, $sender who sent it.
print-cancel-document-text = Cancel document { $id } ({ $name }) from { $sender }?
print-canceled-document = Canceled document { $id }
print-save-pdf = Save PDF
# $path is where the PDF was saved.
print-saved-pdf = Saved { $path }

## A printer's files.
print-col-size = Size

## Add Printer.
print-add-printer-title = Add Printer
print-add-printer-name = Name
print-add-printer-button = Add
print-added-printer = Added printer { $name }

## Stopping a printer's printing or queuing.
print-stop-printing-title = Stop Printing
print-stop-queuing-title = Stop Queuing
print-stop-reason = Reason
print-stop-button = Stop
print-stopped-printing = Stopped printing on { $name }
print-stopped-queuing = Stopped queuing on { $name }

## A printer's banner page, as the PS Executive's Set Banner offers it.
print-row-banner = Banner page
print-banner-copy = Every copy
print-banner-set = Every set of copies
print-banner-none = None

## A printer's default action: what this computer does with each document it finishes.
print-row-default-action = After printing
print-default-action-hint = What this computer does with each document the printer finishes, while the manager is open.
print-action-print = Print
print-action-dialog = Print Dialog
print-action-none = None
# Buttons under the History, for the chosen document.
print-print = Print
print-print-dialog = Print Dialog

## The table of printers, and the status bar.
print-col-printer = Printer
print-col-printing = Printing
print-col-queuing = Queuing
print-col-waiting = Waiting
# When the first document waiting was submitted.
print-col-oldest = Oldest
print-col-type = Type
print-col-paper = Paper
print-col-condition = Condition
print-tab-settings = Settings
print-printing-stopped = Printing stopped by { $by }
print-printing-stopped-because = Printing stopped by { $by }: { $reason }
print-queuing-stopped = Queuing stopped by { $by }
print-queuing-stopped-because = Queuing stopped by { $by }: { $reason }
print-start-printing = Start Printing
print-start-queuing = Start Queuing
print-stop-printing-ask = Stop Printing…
print-stop-queuing-ask = Stop Queuing…
print-cancel-ask = Cancel Document…
# A document's status and what the server says of it.
print-status-because = { $status }: { $message }
print-status-printers = { $count ->
    [one] { $count } printer
   *[other] { $count } printers
}, { $stopped } stopped
print-status-waiting = { $count ->
    [one] { $count } document waiting
   *[other] { $count } documents waiting
}

## The files tab: a printer's folders.
print-tab-files = Files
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
print-col-added = Added
# In red beside a font whose characters are encrypted.
print-font-encrypted = Encrypted
print-delete-file-ask = Delete File…
print-delete-file-title = Delete File
print-delete-file-text = Delete { $name } from { $printer }?
print-deleted-file = Deleted { $name }
print-test-pattern-ask = Print Test Pattern…
print-test-pattern-title = Print Test Pattern { $name }
print-printed-pattern = Sent test pattern { $name } to the printer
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

## The settings tab.
print-saved-settings = Saved the settings of { $name }
# A sheet of no named size, in millimeters.
print-paper-other = { $width } × { $length } mm
print-row-papers = Other papers
print-add-paper = Add Paper
print-remove-paper = Remove
print-other-size = Other Size…
print-paper-size-title = Other Size
print-paper-width = Width (mm)
print-paper-length = Length (mm)
# The page prints on the paper of its document.
print-paper-document = The document's
print-row-plex = Sides
print-plex-simplex = One side
print-plex-duplex = Two sides
print-plex-tumble = Two sides, short edge
print-row-on-run = When the service runs
print-on-run-start = Start
print-on-run-wait = Wait to be started
print-row-banner-detail = Banner page shows
print-row-banner-paper = Banner page paper
print-row-banner-master = Banner page design
# Drongo's own banner page, not a file of the printer.
print-banner-built-in = Built in
print-detail-terse = Terse
print-detail-verbose = Verbose
print-row-error-page = Error page
print-row-error-paper = Error page paper
print-change = Change…
print-set-button = Set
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

## The statistics tab.
print-tab-statistics = Statistics
print-reset-statistics = Reset Statistics
print-statistics-reset = Reset the statistics of { $name }
print-last-reset = Last reset
print-never-reset = Never
print-col-count = Count
print-col-since-reset = Since reset
print-col-since-start = Since start
print-col-total = Total

## What is done with documents.
print-col-priority = Priority
print-priority = Priority
print-set-priority = Set document { $id } to { $priority } priority
print-release-ask = Release…
print-release-title = Release { $name }
print-release-button = Release
print-released = Released document { $id }
print-cancel-all = Cancel All
print-cancel-all-ask = Cancel All…
print-cancel-all-text = Cancel every document waiting on { $name }?
print-canceled-all = Canceled every document waiting on { $name }
print-delete-all = Delete All
print-delete-all-ask = Delete All…
print-delete-all-text = Delete the whole history of { $name }, with its printed copies? This cannot be undone.
print-deleted-all = Deleted the history of { $name }
print-delete-document = Delete Document
print-delete-document-ask = Delete Document…
print-delete-document-text = Delete document { $id } ({ $name }) and its printed copy? This cannot be undone.
print-deleted-document = Deleted document { $id }

## What is done with a printer.
print-stop-when = Stop
print-stop-after = After the current document
print-stop-now = Immediately
print-shut-down = Shut Down Printer
print-shut-down-done = { $name } is in low power mode
print-wake-up = Wake Up Printer
print-woken-up = { $name } is warming up
print-low-power = Low power mode
print-diagnostic = Start Diagnostic
print-diagnostic-passed = { $name } passed the interface test
print-rename-ask = Rename Printer…
print-rename-title = Rename Printer
print-rename-button = Rename
print-renamed = Renamed { $name } to { $to }

print-preview = Preview
print-preview-none = No selection
print-preview-unavailable = This server can't draw previews
print-preview-unreadable = The picture can't be read
