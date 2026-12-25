### The Remote Batch page

## The page

remote-batch-title = Remote Batch Service
remote-batch-tab-partner = Partner
remote-batch-tab-interpretation = Interpretation
remote-batch-tab-statistics = Statistics
remote-batch-status-partners = { $count ->
    [one] { $count } partner
   *[other] { $count } partners
}
remote-batch-status-jobs = { $sent } jobs sent, { $received } received
remote-batch-status-aborted = { $count ->
    [one] { $count } job aborted
   *[other] { $count } jobs aborted
}

## The partners

remote-batch-col-partner = Partner
remote-batch-default-mark = Default
remote-batch-col-device = Device
remote-batch-col-file-service = File Service
remote-batch-col-drawer = Drawer
remote-batch-col-usage = Line Usage
remote-batch-col-phone = Phone
remote-batch-col-hours = Hours

## Port

remote-batch-port = Port
remote-batch-line = Line
# The port's line: $address is where it calls, $speed as "4800 bps", $duplex as "half duplex".
remote-batch-line-settings = { $address }, { $speed }, { $duplex }
remote-batch-running-with = Running With
remote-batch-no-partner = None
remote-batch-row-name = Name
remote-batch-row-description = Description
remote-batch-row-address = Line Address
remote-batch-address-placeholder = host:port
remote-batch-row-speed = Speed
remote-batch-speed-bps = { $rate } bps
remote-batch-row-duplex = Duplex
remote-batch-duplex-full = Full duplex
remote-batch-duplex-half = Half duplex
remote-batch-row-options = Options
remote-batch-autodialer = Autodialer
remote-batch-autostart = Start with the service
remote-batch-saved-port = Saved port { $name }
remote-batch-delete-port-ask = Delete Port…
remote-batch-delete-port-title = Delete Port
# $name is the port's name.
remote-batch-delete-port-text = Delete the RS-232-C port { $name }?
remote-batch-delete-button = Delete
remote-batch-deleted-port = Deleted port { $name }

## Partner

remote-batch-row-device = Device
# The device emulated and what it talks to: $device as "3780", $peer as "mainframe".
remote-batch-device-with = { $device } to { $peer }
remote-batch-peer-mainframe = mainframe
remote-batch-peer-word-processor = word processor
remote-batch-row-station = Station
remote-batch-station-primary = Primary
remote-batch-station-secondary = Secondary
remote-batch-row-file-service = File Service
remote-batch-row-submission = Submission Drawer
remote-batch-row-output = Output Drawer
remote-batch-row-check = Checked Every
remote-batch-minutes = { $minutes ->
    [one] { $minutes } minute
   *[other] { $minutes } minutes
}
remote-batch-row-usage = Line Usage
remote-batch-usage-dedicated = Dedicated
remote-batch-usage-automatic-dialing = Automatic dialing
remote-batch-usage-manual-dialing = Manual dialing
remote-batch-usage-answer-only = Answer only
remote-batch-row-phone = Phone Number
remote-batch-row-hours = Hours
remote-batch-all-hours = All hours
# $start and $end are times of day, as "7:15".
remote-batch-hours = { $start } to { $end }
remote-batch-row-recreate = Call Again
# $jobs waiting, or every $minutes.
remote-batch-recreate = At { $jobs } jobs waiting, or every { $minutes } minutes
remote-batch-row-inactivity = Hang Up When Idle
remote-batch-seconds = { $seconds } seconds
remote-batch-row-terminal = Terminal ID
remote-batch-row-security = Security ID
remote-batch-row-spooler = Spooler
remote-batch-row-bid = Bid Response
remote-batch-row-block = Block Size
remote-batch-bytes = { $bytes } bytes
remote-batch-row-signon = SIGNON
remote-batch-signon-hidden = Hidden
remote-batch-row-signoff = SIGNOFF
remote-batch-row-modified = Modified
remote-batch-delete-partner-ask = Delete Partner…
remote-batch-delete-partner-title = Delete Partner
# $name is the partner's name.
remote-batch-delete-partner-text = Delete the communication partner { $name }?
remote-batch-deleted-partner = Deleted partner { $name }

## Interpretation

remote-batch-row-received = Received Data
remote-batch-interp-dp = DP
remote-batch-interp-wp = WP
remote-batch-interp-xns = XNS
remote-batch-interp-uninterpreted = Uninterpreted
remote-batch-row-file-type = File Type
remote-batch-file-type-text = Text
remote-batch-file-type-unspecified = Unspecified
remote-batch-file-type-number = Number
remote-batch-row-print = Print (DC1)
remote-batch-row-punch = Punch (DC2)
remote-batch-dcn = Component selection code comes first
remote-batch-etx = ETX after each file sent
remote-batch-interpretation-set = Set the interpretation

## Statistics

remote-batch-since-start = Since started
remote-batch-since-reset = Since reset
# $since is when collection started; $span how long ago, as "2 h 5 m".
remote-batch-statistics-span = Since { $since } ({ $span })
remote-batch-reset-statistics = Reset
remote-batch-statistics-reset = Reset Remote Batch statistics
