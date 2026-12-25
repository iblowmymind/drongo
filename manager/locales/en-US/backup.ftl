### The Backup & Restore tab of the File Service page

## Backing up now

backup-title = Back Up
backup-row-target = Back up
backup-row-archive = Archive file
# When the server is another computer.
backup-row-archive-server = Archive file on the server
backup-row-files = Files
backup-whole-volume = All drawers
backup-full = All files
backup-changed = Changed files
backup-browse = Browse…
backup-archives = Archives
backup-path-ending = The archive's name must end in .tar.gz
backup-now = Back Up Now
# $target is a volume or a drawer, as "Archive / Tom".
backup-started = Started backing up { $target }

## What is running

backup-running = Backing up { $target }
backup-copying = Copying a container of { $target }
backup-restore-running = Restoring to { $target }
backup-so-far = { $count ->
    [one] { $count } file, { $size }
   *[other] { $count } files, { $size }
}
backup-stop = Stop
backup-stopped = Stopped the backup or restore of { $volume }

## Restoring

backup-restore-title = Restore
backup-restore-row-what = Restore
backup-restore-everything = Everything in it
backup-restore-row-volume = To volume
backup-restore-row-existing = Files already there
backup-restore-newer = Keep newer
backup-restore-overwrite = Overwrite
backup-restore-version = Add as new version
backup-restore-button = Restore…
backup-restore-confirm-button = Restore
# $when is a date and time.
backup-restore-holds-full = { $count ->
    [one] { $volume } on { $when }: { $count } file
   *[other] { $volume } on { $when }: { $count } files
}
backup-restore-holds-changed = { $count ->
    [one] { $volume } on { $when }: { $count } changed file
   *[other] { $volume } on { $when }: { $count } changed files
}
backup-restore-with-before = { $count ->
    [one] The backup it follows is restored with it.
   *[other] The { $count } backups it follows are restored with it.
}
backup-restore-missing = A backup it follows is missing: { $path }
backup-restore-confirm-newer = Restore to { $target }? Files that are newer there stay as they are.
backup-restore-confirm-overwrite = Restore to { $target }? Files there are replaced with the ones in the backup, even if they are newer.
backup-restore-confirm-version = Restore to { $target }? Files that differ are added as new versions.
backup-restore-started = Started restoring to { $target }
backup-restore-done = { $count ->
    [one] Restored { $count } file to { $volume } { $ago }
   *[other] Restored { $count } files to { $volume } { $ago }
}
backup-restore-ended = { $count ->
    [one] Ended after { $count } file: { $why }
   *[other] Ended after { $count } files: { $why }
}

## Mirroring from the PARC archive

backup-mirror-button = Mirror from PARC Archive…
backup-mirror-title = Mirror from PARC Archive
backup-mirror-row-paths = Paths
backup-mirror-example = [IO]<Murray>, [Cyan]<Cedar6.1>Top>*.germ
backup-mirror-start = Mirror
backup-mirror-started = Started mirroring from the PARC archive
backup-mirror-finding = Looking up the paths…
# $done and $all are sizes, as 1.5 MB.
backup-mirror-downloaded = { $done } of { $all }
backup-mirror-running = Downloading from the PARC archive
backup-mirror-stopped = Cancelled the mirror from the PARC archive

## Schedules

backup-schedules = Schedules
backup-schedule-add = Add Schedule…
backup-schedule-edit = Edit…
backup-schedule-delete = Delete…
backup-run-now = Run Now
backup-schedule-add-title = Add Schedule
backup-schedule-edit-title = Edit Schedule
backup-schedule-delete-title = Delete Schedule
backup-schedule-delete-text = Delete the backup schedule of { $target }? Backups already made stay.
backup-schedule-deleted = Deleted the schedule of { $target }
backup-schedule-saved = Saved the schedule of { $target }
backup-schedule-on = Turned on the schedule of { $target }
backup-schedule-off = Turned off the schedule of { $target }
backup-col-on = On
backup-col-target = Volume or drawer
backup-col-schedule = Schedule
backup-col-last = Last run
backup-col-to = Destination
backup-never = Never
backup-could-not-start = Could not start
backup-row-every = Every
backup-unit-hours = Hours
backup-unit-days = Days
backup-row-start = Start at
backup-row-stop = Stop by
backup-row-cycle = Full backup every
backup-cycle-days = days, 0 for every time
# {"{date}"} is typed as it is.
backup-path-date = {"{date}"} is replaced with the date
backup-time-format = Type times as hh:mm
backup-every-days = { $count ->
    [one] Every day
   *[other] Every { $count } days
}
backup-every-hours = { $count ->
    [one] Every hour
   *[other] Every { $count } hours
}
backup-from = { $every } from { $start }
backup-until = { $every } until { $stop }
backup-between = { $every } from { $start } to { $stop }

## Backups made

backup-made = Backups
backup-made-restore = Restore…
backup-made-delete = Delete…
backup-made-delete-title = Delete Backup
backup-made-delete-text = Delete { $path }? This cannot be undone.
backup-made-deleted = Deleted { $path }
backup-col-when = Started
backup-col-holds = Holds
backup-holds-changed = Changed
backup-col-count = Files
backup-col-size = Size
backup-col-result = Result
backup-result-running = Running
backup-result-done = Complete
backup-result-gone = File is gone
