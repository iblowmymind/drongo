## The Boot Service page (src/ui/pages/boot.rs).

boot-title = Boot Service
boot-add-files = Add Boot Files…
# The file picker's title.
boot-add-files-title = Add Boot Files
boot-adding-files = Adding boot files
boot-reload = Reload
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

## Kinds of boot file (a profile entry's type).
boot-kind-boot = Boot
boot-kind-germ = Germ
boot-kind-microcode = Microcode

## How many it has served.
boot-tile-boot-requested = Boot files asked for
boot-tile-boot-sent = Boot files sent
boot-tile-microcode-requested = Microcode asked for
boot-tile-microcode-sent = Microcode sent
boot-sent-per-second = Boot files sent per second
# The graph's series: boot files sent each second.
boot-graph-sent = sent/s

## Boot mapping: the numbers the profile maps to files.
boot-mapping = Boot mapping
boot-mapping-empty = No boot numbers are set up yet. Add a BootService.profile, or give a boot file a number.
boot-col-number = Number
boot-col-machine = Machine
boot-col-kind = Kind
boot-col-file = File
boot-file-missing = Not in the working directory: add it with Add Boot Files.

## The files in the working directory.
boot-files = Boot files
boot-filter-hint = Filter files
boot-col-size = Size
boot-col-modified = Modified
boot-give-number = Give a Number…
# The button that deletes the selected boot file; $name is the file's name.
boot-delete-file = Delete { $name }
boot-delete-file-title = Delete Boot File
boot-delete-file-text = Delete { $name }? Workstations that start from it won't start.
boot-delete-button = Delete
boot-deleted-file = Deleted boot file { $name }

## Giving boot files their numbers.
boot-numbering-title = Give boot file numbers
boot-numbering-hint = Type a number in hexadecimal, ending in H or starting with 0x (AA000200H), or in octal, ending in B (25200001000B).
# Shown until a machine is picked.
boot-machine-placeholder = Machine
# Shown until a kind is picked.
boot-kind-placeholder = Kind
# An example boot file number, in hexadecimal.
boot-number-hint = AA000200H
boot-set-number = Set
boot-later = Later
boot-later-tip = Leave it without a number
boot-gave-number = Gave { $file } a boot file number
