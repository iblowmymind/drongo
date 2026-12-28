### The External Communication page

## The page

external-communication-title = External Communication Service
external-communication-tab-ports = Ports
external-communication-tab-ibm3270 = IBM 3270 Hosts
external-communication-add-port = Add Port…
external-communication-add-host = Add IBM 3270 Host…
external-communication-tcp-entry = TCP-IP Services…
external-communication-stop-to-change = Stop the service to change ports
external-communication-stop-emulation-to-change = Stop IBM 3270 Emulation to change hosts
external-communication-status = { $count ->
    [one] { $count } port
   *[other] { $count } ports
}, { $used } in use
external-communication-status-hosts = { $count ->
    [one] { $count } IBM 3270 host
   *[other] { $count } IBM 3270 hosts
}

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
external-communication-sync-settings-full = { $speed }, full duplex
external-communication-sync-settings-half = { $speed }, half duplex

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
external-communication-use-ibm3270-sna = IBM 3270 SNA Emulation
external-communication-use-ibm3270-bsc = IBM 3270 BSC Emulation
external-communication-use-siemens = Siemens 9750 MSV1 Emulation
external-communication-use-fujitsu = Fujitsu 6650 Emulation
external-communication-use-hitachi = Hitachi 560 Emulation
external-communication-use-nec = NEC 6300 Emulation
external-communication-use-univac = Univac 50 Emulation
external-communication-use-tcp-ip = TCP-IP Services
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
external-communication-nrzi = NRZI
external-communication-idle-flags = Idle flags
# What a Telnet host is told the terminal is; "none" tells it nothing.
external-communication-row-terminal-type = Terminal
external-communication-terminal-type-none = none
external-communication-terminal-presets = Presets
external-communication-terminal-type-invalid = Up to 40 ASCII characters, with no spaces.
external-communication-add-ibm-host-checkbox = Also add IBM 3270 Host
external-communication-row-ibm-host-name = Host name
external-communication-row-tn3270-host = TN3270 host
external-communication-row-linked-hosts = 3270 Hosts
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

## IBM 3270 Hosts

external-communication-emulation-start = Start
external-communication-emulation-stop = Stop
external-communication-emulation-started = Started IBM 3270 Emulation
external-communication-emulation-stopped = Stopped IBM 3270 Emulation
external-communication-emulation-stop-title = Stop IBM 3270 Emulation
external-communication-emulation-stop-text = Disconnect active 3270 sessions while stopping IBM 3270 Emulation?
external-communication-state-started = Started
external-communication-state-quiescing = Quiescing
external-communication-state-stopped = Stopped
external-communication-sessions = { $count ->
    [one] { $count } active session
   *[other] { $count } active sessions
}
external-communication-col-link = Link
external-communication-col-tn3270 = TN3270 Host
external-communication-col-devices = Devices
external-communication-col-default = Default
external-communication-link-bsc = BSC
external-communication-link-sna = SDLC/SNA
external-communication-default-yes = Default
external-communication-row-default = Default host
external-communication-default-checkbox = Default for this port
external-communication-row-controller = Controller
external-communication-row-devices = Devices
external-communication-row-buffer = Buffer
external-communication-row-language = Language
external-communication-new-bsc-port = New BSC port
external-communication-new-sna-port = New SNA port
external-communication-add-host-title = Add IBM 3270 Host
external-communication-saved-host = Saved IBM 3270 host { $name }
external-communication-delete-host-ask = Delete Host…
external-communication-delete-host = Delete IBM 3270 Host
external-communication-delete-host-text = Delete the IBM 3270 host { $name }?
external-communication-deleted-host = Deleted IBM 3270 host { $name }
external-communication-no-hosts = No IBM 3270 hosts configured.
