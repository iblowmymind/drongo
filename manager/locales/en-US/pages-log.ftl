## A server's Event Log page (src/ui/pages/log.rs).

log-title = Event Log
# Beside the title. $shown is the number of entries ($count) as shown, as "1,200".
log-entries = { $count ->
    [one] { $shown } entry
   *[other] { $shown } entries
}
log-copy-csv = Copy as CSV
# The headers of the CSV copy.
log-column-time = Time
log-column-source = Source
log-column-message = Message
log-load-older = Load Older
# Keep the newest line in view.
log-follow = Follow
log-filter = Filter messages
log-every-source = Every source
log-none-match = Nothing logged matches.
