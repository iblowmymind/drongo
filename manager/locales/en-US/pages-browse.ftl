## The File Service's Browse tab (src/ui/pages/browse.rs): two panes of
## files, this computer's and the server's, with the Inspector and Activity.


## The toolbar

browse-save-as = Save from the server as
# How files leave the server for this computer.
browse-format-plain = Plain files
browse-format-pcfa = PCFA (keeps attributes)
browse-format-hint = Plain files carry only their contents. PCFA files (GlobalView PC File Access) keep a file's name, type, dates and owner, and a folder with everything in it; mesatools and GlobalView read them. Folders always leave as PCFA, and copies between drawers keep everything.
browse-inspector = Inspector
browse-activity = Activity
browse-activity-running = Activity ({ $running } running)
browse-activity-running-waiting = Activity ({ $running } running, { $waiting } waiting)
browse-filter = Filter

## The status line

# A transfer under way; $job is its label, such as "Copy Report".
browse-job-progress = { $job }…
browse-more-waiting = { $count } more waiting
# Transfers that failed and are still listed in Activity.
browse-status-failed = { $count } failed
browse-status-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}
browse-status-selected = { $selected } of { $count ->
    [one] { $count } item
   *[other] { $count } items
} selected

## A pane

browse-refresh = Refresh
browse-view-icons = Icons
browse-view-list = List
browse-copy = Copy
browse-copy-hint = Copy the selection to the other side
browse-cut = Cut
browse-paste = Paste
browse-favourite-home = Home
browse-favourite-downloads = Downloads
browse-favourite-desktop = Desktop
browse-volumes = Volumes
# Above the list of a server's volumes; $server is the server's name.
browse-volumes-on = On { $server }
browse-no-volumes = The server has no volumes
browse-new-folder = New Folder…
browse-add-files = Add Files…
browse-add-files-title = Add Files
browse-add-folder = Add Folder…
browse-add-folder-title = Add Folder
browse-asking = Asking the server…
browse-up = Up one folder
browse-no-folders = No folders
# The address bar's name for the top folder of this computer.
browse-computer = Computer
browse-no-volume = There is no volume called { $volume }.
browse-no-folder-at = There is no folder at { $path }.
browse-open-a-drawer = Open a drawer here to copy files into it.
browse-empty = Empty
browse-nothing-matches = Nothing matches the filter

## The list's columns

browse-column-name = Name
browse-column-size = Size
browse-column-type = Type
# The version column, kept short.
browse-column-version = Ver
browse-column-modified = Modified

## What an entry is, in the Type column

browse-kind-drawer = Drawer
browse-kind-application = Application
browse-kind-folder = Folder
browse-kind-file = File
# A file of this computer of a type GlobalView doesn't know; $suffix is its
# suffix in capitals, such as ZIP.
browse-kind-suffix-file = { $suffix } file

## How big an entry is

# A drawer's size; $shown is $count as the manager writes numbers.
browse-size-pages = { $count ->
    [one] { $shown } page
   *[other] { $shown } pages
}
# How many entries a folder holds.
browse-size-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}

## Several selected entries. $kind is files, folders or items (of both).

