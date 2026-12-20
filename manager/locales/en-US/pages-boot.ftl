## The Boot Service page (src/ui/pages/boot.rs).

boot-title = Boot Service
boot-import-profile = Import Profile…
# The file picker's title, and the name of the kind of file it shows.
boot-import-title = Import a Boot Service Profile
boot-profile-filter = Boot Service profile
boot-add-files = Add Boot Files…
# The file picker's title.
boot-add-files-title = Add Boot Files
boot-adding-files = Adding boot files
boot-added-files = { $count ->
    [one] Added { $count } boot file.
   *[other] Added { $count } boot files.
}
# $missing is how many files a BootService.profile names that weren't in
# its folder, $names those files' names.
boot-added-files-missing = { $count ->
    [one] Added { $count } boot file.
   *[other] Added { $count } boot files.
} The profile also names { $missing } that weren't beside it: { $names }.

## Before anything is set up.
boot-get-started = Set Up the Boot Service
boot-nothing-set-up = There are no boot files or boot file numbers yet.

## Kinds of boot file (a profile entry's type).
boot-kind-boot = Boot
boot-kind-germ = Germ
boot-kind-microcode = Microcode

## How many it has served.
boot-tile-boot-requested = Boot files asked for
boot-tile-boot-sent = Boot files sent
boot-tile-microcode-requested = Microcode asked for
boot-tile-microcode-sent = Microcode sent

## Boot mapping: the numbers the profile maps to files.
boot-mapping = Boot mapping
boot-col-number = Number
boot-col-machine = Machine
boot-col-kind = Kind
boot-col-file = File
boot-col-status = Status
boot-status-ready = Ready
# The file isn't in the working directory.
boot-status-missing = Missing
boot-missing-count = { $count ->
    [one] { $count } file is missing.
   *[other] { $count } files are missing.
}
boot-add-missing = Add Missing Files…
boot-remove-entry = Remove from Mapping
boot-remove-entry-title = Remove from Boot Mapping
# $entry names a mapping entry, as boot-entry-name.
boot-remove-entry-text = Remove { $entry } from the boot mapping? Workstations that ask for that number won't start. The file stays.
boot-remove-button = Remove
boot-removed-entry = Removed { $entry } from the boot mapping
# A mapping entry: machine, kind and number (DLion Germ AA000000H (25200000000B)).
boot-entry-name = { $machine } { $kind } { $number }

## The line that maps a file to a number.
boot-map-label = Map
# Shown until a file, a machine and a kind are picked.
boot-file-placeholder = File
boot-machine-placeholder = Machine
boot-kind-placeholder = Kind
# An example boot file number, in hexadecimal.
boot-number-hint = AA000200H
boot-map-button = Map
boot-mapped-file = Mapped { $file } to a boot file number

## The files in the working directory.
boot-files = Boot files
boot-filter-hint = Filter files
boot-col-size = Size
boot-col-modified = Modified
boot-col-used-by = Used by
boot-not-mapped = Not mapped
# BootService.profile, the file that holds the mapping.
boot-the-profile = The boot mapping
# What a file is mapped to: a machine and a kind (Dove Germ).
boot-used-by = { $machine } { $kind }
boot-map-file = Map…
# The button that deletes the selected boot file; $name is the file's name.
boot-delete-file = Delete { $name }
boot-delete-file-title = Delete Boot File
boot-delete-file-text = Delete { $name }? Workstations that start from it won't start.
boot-delete-button = Delete
boot-deleted-file = Deleted boot file { $name }
