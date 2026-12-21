## The Adobe Service page (src/ui/pages/adobe.rs).

adobe-title = Adobe Service
adobe-yes = Yes
adobe-no = No

## The AR systems.
adobe-col-system = System
adobe-col-location = ARs In
adobe-col-version = Version
adobe-col-next-submit = Next AR
adobe-col-registered = Registered
adobe-col-updates = To Update
# Where a system's ARs are: $host is a File Service, $directory a path on it.
adobe-location = ({ $host }){ $directory }

## The system chosen.
adobe-row-next-submit = Next AR
adobe-row-last-ar = Last AR
# $start and $stop are times of day, as "23:00:00".
adobe-window = { $start } to { $stop }
adobe-no-window = Not set
adobe-row-update-list = Update List
adobe-update-list-empty = Empty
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
adobe-register = Register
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
adobe-type-bounded = Text
adobe-type-enumerated = Choice
adobe-type-unbounded = Long text
adobe-description-title = Description File

## Changing a system.
adobe-row-host = File Service
adobe-row-directory = Directory
adobe-row-start = Update From
adobe-row-stop = Update Until
adobe-time-placeholder = hh:mm:ss
adobe-saved = Changed { $name }
adobe-update-title = Update ARs of { $name }
adobe-row-first = First AR
adobe-row-last = Last AR
adobe-update-button = Update
# $first and $last are AR numbers.
adobe-queued = Put ARs { $first } to { $last } of { $name } on its update list

adobe-status = { $count ->
    [one] { $count } system
   *[other] { $count } systems
}
adobe-status-clients = { $count ->
    [one] { $count } client connected
   *[other] { $count } clients connected
}
adobe-col-window = Daily Update
adobe-col-choices = Choices or Length
adobe-tab-settings = Settings
adobe-unregister-ask = Unregister…
adobe-destroy-ask = Destroy…
