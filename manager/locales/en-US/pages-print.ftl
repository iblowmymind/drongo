## The Print Service page (src/ui/pages/print.rs).

print-title = Print Service
print-fonts = Fonts
print-add-printer = Add Printer…

## A printer's queuing and printing switches.

## A printer's card.
print-delete-printer = Delete Printer…
print-delete-printer-title = Delete Printer
print-delete-printer-text = Delete the printer { $name }, its queue, history and fonts? This cannot be undone.
print-delete-printer-button = Delete
print-deleted-printer = Deleted printer { $name }
print-paper-letter = Letter
print-paper-legal = Legal
print-paper-a4 = A4
# $paper is the paper's label (Letter, Legal, A4).
print-set-paper = Set { $name } to { $paper } paper
# $model is the printer model's description, as "4045 Laser CP".
print-set-model = Set { $name } to print on the { $model }
print-row-substitution = Font substitution
print-substitution-modern = Modern
print-substitution-classic = Classic
# $fonts is the substitution's label (Modern, Classic).
print-set-substitution = Set { $name } to { $fonts } fonts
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

## A printer's Interpress fonts.
print-font-filter = Filter fonts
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
print-col-font = Font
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
# $banner is the setting's label.
print-set-banner = Set { $name }'s banner page to { $banner }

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
