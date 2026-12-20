## The Print Service page (src/ui/pages/print.rs).

print-title = Print Service
# The page's note when documents wait; $count is how many, over every printer.
print-header-waiting = { $count } waiting
print-add-printer = Add Printer…
print-no-printers = No printers yet
print-no-printers-hint = Workstations print to a printer of this server, and each printer saves what it prints as PDF. Add one with Add Printer, named as workstations should see it.

## A printer's queuing and printing switches.
print-switch-started = Started
# $by is who stopped it.
print-switch-stopped-by = Stopped by { $by }
# $by is who stopped it, $reason the reason they gave.
print-switch-stopped-by-because = Stopped by { $by }: { $reason }

## A printer's card.
print-delete-printer-tip = Delete Printer…
print-delete-printer-not-allowed = Your token can't delete printers.
print-delete-printer-title = Delete Printer
print-delete-printer-text = Delete the printer { $name }, its queue, history and fonts? This cannot be undone.
print-delete-printer-button = Delete
print-deleted-printer = Deleted printer { $name }
print-row-queuing = Queuing
print-row-printing = Printing
print-row-waiting = Waiting
print-documents-waiting = { $count ->
    [one] { $count } document
   *[other] { $count } documents
}
print-row-paper = Paper
print-paper-letter = Letter
print-paper-legal = Legal
print-paper-a4 = A4
# $paper is the paper's label (Letter, Legal, A4).
print-set-paper = Set { $name } to { $paper } paper
print-row-printer = Printer
# $model is the printer model's description, as "4045 Laser CP".
print-set-model = Set { $name } to print on the { $model }
print-row-substitution = Font substitution
print-substitution-modern = Modern
print-substitution-classic = Classic
# $fonts is the substitution's label (Modern, Classic).
print-set-substitution = Set { $name } to { $fonts } fonts
print-stop-printing-button = Stop Printing…
print-stop-queuing-button = Stop Queuing…
print-start-printing = Start Printing
print-start-queuing = Start Queuing
print-started-printing = Started printing on { $name }
print-started-queuing = Started queuing on { $name }

## A printer's documents.
# $printer is the printer's name.
print-documents-on = Documents on { $printer }
print-tab-queue = Queue
print-tab-history = History
print-filter-hint = Filter by document or sender
print-queue-empty = Nothing is waiting.
print-history-empty = No documents printed yet.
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
print-fetching-pdf = Fetching the PDF…
# $path is where the PDF was saved.
print-saved-pdf = Saved { $path }

## A printer's Interpress fonts.
print-fonts-title = Interpress fonts
print-install-fonts = Install Fonts…
# The file picker's title.
print-install-fonts-title = Install Fonts
print-install-font-folder = Install Font Folder…
# The folder picker's title.
print-install-font-folder-title = Install Font Folder
print-installing-fonts = Installing fonts
print-installed-fonts = { $count ->
    [one] Installed { $count } font.
   *[other] Installed { $count } fonts.
}
print-no-fonts = No fonts installed yet.
print-col-font = Font
print-col-size = Size

## Add Printer.
print-add-printer-title = Add Printer
print-add-printer-name = Name
# An example printer name.
print-add-printer-name-hint = Raven
print-add-printer-button = Add
print-added-printer = Added printer { $name }

## Stopping a printer's printing or queuing.
print-stop-printing-title = Stop Printing
print-stop-queuing-title = Stop Queuing
print-stop-printing-hint = Documents keep queuing but none print until printing starts again.
print-stop-queuing-hint = New documents are refused until queuing starts again; those queued still print.
print-stop-reason = Reason
print-stop-reason-hint = shown to users and operators
print-stop-button = Stop
print-stopped-printing = Stopped printing on { $name }
print-stopped-queuing = Stopped queuing on { $name }

## A printer's banner page, as the PS Executive's Set Banner offers it.
print-row-banner = Banner page
print-banner-copy = For every copy of a document
print-banner-set = For every set of copies of a document
print-banner-none = Suppressed
# $banner is the setting's label.
print-set-banner = Set { $name }'s banner page to { $banner }

## A printer's default action: what this computer does with each document it finishes.
print-row-default-action = Default printer action
print-default-action-hint = What this computer does with each document the printer finishes, while the manager is open.
print-action-print = Print
print-action-dialog = Print Dialog
print-action-none = None
# Buttons under the History, for the chosen document.
print-print = Print
print-print-dialog = Print Dialog
