## The Adobe Service page (src/ui/pages/adobe.rs).

adobe-title = Adobe
# The page's note: clients in a call now.
adobe-header-clients = { $count ->
    [one] { $count } client in a call
   *[other] { $count } clients in a call
}
adobe-yes = Yes
adobe-no = No

## The AR systems.
adobe-systems-title = AR systems
adobe-no-systems = No AR systems yet. Add one with Put System Description in the Executive.
adobe-col-system = System
adobe-col-location = ARs in
adobe-col-version = Version
adobe-col-next-submit = Next AR
adobe-col-registered = Registered
adobe-col-updates = To update
# Where a system's ARs are: $host is a File Service, $directory a path on it.
adobe-location = ({ $host }){ $directory }

## The system chosen.
adobe-row-location = ARs in
adobe-row-version = Version
adobe-row-next-submit = Next submit number
adobe-row-last-ar = Last AR
adobe-row-update-window = Daily update
# $start and $stop are times of day, as "23:00:00".
adobe-window = { $start } to { $stop }
adobe-no-window = Not set
adobe-row-update-list = Update list
adobe-update-list-empty = Empty
adobe-row-registered = Registered
adobe-row-accelerators = Accelerators
# $status is what the accelerators are doing; $readers how many read them.
adobe-accelerators = { $status }, { $readers ->
    [one] { $readers } reader
   *[other] { $readers } readers
}
adobe-activity-open = Open
adobe-activity-reading = Being read
adobe-activity-writing = Being written
adobe-activity-writer-waiting = Writer waiting
adobe-edit = Edit…
adobe-register = Register
adobe-not-qualified = Its name needs a domain and organization to be registered.
# $name is the system's name.
adobe-registered = Registered { $name }
adobe-unregister = Unregister
adobe-unregister-title = Unregister System
adobe-unregister-text = Take { $name } out of the Clearinghouse? Adobe tools won't find it until it is registered again.
adobe-unregistered = Unregistered { $name }
adobe-update-all = Update All ARs
adobe-queued-all = Put every AR of { $name } on its update list
adobe-update-some = Update ARs…
adobe-destroy = Destroy
adobe-stop-first = Stop the service first.
adobe-destroy-title = Destroy AR System
adobe-destroy-text = Destroy { $name }? Its description, default user file, update list and accelerators are deleted. Its ARs stay on their File Service.
adobe-destroyed = Destroyed { $name }

## Fields and the description file.
adobe-fields-title = Fields
adobe-col-field = Field
adobe-col-type = Type
adobe-type-ar-id = AR number
adobe-type-date-time = Date and time
adobe-type-numeric = Number
# A bounded string; $length is its most characters.
adobe-type-bounded = Text, at most { $length }
# An enumerated field; $items is how many values it has.
adobe-type-enumerated = Choice of { $items }
adobe-type-unbounded = Long text
adobe-description-title = Description file

## Changing a system.
# $name is the system's name.
adobe-edit-title = Edit { $name }
adobe-row-host = File Service
adobe-row-directory = Directory
adobe-row-start = Update from
adobe-row-stop = Update until
adobe-time-placeholder = hh:mm:ss
adobe-save-button = Save
adobe-saved = Changed { $name }
adobe-update-title = Update ARs of { $name }
adobe-row-first = First AR
adobe-row-last = Last AR
adobe-update-button = Update
# $first and $last are AR numbers.
adobe-queued = Put ARs { $first } to { $last } of { $name } on its update list
