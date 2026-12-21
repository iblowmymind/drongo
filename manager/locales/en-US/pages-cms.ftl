## The Communications Monitoring Service page (src/ui/pages/cms.rs).

cms-title = Communications Monitoring Service
cms-start-logging = Start Logging
cms-stop-logging = Stop Logging
cms-logging-started = Started logging
cms-logging-stopped = Stopped logging

## Protocols, levels and display formats.
cms-protocol-rs232c = RS-232-C
cms-protocol-sna = SNA
cms-protocol-x25 = X.25
cms-level-sdlc = SDLC
cms-level-path-lu-pu = Path Control (LU and PU)
cms-level-path-pu = Path Control (PU only)
cms-level-all = All levels
cms-format-hex = Hexadecimal
cms-format-octal = Octal
cms-format-ascii = ASCII
cms-format-ebcdic = EBCDIC
# A port the server no longer has; $line is its number.
cms-line-number = Line { $line }

## The monitoring profile.
cms-profile-title = Monitoring Profile
cms-row-protocol = Protocol
cms-row-level = Level
cms-row-port = Port
cms-row-entry-size = Bytes per Entry
cms-row-log-size = Entries per Log
cms-row-format = Display Format
cms-row-log-name = Log Name
cms-row-comment = Comment
cms-row-remote = Store In
cms-row-set-by = Set By
cms-include-statistics = Include statistics in the log
cms-auto-logging = Store logs remotely
cms-remote-placeholder = (Service:Domain:Organization)Drawer/Folder
cms-row-max-logs = Most Logs Stored
cms-row-store-every = Store Every Nth Log
cms-saved-profile = Set the monitoring profile

## Logging and the working logs.
# $log is a working log's number, 1 or 2.
cms-logging-into = Logging into log { $log }
cms-filing = Storing a log remotely
cms-row-stored = Logs Stored
# $filed logs stored remotely of at most $max.
cms-stored = { $filed } of { $max }
cms-stored-threshold = Full
cms-log-tab = Log { $log }

cms-row-auto = Auto-Logging
cms-not-logging = Not logging
cms-status = { $port }, { $protocol }
