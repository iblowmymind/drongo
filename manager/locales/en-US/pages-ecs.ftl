## The External Communication Service page (src/ui/pages/ecs.rs).

ecs-title = External Communication Service
ecs-add-port = Add Port…
ecs-stop-to-change = Stop the service to change ports

## The TCP-IP Services entry, by which VP TCP reaches TCP hosts.
ecs-tcp-entry = TCP-IP Services…
ecs-tcp-title = TCP-IP Services Entry
ecs-tcp-save = Save
ecs-tcp-saved = Saved TCP-IP Services entry { $name }
ecs-tcp-deleted = Deleted TCP-IP Services entry

## What a port is used for.
ecs-use-terminal = Asynchronous Terminal Emulation
ecs-use-dial-in = Asynchronous Dial-in
ecs-use-terminal-and-dial-in = Asynchronous Terminal Emulation and Dial-in

## A port's line settings.
ecs-data-bits-five = 5
ecs-data-bits-six = 6
ecs-data-bits-seven = 7
ecs-data-bits-eight = 8
ecs-parity-none = none
ecs-parity-odd = odd
ecs-parity-even = even
ecs-stop-bits-one = 1
ecs-stop-bits-two = 2
# A line speed; $rate is in bits per second, as "9600" or "134.5".
ecs-speed-bps = { $rate } bps
# The Settings column: $speed is a speed (as "9600 bps"), $bits the data
# bits (as "8"), $parity "none", "odd" or "even".
ecs-line-settings = { $speed }, { $bits } bits, { $parity ->
    [none] no
   *[other] { $parity }
} parity

## The list of ports.
ecs-col-line = Line
ecs-col-port = Port
ecs-col-use = Use
ecs-col-host = Host
ecs-col-in-use = In use
ecs-col-connections = Connections
ecs-delete-port = Delete Port
ecs-delete-port-text = Delete the port { $name }?
ecs-delete-button = Delete
ecs-deleted-port = Deleted port { $name }

## Adding or editing a port.
ecs-add-port-title = Add Port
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
ecs-row-line = Line Options
ecs-full-duplex = Full duplex
ecs-xon-xoff = XON/XOFF
ecs-dce = DCE
ecs-autodialer = Autodialer
ecs-auto-its = Auto ITS
ecs-row-access = Access
ecs-access-hint = everyone (or a group)
ecs-row-host = Host
ecs-host-hint = host:port
ecs-saved-port = Saved port { $name }
ecs-col-settings = Settings
ecs-col-denied = Denied
ecs-col-sent = Sent
ecs-col-received = Received
ecs-delete-port-ask = Delete Port…
ecs-add-button = Add
ecs-status = { $count ->
    [one] { $count } port
   *[other] { $count } ports
}, { $used } in use
