## The Boot Service page (src/ui/pages/boot.rs).

boot-title = Boot Service
boot-add-mapping = + Add Mapping
boot-add-mapping-title = Add Boot Mapping
boot-add-button = Add
boot-save-button = Save
boot-browse-fs = Browse…
boot-choose = Choose…
boot-picker-title = Choose File from File Service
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
boot-remove-entry-title = Remove Boot Mapping
boot-remove-entry-text = Remove { $entry }? Workstations asking for that number will not boot.
boot-remove-button = Remove
boot-removed-entry = Removed { $entry }
boot-entry-name = { $machine } { $kind } { $number }

## Mappings from before boot files were on the File Service.
boot-old-files = { $count ->
    [one] { $count } mapping names a file that is not on the File Service, so it cannot be booted
   *[other] { $count } mappings name files that are not on the File Service, so they cannot be booted
}
boot-old-copy = Copy to File Service…
boot-old-copy-title = Copy Boot Files to File Service
boot-old-drawer = File drawer
boot-old-copy-button = Copy
boot-old-copied = Boot files copied to { $drawer }
