### The Alarms page, and the alarms' texts

## The page

alarms-tab-open = Open
alarms-tab-cleared = Cleared
alarms-filter = Filter
alarms-all-severities = All severities
alarms-acknowledge-all = Acknowledge All
alarms-acknowledge = Acknowledge
alarms-copy-csv = Copy as CSV
alarms-open-page = Open { $page }
alarms-none-open = No open alarms
alarms-status = { $open } open, { $acknowledged } acknowledged

## The columns

alarms-column-severity = Severity
alarms-column-server = Server
alarms-column-source = Source
alarms-column-condition = Condition
alarms-column-since = Since
alarms-column-cleared = Cleared
alarms-column-acknowledged = Acknowledged

## Severity and Source

alarms-severity-warning = Warning
alarms-severity-minor = Minor
alarms-severity-major = Major
alarms-severity-critical = Critical
# Where an alarm comes from, when it is about the server itself.
alarms-source-server = Server
# A file drawer and the volume it is on.
alarms-source-drawer = { $drawer } on { $volume }
# A boot file and its number.
alarms-source-boot-file = { $file }, { $number }

## Condition

alarms-condition-not-set-up = Not set up
# $why is the reason the connection failed.
alarms-condition-unreachable = Server unreachable ({ $why })
alarms-condition-unknown-version = Drongo { $version }, not the Manager's version
alarms-condition-service-stopped = Service stopped
alarms-condition-service-not-run = Service not run
# $by is who stopped it, $reason what they gave as the reason.
alarms-condition-printing-stopped = Printing stopped by { $by }
alarms-condition-printing-stopped-because = Printing stopped by { $by }: { $reason }
alarms-condition-queuing-stopped = Queuing stopped
alarms-condition-queue-long = { $count ->
    [one] { $count } document waiting
   *[other] { $count } documents waiting
}
alarms-condition-volumes-offline = { $count } of { $all } volumes offline
# $percent is a whole number.
alarms-condition-drawer-full = Drawer { $percent }% full, { $pages } of { $limit } pages
alarms-condition-circuit-waiting = Circuit waiting for the other end
alarms-condition-circuit-stopped = Circuit stopped
alarms-condition-mail-unread = { $count ->
    [one] { $count } message unread
   *[other] { $count } messages unread
}
alarms-condition-boot-file-missing = { $count ->
    [one] Boot file not found
    [2] Boot file not found, requested twice
   *[other] Boot file not found, requested { $count } times
}
alarms-condition-boot-file-empty = { $count ->
    [one] Boot file is empty
    [2] Boot file is empty, requested twice
   *[other] Boot file is empty, requested { $count } times
}
# The server's own databases. $made is a time today, or a day such as "22 Dec".
alarms-condition-database-damaged = Database damaged. Last good copy: { $made }
alarms-condition-database-waits = Database damaged. Restart the server to repair it
alarms-condition-database-lost = Database damaged, no good copy
alarms-condition-database-mended = Damaged database restored from its copy of { $made }
# $why is the reason, such as a full disk.
alarms-condition-databases-unsaved = Databases not backed up since { $made }: { $why }
alarms-condition-databases-never-saved = Databases not backed up: { $why }

## Restore Last Good Copy. $database is the database's name, $made a date and time.

alarms-restore = Restore Last Good Copy…
alarms-restore-title = Restore { $database }
alarms-restore-text = The copy of { $made } is restored when the server next starts. Changes made since then are lost.
alarms-restore-button = Restore
alarms-restore-done = Restart the server to restore { $database }
