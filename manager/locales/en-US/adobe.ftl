### The Adobe page

## The page

adobe-title = Adobe Service
adobe-tab-settings = Settings
adobe-fields-title = Fields
adobe-description-title = Description File
adobe-status = { $count ->
    [one] { $count } system
   *[other] { $count } systems
}
adobe-status-clients = { $count ->
    [one] { $count } client connected
   *[other] { $count } clients connected
}

## The systems

adobe-col-system = System
adobe-col-version = Version
adobe-col-registered = Registered
adobe-yes = Yes
adobe-no = No
adobe-col-location = ARs In
# Where a system's ARs are: $host is a File Service, $directory a path on it.
adobe-location = ({ $host }){ $directory }
adobe-col-next-submit = Next AR
adobe-col-updates = To Update
adobe-col-window = Daily Update

## Settings

adobe-row-host = File Service
adobe-row-directory = Directory
adobe-row-next-submit = Next AR
adobe-row-last-ar = Last AR
# $start and $stop are times of day, as "23:00:00".
adobe-window = { $start } to { $stop }
adobe-no-window = Not set
adobe-row-start = Update From
adobe-row-stop = Update Until
adobe-time-placeholder = hh:mm:ss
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
adobe-saved = Changed { $name }

## Fields

adobe-col-field = Field
adobe-col-type = Type
adobe-type-ar-id = AR number
adobe-type-date-time = Date and time
adobe-type-numeric = Number
adobe-type-bounded = Text
adobe-type-enumerated = Choice
adobe-type-unbounded = Long text
adobe-col-choices = Choices or Length

## A system's buttons

adobe-register = Register
# $name is the system's name.
adobe-registered = Registered { $name }
adobe-unregister-ask = Unregister…
adobe-unregister-title = Unregister System
adobe-unregister-text = Unregister { $name }? Adobe tools do not find it until it is registered again.
adobe-unregister = Unregister
adobe-unregistered = Unregistered { $name }
adobe-update-all = Update All ARs
adobe-queued-all = Put every AR of { $name } on its update list
adobe-destroy-ask = Destroy…
adobe-destroy-title = Destroy AR System
adobe-destroy-text = Destroy { $name }? Its description, default user file, update list and accelerators are deleted. Its ARs stay on their File Service.
adobe-destroy = Destroy
adobe-destroyed = Destroyed { $name }

## Update ARs

adobe-update-some = Update ARs…
adobe-update-title = Update ARs of { $name }
adobe-row-first = First AR
adobe-row-last = Last AR
adobe-update-button = Update
# $first and $last are AR numbers.
adobe-queued = Put ARs { $first } to { $last } of { $name } on its update list
