## What the server reports, as shown: src/model.rs

model-run-not-run = Not run
model-run-started = Started
model-run-stopped = Stopped

model-volume-closed = Closed
model-volume-open = Open
model-volume-online = Online

## Filing access rights.
model-right-read = Read
model-right-write = Write
model-right-owner = Owner
model-right-add = Add
model-right-remove = Remove
model-rights-all = All
model-rights-none = None
# Between the names in a list of rights.
model-list-separator = {", "}

model-printer-4045 = 4045 Laser CP
model-printer-color = True Color Laser Printer

## A printed document's status.
model-job-queued = Queued
model-job-formatting = Formatting
model-job-completed = Completed
model-job-completed-with-warnings = Completed with warnings
model-job-unknown = Unknown
model-job-rejected = Rejected
model-job-aborted = Aborted
model-job-canceled = Canceled
model-job-held = Held

## An internetwork routing circuit.
model-circuit-stopped = Stopped
model-circuit-acquired = Waiting for the other end
# $router is the other server's name, $network its network number.
model-circuit-up = Up to { $router } (network { $network })

## What a management token may do.
model-scope-read = read
model-scope-operate = operate
model-scope-admin = admin
model-scope-read-about = See everything, change nothing.
model-scope-operate-about = Also start and stop services, printers and circuits, and cancel documents.
model-scope-admin-about = Also change configuration, users, volumes and tokens.

## What a configuration entry takes.
model-kind-text = Text
model-kind-name = A Clearinghouse name (object:domain:organization)
model-kind-number = A number from { $min } to { $max }
model-kind-network = A network number (as 1-050)
# $choices is the list of choices, separated by commas.
model-kind-choice = One of: { $choices }
model-kind-address = A host:port address
model-kind-processor = A processor number (as 2-852-126-854)
model-kind-offset = A time offset from GMT (as +5:00)
model-kind-zone = A time zone

## How a monitored server answered its last polls (Server Monitor).
model-health-unknown = Unknown
model-health-responding = Responding
model-health-not-sure = Not sure yet
model-health-not-responding = Not responding

# What became of a machine's request for a boot file.
model-boot-sent = Sent
model-boot-no-mapping = No mapping
model-boot-file-missing = File not found
model-boot-file-empty = File is empty
model-boot-service-off = Service not started
model-boot-failed = Not finished
# A machine that is not registered in the Clearinghouse.
model-boot-unnamed = Unregistered machine
# A station that has sent nothing yet.
model-station-silent = Unknown

## A printed document's priority, as the PS Executive names them; SA is the system administrator's.
model-priority-sa-low = SALow
model-priority-low = Low
model-priority-normal = Normal
model-priority-high = High
model-priority-sa-high = SAHigh
model-priority-system-higher = System Higher
