## A server's Event Log page (src/ui/pages/log.rs).

log-title = Event Log
# Beside the title. $shown is the number of entries ($count) as shown, as "1,200".
log-copy-csv = Copy as CSV
# The headers of the CSV copy.
log-column-time = Time
log-column-source = Source
log-column-message = Message
log-load-older = Load Older
# Keep the newest line in view.
log-follow = Follow
log-filter = Message
log-every-source = All sources
log-column-count = Count
log-all-events = All events
log-failures = Failures
log-any-time = Any time
log-last-hour = Last hour
log-today = Today
log-last-week = Last 7 days
log-status = { $count ->
    [one] { $shown } event
   *[other] { $shown } events
}, { $failures ->
    [one] { $failures } failure
   *[other] { $failures } failures
}
