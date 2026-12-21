## The Remote Batch Service page (src/ui/pages/rbs.rs). The speeds
## and duplex are used by the 850/860 Gateway page too.

rbs-title = Remote Batch Service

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
rbs-row-name = Name
rbs-row-description = Description
rbs-row-duplex = Duplex
rbs-row-speed = Speed
rbs-row-address = Line Address
rbs-delete-port-title = Delete Port
# $name is the port's name.
rbs-delete-port-text = Delete the RS-232-C port { $name }?
rbs-deleted-port = Deleted port { $name }
rbs-delete-button = Delete
rbs-address-placeholder = host:port
rbs-autodialer = Autodialer
rbs-autostart = Start with the service
rbs-saved-port = Saved port { $name }

## The partner in use and how received data is taken.
rbs-no-partner = None
rbs-row-received = Received Data
rbs-row-file-type = File Type
rbs-row-print = Print (DC1)
rbs-row-punch = Punch (DC2)
rbs-dcn = Component selection code comes first
rbs-etx = ETX after each file sent
rbs-interpretation-set = Set the interpretation

## Partners.
rbs-col-partner = Partner
rbs-col-file-service = File Service
rbs-col-device = Device
rbs-col-usage = Line Usage
rbs-default-mark = Default
rbs-delete-partner-title = Delete Partner
# $name is the partner's name.
rbs-delete-partner-text = Delete the communication partner { $name }?
rbs-deleted-partner = Deleted partner { $name }
rbs-row-file-service = File Service
rbs-row-submission = Submission Drawer
rbs-row-output = Output Drawer
rbs-row-usage = Line Usage
rbs-row-phone = Phone Number
rbs-row-hours = Hours
rbs-all-hours = All hours
# $start and $end are times of day, as "7:15".
rbs-hours = { $start } to { $end }
rbs-row-recreate = Call Again
# $jobs waiting, or every $minutes.
rbs-recreate = At { $jobs } jobs waiting, or every { $minutes } minutes
rbs-row-inactivity = Hang Up When Idle
rbs-seconds = { $seconds } seconds
rbs-row-terminal = Terminal ID
rbs-row-security = Security ID
rbs-row-modified = Modified
rbs-row-device = Device
rbs-row-station = Station
rbs-row-spooler = Spooler
rbs-row-bid = Bid Response
rbs-row-block = Block Size
rbs-bytes = { $bytes } bytes
rbs-row-signon = SIGNON
rbs-signon-hidden = Hidden
rbs-row-signoff = SIGNOFF

## Statistics.
rbs-since-start = Since started
rbs-since-reset = Since reset
rbs-reset-statistics = Reset
rbs-statistics-reset = Reset Remote Batch statistics
# $since is when collection started; $span how long ago, as "2 h 5 m".
rbs-statistics-span = Since { $since } ({ $span })

rbs-status-partners = { $count ->
    [one] { $count } partner
   *[other] { $count } partners
}
rbs-status-jobs = { $sent } jobs sent, { $received } received
rbs-status-aborted = { $count ->
    [one] { $count } job aborted
   *[other] { $count } jobs aborted
}
rbs-running-with = Running With
rbs-port = Port
rbs-line = Line
# The port's line: $address is where it calls, $speed as "4800 bps", $duplex as "half duplex".
rbs-line-settings = { $address }, { $speed }, { $duplex }
rbs-col-drawer = Drawer
rbs-col-phone = Phone
rbs-col-hours = Hours
rbs-tab-partner = Partner
rbs-tab-interpretation = Interpretation
rbs-tab-statistics = Statistics
rbs-delete-partner-ask = Delete Partner…
rbs-delete-port-ask = Delete Port…
rbs-row-check = Checked Every
rbs-minutes = { $minutes ->
    [one] { $minutes } minute
   *[other] { $minutes } minutes
}
rbs-row-options = Options
