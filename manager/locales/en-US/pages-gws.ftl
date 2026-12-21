## The 850/860 Gateway Service page (src/ui/pages/gws.rs).

gws-title = 850/860 Gateway Service

## The configuration and the line.
gws-config-title = Configuration
gws-row-line = Line
gws-line-idle = Idle
gws-line-awaiting = Awaiting calls
gws-line-active = A word processor is connected
gws-row-clerk = Mail Clerk
gws-row-duplex = Duplex
gws-row-speed = Speed
gws-row-address = Line Address
gws-delete-config-title = Delete Configuration
gws-delete-config-text = Delete the gateway's configuration? It stops answering calls when it next starts.
gws-delete-button = Delete
gws-deleted-config = Deleted the gateway's configuration
gws-address-placeholder = host:port
gws-saved-config = Saved the gateway's configuration

## Statistics, as List Configuration names them.
gws-col-statistic = Statistic
gws-col-count = Count
gws-stat-sessions = Sessions
gws-stat-blocks-sent = Blocks sent
gws-stat-naks-received = Blocks NAK'd by remote
gws-stat-ttds-sent = TTDs sent
gws-stat-blocks-received = Good blocks received
gws-stat-waks-sent = WAKs sent
gws-stat-enqs-sent = ENQs sent
gws-stat-enqs-received = ENQs received
gws-stat-checksum-errors = Checksum errors
gws-stat-garbled = Garbled data errors
gws-stat-audible = Audible signals received
gws-stat-invalid-ids = Invalid terminal IDs
gws-stat-open-folder-failures = Open mail folder failures
gws-stat-delete-failures = Delete mail failures
gws-stat-deliver-failures = Deliver mail failures
gws-stat-translation-failures = 850 to 860 translation failures
gws-stat-format-850 = 850 format errors
gws-stat-format-860 = 860 format errors
gws-stat-gets-aborted = Gets aborted
gws-stat-get-timeouts = Get timeouts
gws-stat-security-ids = Security IDs received
gws-stat-invalid-polls = Invalid file polls
gws-stat-search-failures = Mail folder search failures
gws-stat-clearinghouse-down = Clearinghouse down
gws-stat-puts-aborted = Puts aborted
gws-stat-put-timeouts = Put timeouts
gws-stat-remote-disconnects = Remote disconnects
gws-stat-control-timeouts = Control send timeouts
gws-stat-create-failures = Create failures
gws-stat-create-timeouts = Create timeouts
gws-stat-unexpected-controls = Unexpected controls
gws-stat-unexpected-behavior = Unexpected remote behavior

gws-status = { $count ->
    [one] { $count } session
   *[other] { $count } sessions
}
gws-traffic = Traffic
gws-line-errors = Line Errors
gws-mail-failures = Mail Failures
gws-delete-ask = Delete…
