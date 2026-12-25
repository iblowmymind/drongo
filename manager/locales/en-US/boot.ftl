### The Boot Service page

boot-add-mapping = + Add Mapping
boot-copy-csv = Copy as CSV
boot-tab-mappings = Mappings
boot-tab-requests = Requests
# In the status bar: $count mappings, $missing of them of files not on
# the File Service.
boot-status = { $count ->
    [one] { $count } mapping
   *[other] { $count } mappings
}{ $missing ->
    [0] {""}
   *[other] , { $missing } missing
}
boot-add-button = Add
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

## Kinds of boot file (a profile entry's type)

boot-kind-boot = Boot
boot-kind-germ = Germ
boot-kind-microcode = Microcode

## Filters and table columns

boot-col-number = Number
boot-col-machine = Machine
# Over the column of files, by their File Service paths.
boot-col-file = File
boot-col-type = Type
boot-col-state = State
boot-col-size = Size
# When a machine last asked for the number, and which one.
boot-col-last = Last Request
boot-col-by = Requested By
# The requests: when, by which machine, what became of it, how many times.
boot-col-time = Time
boot-col-request = Request
boot-col-from = From
boot-col-result = Result
boot-col-count = Count
boot-filter-hint = Number or file
boot-request-filter = Number, machine or file
boot-all-machines = All machines
boot-all-states = All states
# Whether the file is on the File Service.
boot-state-ready = Ready
boot-state-missing = Missing
# Over the chosen mapping.
boot-pane-title = { $number }, { $machine }

## Validation and actions

boot-number-range-pup = Pup boot file numbers are 16 bits (0B to 177777B).
boot-path-format-hint = The path is a File Service path, such as [Cyan]<Top>AltoMesaDorado.eb
boot-mapped-file = Mapped { $file }
boot-mapped-files = { $count ->
    [one] Mapped { $count } file
   *[other] Mapped { $count } files
}
boot-remove-entry-title = Remove Boot Mapping
boot-remove-entry-text = Remove { $entry }?
boot-remove-button = Remove
boot-removed-entry = Removed { $entry }
boot-entry-name = { $machine } { $kind } { $number }

## Adding mappings of files that belong to no preset

boot-add-files = Add Files…
boot-add-files-title = Add Boot Files
boot-add-more = More Files…
boot-add-machine-for-all = Same Machine for All
boot-add-remove-line = Leave this file out
boot-add-number-twice = { $number } is given to two files
boot-add-replaces = { $number } is mapped to { $file } now and will change

## Adding a preset, the set of mappings a machine needs

boot-add-preset = Add from Preset…
boot-add-preset-title = Add from Preset
boot-preset = Preset
boot-preset-place = Files are on
boot-preset-replaces = Now { $file }
boot-preset-replaced = { $count ->
    [one] { $count } number is mapped to another file now and will change
   *[other] { $count } numbers are mapped to other files now and will change
}
boot-preset-import = Missing files:
boot-preset-from = { $count ->
    [one] { $count } file from
   *[other] { $count } files from
}
boot-preset-own = { $count ->
    [one] { $count } file from your own disks
   *[other] { $count } files from your own disks
}
boot-preset-added = Added { $preset }

## Adding the mappings of a BootService.profile on this computer.

boot-add-profile = Add from BootService.profile…
boot-add-profile-title = Add from BootService.profile
boot-profile-path = Path to BootService.profile
boot-profile-pick = BootService.profile
boot-profile-left-out = { $count ->
    [one] { $count } file is not there and is left out
   *[other] { $count } files are not there and are left out
}
# The lines themselves show when the pointer is over this.
boot-profile-problems = { $count ->
    [one] { $count } line cannot be used
   *[other] { $count } lines cannot be used
}

## What became of a machine's request

boot-result-sent = Sent
boot-result-no-mapping = No mapping
boot-result-file-missing = File not found
boot-result-file-empty = File is empty
boot-result-service-off = Service not started
boot-result-failed = Not finished
# A machine that is not registered in the Clearinghouse.
boot-result-unnamed = Unregistered machine
