## Alarms worked out from each poll: src/alarms.rs

alarm-severity-warning = Warning
alarm-severity-minor = Minor
alarm-severity-major = Major
alarm-severity-critical = Critical
# Where an alarm comes from, when it is about the server itself.
alarm-source-server = Server

alarm-not-set-up = The server is new and needs setting up.
alarm-token-refused = The server doesn't accept the token.
# $why is the reason the connection failed.
alarm-unreachable = Can't reach the server ({ $why }).
alarm-unknown-version = The server runs Drongo { $version }, which this manager doesn't fully know. Some pages may not work.
alarm-service-stopped = { $service } is stopped.
alarm-service-not-run = { $service } is not run.
# $by is who stopped it, $reason what they gave as the reason.
alarm-printing-stopped = Printing stopped by { $by }.
alarm-printing-stopped-because = Printing stopped by { $by }: { $reason }.
alarm-queuing-stopped = Queuing is stopped, so new documents are turned away.
alarm-queue-long = { $count ->
    [one] { $count } document is waiting.
   *[other] { $count } documents are waiting.
}
alarm-volume-open = The volume is open, so users can't reach it.
alarm-volume-closed = The volume is closed, so users can't reach it.
# $percent is a whole number.
alarm-drawer-full = The drawer is { $percent }% full ({ $pages } of { $limit } pages).
alarm-circuit-waiting = The circuit is down (waiting for the other end).
alarm-circuit-stopped = The circuit is down (stopped).
alarm-mail-unread = { $count ->
    [one] { $count } message is unread.
   *[other] { $count } messages are unread.
}
