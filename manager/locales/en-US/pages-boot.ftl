## The Boot Service page (src/ui/pages/boot.rs).

boot-title = Boot Service
boot-add-mapping = + Add Mapping
boot-add-button = Add
boot-save-button = Save
boot-browse-fs = Browse…
boot-choose = Choose…
boot-picker-title = Choose File from File Service
boot-picker-title-files = Choose Files from File Service
boot-picker-choose = { $count ->
    [0] Choose Files
    [one] Choose { $count } File
   *[other] Choose { $count } Files
}
boot-picker-col-name = Name
boot-picker-col-size = Size
boot-picker-up = Up one level
boot-header-note = { $count ->
    [one] { $count } mapping
   *[other] { $count } mappings
}
boot-header-note-missing = { $count ->
    [one] { $count } mapping · { $missing } missing
   *[other] { $count } mappings · { $missing } missing
}

## Empty state and selection.
boot-empty-title = No boot mappings
boot-no-selection = No mapping selected

## Kinds of boot file (a profile entry's type).
boot-kind-boot = Boot
boot-kind-germ = Germ
boot-kind-microcode = Microcode

## Filters and table columns.
boot-filter-hint = Filter path, machine, or number
boot-filter-all-machines = All machines
boot-filter-all-protocols = XNS + Pup
boot-filter-all-status = Any status
boot-col-number = Number
boot-col-machine = Machine
boot-col-kind = Kind
boot-col-file = File Service Path
boot-col-status = Status
boot-status-ready = Ready
boot-status-missing = Missing
boot-status-missing-fs = Not found in File Service
boot-file-found-size = Found ({ $size })

## Validation and actions.
boot-number-range-pup = Pup boot file numbers are 16 bits (0B to 177777B).
boot-path-format-hint = Path must be a File Service path such as [Cyan]<Top>AltoMesaDorado.eb
boot-mapped-file = Mapped { $file }
boot-mapped-files = { $count ->
    [one] Mapped { $count } file
   *[other] Mapped { $count } files
}
boot-remove-entry-title = Remove Boot Mapping
boot-remove-entry-text = Remove { $entry }? Workstations asking for that number will not boot.
boot-remove-button = Remove
boot-removed-entry = Removed { $entry }
boot-entry-name = { $machine } { $kind } { $number }

## Adding mappings of files that belong to no preset.
boot-add-files = Add Files…
boot-add-files-title = Add Boot Files
boot-add-more = More Files…
boot-add-machine-for-all = Same Machine for All
boot-add-remove-line = Leave this file out
boot-add-number-twice = { $number } is given to two files
boot-add-replaces = { $number } is mapped to { $file } now and will change

## Adding a preset, the set of mappings a machine needs.
boot-add-preset = Add from Preset…
boot-add-preset-title = Add from Preset
boot-preset = Preset
boot-preset-volume = Files are on
boot-preset-volume-named = The volumes in the paths
boot-preset-replaces = Now { $file }
boot-preset-replaced = { $count ->
    [one] { $count } number is mapped to another file now and will change
   *[other] { $count } numbers are mapped to other files now and will change
}
boot-preset-import = Import the missing files into the drawers above with the File Manager:
boot-preset-from = { $count ->
    [one] { $count } file from
   *[other] { $count } files from
}
boot-preset-own = { $count ->
    [one] { $count } file from your own disks
   *[other] { $count } files from your own disks
}
boot-preset-added = Added { $preset }
