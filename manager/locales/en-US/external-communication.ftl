### The External Communication page

## The page

external-communication-title = External Communication Service
external-communication-add-port = Add Port…
external-communication-tcp-entry = TCP-IP Services…
external-communication-stop-to-change = Stop the service to change ports
external-communication-status = { $count ->
    [one] { $count } port
   *[other] { $count } ports
}, { $used } in use

## The ports

external-communication-col-line = Line
external-communication-col-port = Port
external-communication-col-use = Use
external-communication-col-settings = Settings
external-communication-col-host = Host
external-communication-col-in-use = In use
external-communication-col-connections = Connections
external-communication-col-denied = Denied
external-communication-col-sent = Sent
external-communication-col-received = Received
# The Settings column: $speed is a speed (as "9600 bps"), $bits the data
# bits (as "8"), $parity "none", "odd" or "even".
external-communication-line-settings = { $speed }, { $bits } bits, { $parity ->
    [none] no
   *[other] { $parity }
} parity

## Add Port, and the chosen port

external-communication-add-port-title = Add Port
external-communication-row-name = Name
external-communication-row-description = Description
# The port's line number.
external-communication-row-line-number = Line
external-communication-row-use = Use
external-communication-use-terminal = Asynchronous Terminal Emulation
external-communication-use-dial-in = Asynchronous Dial-in
external-communication-use-terminal-and-dial-in = Asynchronous Terminal Emulation and Dial-in
external-communication-row-host = Host
external-communication-host-hint = host:port
# How the port talks to its host. Automatic: as raw TCP until the host
# sends a Telnet command.
external-communication-row-protocol = Protocol
external-communication-protocol-automatic = Automatic
external-communication-protocol-raw = Raw TCP
external-communication-protocol-telnet = Telnet
external-communication-row-access = Access
external-communication-access-hint = everyone (or a group)
external-communication-row-speed = Speed
# A line speed; $rate is in bits per second, as "9600" or "134.5".
external-communication-speed-bps = { $rate } bps
external-communication-row-data-bits = Data bits
external-communication-data-bits-five = 5
external-communication-data-bits-six = 6
external-communication-data-bits-seven = 7
external-communication-data-bits-eight = 8
external-communication-row-parity = Parity
external-communication-parity-none = none
external-communication-parity-odd = odd
external-communication-parity-even = even
external-communication-row-stop-bits = Stop bits
external-communication-stop-bits-one = 1
external-communication-stop-bits-two = 2
# The line's options: full duplex, XON/XOFF flow control, DCE.
external-communication-row-line = Line Options
external-communication-full-duplex = Full duplex
external-communication-xon-xoff = XON/XOFF
external-communication-dce = DCE
external-communication-autodialer = Autodialer
external-communication-auto-its = Auto ITS
# What a Telnet host is told the terminal is; the hint is for an empty field.
external-communication-row-terminal-type = Terminal
external-communication-terminal-type-hint = none (e.g. VT220)
external-communication-add-button = Add
external-communication-saved-port = Saved port { $name }

## Delete Port

external-communication-delete-port-ask = Delete Port…
external-communication-delete-port = Delete Port
external-communication-delete-port-text = Delete the port { $name }?
external-communication-delete-button = Delete
external-communication-deleted-port = Deleted port { $name }

## TCP-IP Services Entry

external-communication-tcp-title = TCP-IP Services Entry
external-communication-tcp-save = Save
external-communication-tcp-saved = Saved TCP-IP Services entry { $name }
external-communication-tcp-deleted = Deleted TCP-IP Services entry
