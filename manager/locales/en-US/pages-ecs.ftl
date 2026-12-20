## The External Communication Service page (src/ui/pages/ecs.rs).

ecs-title = External Communication
# Fills "Your token can't see …", "No … reported yet." (said of ports).
ecs-unavailable-ports = ports
# The page's note: how many ports are in use now.
ecs-header-in-use = { $count } in use
ecs-add-port = Add Port…
ecs-stop-to-change = Stop the service to change ports.
ecs-running-hint = Stop the External Communication Service to add, change or delete ports.

## What a port is used for.
ecs-use-terminal = Asynchronous Terminal Emulation
ecs-use-dial-in = Asynchronous Dial-in
ecs-use-terminal-and-dial-in = Asynchronous Terminal Emulation and Dial-in

## A port's line settings.
ecs-data-bits-five = five
ecs-data-bits-six = six
ecs-data-bits-seven = seven
ecs-data-bits-eight = eight
ecs-parity-none = none
ecs-parity-odd = odd
ecs-parity-even = even
ecs-stop-bits-one = one
ecs-stop-bits-two = two
# A line speed; $rate is in bits per second, as "9600" or "134.5".
ecs-speed-bps = { $rate } bps
# The Speed column: $speed is a speed (as "9600 bps"), $bits the data
# bits (as "eight"), $parity the parity's first letter, $stop the stop
# bits (as "one").
ecs-line-settings = { $speed } { $bits }{ $parity }{ $stop }

## The list of ports.
ecs-ports = Ports
ecs-no-ports = No ports yet. A port connects workstations to another computer's terminal.
ecs-col-line = Line
ecs-col-port = Port
ecs-col-use = Use
ecs-col-speed = Speed
ecs-col-host = Host
ecs-col-in-use = In use
ecs-col-connections = Connections
ecs-col-traffic = Traffic
ecs-in-use = In use
ecs-idle = Idle
# $denied is how many connections were refused.
ecs-connections = { $connections } ({ $denied } denied)
# $sent and $received are amounts of data, as "1.2 KB".
ecs-traffic = { $sent } out, { $received } in
ecs-edit-port = Edit…
ecs-delete-port = Delete Port
ecs-delete-port-text = Delete the port { $name }?
ecs-delete-button = Delete
ecs-deleted-port = Deleted port { $name }
ecs-serial-traffic = Serial traffic
# The graph's series: bytes sent and received each second.
ecs-graph-bytes = bytes/s
# A rate on the graph; $bytes is an amount of data, as "1.2 KB".
ecs-bytes-per-second = { $bytes }/s

## Adding or editing a port.
ecs-add-port-title = Add Port
ecs-edit-port-title = Edit Port
ecs-row-name = Name
ecs-row-description = Description
# The port's line number.
ecs-row-line-number = Line
ecs-row-use = Use
ecs-row-speed = Speed
ecs-row-data-bits = Data bits
ecs-row-parity = Parity
ecs-row-stop-bits = Stop bits
# The line's options: full duplex, XON/XOFF flow control, DCE.
ecs-row-line = Line
ecs-full-duplex = Full duplex
ecs-xon-xoff = XON/XOFF
ecs-dce = DCE
ecs-row-dialing = Dialing
ecs-autodialer = Autodialer
ecs-auto-its = Auto ITS
ecs-row-access = Who may use it
ecs-access-hint = everyone (or a group)
ecs-row-host = Bridged to
ecs-host-hint = host:port
ecs-save-button = Save
ecs-saved-port = Saved port { $name }
