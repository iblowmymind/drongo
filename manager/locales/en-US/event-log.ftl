### The Event Log page

## The page

event-log-filter = Message
event-log-every-source = All sources
event-log-all-events = All events
event-log-failures = Failures
event-log-any-time = Any time
event-log-last-hour = Last hour
event-log-today = Today
event-log-last-week = Last 7 days
# Keep the newest line in view.
event-log-follow = Follow
event-log-load-older = Load Older
event-log-copy-csv = Copy as CSV
event-log-status = { $count ->
    [one] { $shown } event
   *[other] { $shown } events
}, { $failures ->
    [one] { $failures } failure
   *[other] { $failures } failures
}

## The columns

event-log-column-time = Time
event-log-column-source = Source
event-log-column-count = Count
event-log-column-message = Message
