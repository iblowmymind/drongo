## The Remote Batch Service page (src/ui/pages/rbs.rs). Some of these
## (speeds, duplex, the start-first note) are used by the 850/860 Gateway,
## Comms Monitoring and Adobe pages too.

rbs-title = Remote Batch
# The page's note: the partner the service runs with; $name is its name.
rbs-header-partner = Running with { $name }
rbs-header-idle = Idle
# On a button that only works while the service runs.
rbs-start-first = Start the service first.
rbs-yes = Yes
rbs-no = No

## Figures.
rbs-tile-sent = Jobs sent
rbs-tile-received = Jobs received
rbs-tile-aborted = Jobs aborted
rbs-tile-connections = Connections

## Line speeds and duplex. $rate is in bits per second, as "9600".
rbs-speed-bps = { $rate } bps
rbs-duplex-full = Full duplex
rbs-duplex-half = Half duplex

## How received data is taken.
rbs-interp-dp = DP
rbs-interp-wp = WP
rbs-interp-xns = XNS
rbs-interp-uninterpreted = Uninterpreted
rbs-file-type-text = Text
rbs-file-type-unspecified = Unspecified
rbs-file-type-number = Number

## A partner's line usage, device and station.
rbs-usage-dedicated = Dedicated
rbs-usage-automatic-dialing = Automatic dialing
rbs-usage-manual-dialing = Manual dialing
rbs-usage-answer-only = Answer only
rbs-peer-mainframe = mainframe
rbs-peer-word-processor = word processor
rbs-station-primary = Primary
rbs-station-secondary = Secondary
# The device emulated and what it talks to: $device as "3780", $peer as "mainframe".
rbs-device-with = { $device } to { $peer }

## The port.
rbs-port-title = RS-232-C port
rbs-no-port = No port yet.
rbs-row-name = Name
rbs-row-description = Description
rbs-row-duplex = Duplex
rbs-row-speed = Speed
rbs-row-autodialer = Autodialer
rbs-autodialer-rs366 = RS366
rbs-autodialer-none = None
rbs-row-autostart = Starts with the service
rbs-row-address = Line address
rbs-add-port = Add Port…
rbs-edit-port = Edit Port…
rbs-delete-port = Delete Port
rbs-delete-port-title = Delete Port
# $name is the port's name.
rbs-delete-port-text = Delete the RS-232-C port { $name }?
rbs-deleted-port = Deleted port { $name }
rbs-delete-button = Delete
rbs-add-port-title = Add Port
rbs-edit-port-title = Edit Port
rbs-address-placeholder = host:port
rbs-autodialer = Autodialer
rbs-autostart = Start with the service
rbs-save-button = Save
rbs-saved-port = Saved port { $name }

## The partner in use and how received data is taken.
rbs-running-title = Running
rbs-row-partner = Partner
rbs-no-partner = None
rbs-row-received = Received data
rbs-row-file-type = File type
rbs-row-print = Print (DC1)
rbs-row-punch = Punch (DC2)
rbs-row-etx = ETX after each file
rbs-set-interpretation = Set Interpretation…
rbs-interpretation-title = Set Interpretation
rbs-dcn = Component selection code comes first
rbs-etx = ETX after each file sent
rbs-interpretation-set = Set the interpretation

## Partners.
rbs-partners-title = Communication partners
rbs-no-partners = No partners yet. Add them with Add Partner in the Executive.
rbs-col-partner = Partner
rbs-col-file-service = File Service
rbs-col-device = Device
rbs-col-usage = Line usage
rbs-col-default = Default
rbs-default-mark = Default
rbs-delete-partner = Delete Partner
rbs-delete-partner-title = Delete Partner
# $name is the partner's name.
rbs-delete-partner-text = Delete the communication partner { $name }?
rbs-deleted-partner = Deleted partner { $name }
rbs-row-file-service = File Service
rbs-row-submission = Job submission
# $drawer is a file drawer; $minutes how often it is checked.
rbs-submission-every = { $drawer }, checked every { $minutes ->
    [one] minute
   *[other] { $minutes } minutes
}
rbs-row-output = Output
rbs-row-usage = Line usage
rbs-row-phone = Phone number
rbs-row-hours = Hours
rbs-all-hours = All hours
# $start and $end are times of day, as "7:15".
rbs-hours = { $start } to { $end }
rbs-row-recreate = Call again
# $jobs waiting, or every $minutes.
rbs-recreate = At { $jobs } jobs waiting, or every { $minutes } minutes
rbs-row-inactivity = Hang up when idle
rbs-seconds = { $seconds } s
rbs-row-terminal = Terminal ID
rbs-row-security = Security ID
rbs-row-modified = Modified
rbs-row-device = Device
rbs-row-station = Station
rbs-row-spooler = Spooler
rbs-row-bid = Bid response
rbs-row-block = Block size
rbs-bytes = { $bytes } bytes
rbs-row-signon = SIGNON
rbs-signon-hidden = Hidden
rbs-row-signoff = SIGNOFF
rbs-row-default = Default partner

## Statistics.
rbs-statistics-title = Statistics
rbs-since-start = Since started
rbs-since-reset = Since reset
rbs-reset-statistics = Reset
rbs-statistics-reset = Reset Remote Batch statistics
# $since is when collection started; $span how long ago, as "2 h 5 m".
rbs-statistics-span = Since { $since } ({ $span })
