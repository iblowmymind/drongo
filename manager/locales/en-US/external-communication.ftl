### The External Communication page

## The page

external-communication-title = External Communication Service
external-communication-add-port = Add Port…
external-communication-add-host = Add IBM 3270 Host…
external-communication-tcp-entry = TCP-IP Services…
external-communication-status = { $count ->
    [one] { $count } port
   *[other] { $count } ports
}, { $used } in use
external-communication-status-hosts = { $count ->
    [one] { $count } IBM 3270 host
   *[other] { $count } IBM 3270 hosts
}, { $used } in use

## The ports

external-communication-col-line = Line
external-communication-col-name = Name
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
external-communication-ibm3270-settings = { $speed }, { $devices ->
    [one] { $devices } device
   *[other] { $devices } devices
}
external-communication-ibm3270-settings-devices = { $devices ->
    [one] { $devices } device
   *[other] { $devices } devices
}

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
external-communication-protocol-ssh = SSH
external-communication-ssh-host-hint = host[:22]
external-communication-row-ssh-user = SSH user
external-communication-ssh-user-hint = prompt on terminal
external-communication-row-ssh-key = Private key
external-communication-ssh-key-loaded = Loaded
external-communication-ssh-key-none = None
external-communication-ssh-key-unreadable = Can't be read any more
external-communication-ssh-key-pending = Selected: { $name }
external-communication-ssh-key-clear-pending = Will be removed
external-communication-ssh-key-upload = Upload Key…
external-communication-ssh-key-clear = Clear
external-communication-ssh-key-pick-title = Choose SSH Private Key
external-communication-ssh-key-invalid-utf8 = The selected key file is not valid UTF-8 text.
# The key an SSH host showed the first time, as "SHA256:...".
external-communication-row-ssh-host-key = Host key
external-communication-ssh-host-key-forget = Forget
external-communication-ssh-host-key-forgotten = Forgot the host key of { $name }
external-communication-ssh-password-hint = If no key is set (or key auth fails), the terminal prompts for “Password:”.
external-communication-row-access = Access
external-communication-access-hint = everyone (or a group)
external-communication-row-dial-in = Dial-in address
external-communication-dial-in-error = Not answering: { $why }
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

external-communication-section-host = IBM 3270 Host
external-communication-section-port = RS-232-C Port
external-communication-link-bsc = BSC
external-communication-link-sna = SDLC/SNA
external-communication-row-default = Default host
external-communication-default-checkbox = Default for this port
external-communication-row-controller = Controller
external-communication-add-controller = Add Controller
external-communication-remove-controller = Remove
external-communication-access-each = Per device
# One device's access; $number is 1 to 8.
external-communication-row-device = Device { $number }
external-communication-row-devices = Devices
external-communication-row-buffer = Buffer
external-communication-row-language = Language
external-communication-row-xid = XID
external-communication-xid-hint = 5 hex digits
external-communication-row-phone = Phone
external-communication-row-shared-with = Shared with
external-communication-new-bsc-port = New BSC port
external-communication-new-sna-port = New SNA port
external-communication-add-host-title = Add IBM 3270 Host
external-communication-saved-host = Saved IBM 3270 host { $name }
external-communication-delete-host-ask = Delete Host…
external-communication-delete-host = Delete IBM 3270 Host
external-communication-delete-host-text = Delete the IBM 3270 host { $name }?
external-communication-delete-host-and-port-text = Delete the IBM 3270 host { $name } and its port { $port }?
external-communication-deleted-host = Deleted IBM 3270 host { $name }
