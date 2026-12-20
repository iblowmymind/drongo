## The Communications Monitoring Service page (src/ui/pages/cms.rs).

cms-title = Comms Monitoring
# The page's note: $log is the working log being written, 1 or 2.
cms-header-logging = Logging into log { $log }
cms-start-logging = Start Logging
cms-stop-logging = Stop Logging
cms-logging-started = Started logging
cms-logging-stopped = Stopped logging
cms-yes = Yes
cms-no = No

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
cms-profile-title = Monitoring profile
cms-row-protocol = Protocol
cms-row-level = Level
cms-row-statistics = Statistics in log
cms-row-port = Port
cms-row-entry-size = Bytes per entry
cms-bytes = { $bytes } bytes
cms-row-log-size = Entries per log
cms-entry-count = { $count } entries
cms-row-format = Display format
cms-row-log-name = Log name
cms-row-comment = Comment
cms-row-remote = Auto-logging to
cms-no-auto-logging = Off
cms-row-every = Stored
# Every $every-th log is stored, at most $max.
cms-every-nth = Every { $every ->
    [one] log
   *[other] { $every } logs
}, at most { $max }
cms-row-set-by = Set by
cms-edit-profile = Edit Profile…
cms-edit-profile-title = Monitoring Profile
cms-include-statistics = Include statistics in the log
cms-auto-logging = Back logs up automatically
cms-remote-placeholder = (Service:Domain:Organization)Drawer/Folder
cms-row-max-logs = Most logs stored
cms-row-store-every = Store every Nth log
cms-save-button = Save
cms-saved-profile = Set the monitoring profile

## Logging and the working logs.
cms-logging-title = Logging
cms-row-logging = Logging
# $log is a working log's number, 1 or 2.
cms-logging-into = Into log { $log }
cms-log-not-active = Stopped (log { $log } last)
cms-no-log-used = No log used since the server started
cms-row-working-log = Log { $log }
# $count entries of at most $max.
cms-entries = { $count } of { $max } entries
cms-row-filing = Filing
cms-filing = Storing a log remotely
cms-row-stored = Logs stored
# $filed logs stored remotely of at most $max.
cms-stored = { $filed } of { $max }
cms-stored-threshold = { $filed } of { $max }, auto-logging stopped
cms-logs-title = Working logs
cms-log-tab = Log { $log }
