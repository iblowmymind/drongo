## Alarms worked out from each poll: src/alarms.rs

alarm-severity-warning = Warning
alarm-severity-minor = Minor
alarm-severity-major = Major
alarm-severity-critical = Critical
# Where an alarm comes from, when it is about the server itself.
alarm-source-server = Server

# A file drawer and the volume it is on.
alarm-source-drawer = { $drawer } on { $volume }
# A boot file and its number.
alarm-source-boot-file = { $file }, { $number }

alarm-not-set-up = Not set up
alarm-token-refused = Token refused
# $why is the reason the connection failed.
alarm-unreachable = Server unreachable ({ $why })
alarm-unknown-version = Drongo { $version }, another version than this manager's
alarm-service-stopped = Service stopped
alarm-service-not-run = Service not run
# $by is who stopped it, $reason what they gave as the reason.
alarm-printing-stopped = Printing stopped by { $by }
alarm-printing-stopped-because = Printing stopped by { $by }: { $reason }
alarm-queuing-stopped = Queuing stopped
alarm-queue-long = { $count ->
    [one] { $count } document waiting
   *[other] { $count } documents waiting
}
alarm-volumes-offline = { $count } of { $all } volumes offline
# $percent is a whole number.
alarm-drawer-full = Drawer { $percent }% full, { $pages } of { $limit } pages
alarm-circuit-waiting = Circuit waiting for the other end
alarm-circuit-stopped = Circuit stopped
alarm-mail-unread = { $count ->
    [one] { $count } message unread
   *[other] { $count } messages unread
}
alarm-boot-file-missing = { $count ->
    [one] Boot file not found
    [2] Boot file not found, requested twice
   *[other] Boot file not found, requested { $count } times
}
alarm-boot-file-empty = { $count ->
    [one] Boot file is empty
    [2] Boot file is empty, requested twice
   *[other] Boot file is empty, requested { $count } times
}
# The server's own databases. $made is a time today, or a day such as "22 Dec".
alarm-database-damaged = Database damaged. Last good copy: { $made }
alarm-database-waits = Restart the server to mend its damaged database
alarm-database-lost = Database damaged, no good copy left
alarm-database-mended = Damaged database put back from its copy of { $made }
# $why is the reason, such as a full disk.
alarm-databases-unsaved = Databases not backed up since { $made }: { $why }
alarm-databases-never-saved = Databases can't be backed up: { $why }
