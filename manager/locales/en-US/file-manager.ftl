### The File Manager tab of the File Service page

## The toolbar

file-manager-save-as = Download as
# How files leave the server for this computer.
file-manager-format-plain = Raw files
file-manager-format-pcfa = PC File Access
file-manager-inspector = Inspector
file-manager-activity = Activity
file-manager-activity-running = Activity ({ $running } running)
file-manager-activity-running-waiting = Activity ({ $running } running, { $waiting } waiting)
file-manager-filter = Filter

## The status line

# A transfer under way; $job is its label, such as "Copy Report".
file-manager-job-progress = { $job }…
file-manager-more-waiting = { $count } more waiting
# Transfers that failed and are still listed in Activity.
file-manager-status-failed = { $count } failed
file-manager-status-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}
file-manager-status-selected = { $selected } of { $count ->
    [one] { $count } item
   *[other] { $count } items
} selected

## A pane

file-manager-refresh = Refresh
file-manager-view-icons = Icons
file-manager-view-list = List
file-manager-copy = Copy
file-manager-cut = Cut
file-manager-paste = Paste
file-manager-favourite-home = Home
file-manager-favourite-downloads = Downloads
file-manager-favourite-desktop = Desktop
file-manager-volumes = Volumes
# Above the list of a server's volumes; $server is the server's name.
file-manager-volumes-on = On { $server }
file-manager-no-volumes = The server has no volumes
file-manager-new-folder = New Folder…
file-manager-add-files = Add Files…
file-manager-add-files-title = Add Files
file-manager-add-folder = Add Folder…
file-manager-add-folder-title = Add Folder
file-manager-asking = Asking the server…
file-manager-up = Up one folder
file-manager-no-folders = No folders
# The address bar's name for the top folder of this computer.
file-manager-computer = Computer
file-manager-no-volume = There is no volume called { $volume }.
file-manager-no-folder-at = There is no folder at { $path }.
file-manager-open-a-drawer = Open a drawer here to copy files into it.
file-manager-empty = Empty
file-manager-nothing-matches = Nothing matches the filter

## The list's columns

file-manager-column-name = Name
file-manager-column-size = Size
file-manager-column-type = Type
# The version column, kept short.
file-manager-column-version = Ver
file-manager-column-modified = Modified

## What an entry is, in the Type column

file-manager-kind-drawer = Drawer
file-manager-kind-application = Application
file-manager-kind-folder = Folder
file-manager-kind-file = File
# A file of this computer of a type GlobalView doesn't know; $suffix is its
# suffix in capitals, such as ZIP.
file-manager-kind-suffix-file = { $suffix } file

## How big an entry is

# A drawer's size; $shown is $count as the manager writes numbers.
file-manager-size-pages = { $count ->
    [one] { $shown } page
   *[other] { $shown } pages
}
# How many entries a folder holds.
file-manager-size-items = { $count ->
    [one] { $count } item
   *[other] { $count } items
}

## Several selected entries. $kind is files, folders or items (of both).