browse-selection = { $kind ->
    [folders] { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
    [items] { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
   *[files] { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
}

## An entry's menu

browse-open = Open
browse-copy-to-other-side = Copy to the Other Side
browse-move-to-other-side = Move to the Other Side
browse-copy-name = Copy Name
browse-copy-path = Copy Path
browse-delete-menu = Delete…

## Deleting

browse-delete-title = Delete
browse-delete-button = Delete
browse-delete-server-folder = Delete the folder { $name } and everything in it? This cannot be undone.
browse-delete-server-file = Delete { $name } (version { $version })? This cannot be undone.
# $kind is files, folders or items (of both).
browse-delete-server-many = Delete these { $kind ->
    [folders] { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
    [items] { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
   *[files] { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
}? This cannot be undone.
browse-deleted-one = Deleted { $name }
# $kind is files, folders or items (of both).
browse-deleted-many = Deleted { $kind ->
    [folders] { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
    [items] { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
   *[files] { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
}
browse-delete-local-folder = Delete the folder { $name } and everything in it?
browse-delete-local-file = Delete { $name }?
# $kind is files, folders or items (of both).
browse-delete-local-many = Delete these { $kind ->
    [folders] { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
    [items] { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
   *[files] { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
}?
browse-delete-local-hint = This deletes from this computer for good; nothing goes to the bin.
browse-not-deleted = { $name } could not be deleted: { $error }

## Transfers, as Activity lists them

browse-clear = Clear
browse-retry-failed = Retry Failed
browse-no-transfers = No transfers yet
browse-job-waiting = Waiting
browse-job-under-way = Under way
browse-job-delete = Delete
browse-job-copy = Copy { $name }
# $folder is the folder copied into, as [Aqua]<Boot>Services>.
browse-job-copy-to = Copy { $name } to { $folder }
# $name is MANIFEST.tsv or dircase.tsv, which say what the files copied
# with them are; some of its lines made no sense.
browse-job-read = Read { $name }
browse-lines-unread = { $count ->
    [one] One line could not be read. The file or folder it describes keeps the properties it has on this computer.
   *[other] { $count } lines could not be read. The files and folders they describe keep the properties they have on this computer.
}
browse-job-move = Move { $name }
browse-job-move-to = Move { $name } to { $folder }
browse-move-same-side = Moving works only between folders on the same side.
browse-moved = Moved { $name }
browse-job-save = Save { $name }
browse-job-save-as-pcfa = Save { $name } as PCFA
# A GlobalView application saved as a folder of its files.
browse-job-save-as-folder = Save { $name } as a folder
browse-not-in-its-pane = The entry is not where its pane is.
browse-no-answer = The server did not answer.
# $file is the name the file was saved under on this computer.
browse-saved-as = Saved as { $file }
browse-stored = Stored as { $name } (version { $version })
browse-stored-entries = Stored as { $name } (version { $version }, { $count ->
    [one] { $count } entry
   *[other] { $count } entries
} in all)
# $stored is the line above; $note is the server's sentence on what a
# drawer file could not keep.
browse-stored-note = { $stored }. { $note }
# The server holds another number of bytes than was sent.
browse-stored-short = The server stored { $held } of { $sent } bytes.
browse-made-folder-empty = Made the folder { $name }; it was empty
browse-made-folder-queued = Made the folder { $name }; { $count ->
    [one] { $count } entry
   *[other] { $count } entries
} queued
# $path is a folder of this computer; $error is the system's reason.
browse-cannot-read = { $path } cannot be read: { $error }
browse-copy-not-written = The copy could not be written: { $error }
browse-copy-into-itself = { $name } cannot be copied into itself.
browse-folder-not-made = The folder could not be made in { $path }: { $error }
browse-too-many-copies = Too many copies of { $name } in { $path }.

## The Inspector

browse-no-selection = No selection
browse-fact-size = Size
browse-fact-kind = Kind
browse-fact-modified = Modified
browse-fact-where = Where
browse-fact-created-by = Created by
browse-fact-modified-by = Modified by
browse-fact-read = Read
browse-read-never = Never
# When a file was last read, and by whom.
browse-read-on-by = { $date } by { $who }
browse-drawer-hint = Change a drawer's owner, limit and access under Volumes and Drawers.
browse-attr-name = Name
browse-attr-type = Type
browse-attr-version = Version
browse-attr-type-hint = a number or a name
browse-attr-created = Created
browse-attr-modified = Modified
# The form a time is typed in.
browse-attr-time-hint = YYYY-MM-DD HH:MM:SS
browse-save = Save
browse-revert = Revert
browse-changed = Changed { $name }
# Sets the type typed on every file selected.
browse-set-type = Set Type of { $count ->
    [one] { $count } File
   *[other] { $count } Files
}
# While it is done, and in the log.
browse-setting-types = Setting types
browse-types-set = Types set
browse-attrs-not-allowed = You can't change attributes.
browse-name-needed = A name is needed.
browse-not-a-time = { $text } is not a time like 2026-12-19 21:04:11.
browse-not-a-version = { $text } is not a version, 1 to 65534.
browse-not-a-type = { $text } is not a file type (a number, 4353, 10401B or 1101H, or a name such as Text).

## New Folder

browse-new-folder-title = New Folder
browse-new-folder-name = Name
browse-new-folder-make = Make
browse-made-folder = Made folder { $name }

## Floppies and files split over several (src/ui/pages/browse/floppy.rs)

floppy-not-xerox = { $name } is not a Xerox floppy.
floppy-damaged = { $name } is a Xerox floppy, but its file list cannot be read.
floppy-read-only = A floppy is read-only.
# Files the workstation starts from have no name on the floppy; these say
# what each is.
floppy-initial-microcode = Initial Microcode
floppy-pilot-microcode = Pilot Microcode
floppy-diagnostic-microcode = Diagnostic Microcode
floppy-germ = Germ
floppy-boot-file = Boot File
floppy-unnamed = Unnamed File { $number }
# The kind of a file of which only some pages are there.
floppy-incomplete = Incomplete
floppy-fact-pages = Pages
# $pages are the pages there, such as [0..671]; $total is how many the
# whole file has.
floppy-pages-of = { $pages } of { $total }
# $saved is "Saved as Memo.incomplete"; $pages the pages it has now.
floppy-saved-incomplete = { $saved }, pages { $pages }
floppy-stored-incomplete = Stored as { $name }, incomplete
floppy-already-there = It is already in that folder.
floppy-delete-incomplete = Delete the incomplete { $name }? This cannot be undone.
floppy-incomplete-damaged = The incomplete file { $name } is damaged.
floppy-other-edition = The incomplete { $name } in that folder is another edition of the file.
floppy-too-large = { $name } is too large to put together.
floppy-do-not-fit = The parts of { $name } do not fit together; one is of another edition of the file.