file-manager-selection = { $kind ->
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

file-manager-open = Open
file-manager-open-as-folder = Open as Folder
file-manager-read = Read
file-manager-copy-to-other-side = Copy to the Other Side
file-manager-move-to-other-side = Move to the Other Side
file-manager-copy-name = Copy Name
file-manager-copy-path = Copy Path
file-manager-delete-menu = Delete…

## Deleting

file-manager-delete-title = Delete
file-manager-delete-button = Delete
file-manager-delete-server-folder = Delete the folder { $name } and everything in it? This cannot be undone.
file-manager-delete-server-file = Delete { $name } (version { $version })? This cannot be undone.
# $kind is files, folders or items (of both).
file-manager-delete-server-many = Delete these { $kind ->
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
file-manager-deleted-one = Deleted { $name }
# $kind is files, folders or items (of both).
file-manager-deleted-many = Deleted { $kind ->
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
file-manager-delete-local-folder = Delete the folder { $name } and everything in it?
file-manager-delete-local-file = Delete { $name }?
# $kind is files, folders or items (of both).
file-manager-delete-local-many = Delete these { $kind ->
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
file-manager-delete-local-hint = This cannot be undone.
file-manager-not-deleted = { $name } could not be deleted: { $error }

## Transfers, as Activity lists them

file-manager-clear = Clear
file-manager-retry-failed = Retry Failed
file-manager-no-transfers = No transfers yet
file-manager-job-waiting = Waiting
file-manager-job-under-way = Under way
file-manager-job-delete = Delete
file-manager-job-copy = Copy { $name }
# $folder is the folder copied into, as [Aqua]<Boot>Services>.
file-manager-job-copy-to = Copy { $name } to { $folder }
# $name is MANIFEST.tsv or dircase.tsv, which say what the files copied
# with them are; some of its lines made no sense.
file-manager-job-read = Read { $name }
file-manager-lines-unread = { $count ->
    [one] { $count } line could not be read
   *[other] { $count } lines could not be read
}
file-manager-job-move = Move { $name }
file-manager-job-move-to = Move { $name } to { $folder }
file-manager-move-same-side = Moving works only between folders on the same side.
file-manager-moved = Moved { $name }
file-manager-job-save = Save { $name }
file-manager-job-save-as-pcfa = Save { $name } as PC File Access
# A GlobalView application saved as a folder of its files.
file-manager-job-save-as-folder = Save { $name } as a folder
file-manager-not-in-its-pane = The entry is not where its pane is.
file-manager-no-answer = The server did not answer.
# $file is the name the file was saved under on this computer.
file-manager-saved-as = Saved as { $file }
file-manager-stored = Stored as { $name } (version { $version })
file-manager-stored-entries = Stored as { $name } (version { $version }, { $count ->
    [one] { $count } entry
   *[other] { $count } entries
} in all)
# The server holds another number of bytes than was sent.
file-manager-stored-short = The server stored { $held } of { $sent } bytes.
file-manager-made-folder-empty = Made the folder { $name }; it was empty
file-manager-made-folder-queued = Made the folder { $name }; { $count ->
    [one] { $count } entry
   *[other] { $count } entries
} queued
# $path is a folder of this computer; $error is the system's reason.
file-manager-cannot-read = { $path } cannot be read: { $error }
file-manager-copy-not-written = The copy could not be written: { $error }
file-manager-copy-into-itself = { $name } cannot be copied into itself.
file-manager-folder-not-made = The folder could not be made in { $path }: { $error }
file-manager-too-many-copies = Too many copies of { $name } in { $path }.

# The name of the ZIP several files are downloaded in.
file-manager-files = Files

## The Inspector

file-manager-no-selection = No selection
file-manager-fact-size = Size
file-manager-fact-kind = Kind
file-manager-fact-modified = Modified
file-manager-fact-where = Where
file-manager-fact-created-by = Created by
file-manager-fact-modified-by = Modified by
file-manager-fact-read = Read
file-manager-read-never = Never
# When a file was last read, and by whom.
file-manager-read-on-by = { $date } by { $who }
file-manager-attr-name = Name
file-manager-attr-type = Type
file-manager-attr-version = Version
file-manager-attr-type-hint = a number or a name
file-manager-attr-created = Created
file-manager-attr-modified = Modified
# The form a time is typed in.
file-manager-attr-time-hint = YYYY-MM-DD HH:MM:SS
file-manager-save = Save
file-manager-revert = Revert
file-manager-changed = Changed { $name }
# Sets the type typed on every file selected.
file-manager-set-type = Set Type of { $count ->
    [one] { $count } File
   *[other] { $count } Files
}
# While it is done, and in the log.
file-manager-setting-types = Setting types
file-manager-types-set = Types set
file-manager-attrs-not-allowed = You cannot change attributes.
file-manager-name-needed = A name is needed.
file-manager-not-a-time = { $text } is not a time like 2026-12-19 21:04:11.
file-manager-not-a-version = { $text } is not a version, 1 to 65534.
file-manager-not-a-type = { $text } is not a file type (a number, 4353, 10401B or 1101H, or a name such as Text).

## New Folder

file-manager-new-folder-title = New Folder
file-manager-new-folder-name = Name
file-manager-new-folder-make = Make
file-manager-made-folder = Made folder { $name }

file-manager-floppy-not-xerox = { $name } is not a Xerox floppy.
file-manager-floppy-damaged = { $name } is a Xerox floppy, but its file list cannot be read.
file-manager-floppy-read-only = A floppy is read-only.
# Files the workstation starts from have no name on the floppy; these say
# what each is.
file-manager-floppy-initial-microcode = Initial Microcode
file-manager-floppy-pilot-microcode = Pilot Microcode
file-manager-floppy-diagnostic-microcode = Diagnostic Microcode
file-manager-floppy-germ = Germ
file-manager-floppy-boot-file = Boot File
file-manager-floppy-unnamed = Unnamed File { $number }
# The kind of a file of which only some pages are there.
file-manager-floppy-incomplete = Incomplete
file-manager-floppy-fact-pages = Pages
# $pages are the pages there, such as [0..671]; $total is how many the
# whole file has.
file-manager-floppy-pages-of = { $pages } of { $total }
# $saved is "Saved as Memo.incomplete"; $pages the pages it has now.
file-manager-floppy-saved-incomplete = { $saved }, pages { $pages }
file-manager-floppy-stored-incomplete = Stored as { $name }, incomplete
file-manager-floppy-already-there = It is already in that folder.
file-manager-floppy-delete-incomplete = Delete the incomplete { $name }? This cannot be undone.
file-manager-floppy-incomplete-damaged = The incomplete file { $name } is damaged.
file-manager-floppy-other-edition = The incomplete { $name } in that folder is another edition of the file.
file-manager-floppy-too-large = { $name } is too large to put together.
file-manager-floppy-do-not-fit = The parts of { $name } do not fit together; one is of another edition of the file.

## Reading a file

file-manager-opening = Opening { $name }…
file-manager-preview-none = There is no preview of { $name }.
file-manager-preview-too-large = { $name } is larger than { $most }.
file-manager-preview-unavailable = This server can't show files.
