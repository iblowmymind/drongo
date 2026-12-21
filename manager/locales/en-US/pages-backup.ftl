## The File Service's Backup & Restore tab (src/ui/pages/backup.rs).

## Backing up now.
backup-title = Back Up
backup-row-target = Back up
backup-row-archive = Archive file
# When the server is another computer.
backup-row-archive-server = Archive file on the server
backup-row-files = Files
backup-whole-volume = All of { $volume }
backup-full = All files
backup-changed = Changed since the last
backup-browse = Browse…
backup-archives = Archives
backup-path-ending = The archive's name must end in .tar.gz
backup-now = Back Up Now
# $target is a volume or a drawer, as "Archive / Tom".
backup-started = Started backing up { $target }

## What is running.
backup-running = Backing up { $target }
backup-copying = Copying a container of { $target }
restore-running = Restoring to { $target }
backup-so-far = { $count ->
    [one] { $count } file, { $size }
   *[other] { $count } files, { $size }
}
backup-stop = Stop
backup-stopped = Stopped the backup or restore of { $volume }

## Restoring.
restore-title = Restore
restore-row-what = Restore
restore-everything = Everything in it
restore-row-volume = To volume
restore-row-existing = Files already there
restore-newer = Keep newer
restore-overwrite = Overwrite
restore-version = Add as new version
restore-button = Restore…
restore-confirm-button = Restore
# $when is a date and time.
restore-holds-full = { $count ->
    [one] { $volume } on { $when }: { $count } file
   *[other] { $volume } on { $when }: { $count } files
}
restore-holds-changed = { $count ->
    [one] { $volume } on { $when }: { $count } changed file
   *[other] { $volume } on { $when }: { $count } changed files
}
restore-with-before = { $count ->
    [one] The backup it follows is restored with it.
   *[other] The { $count } backups it follows are restored with it.
}
restore-missing = A backup it follows is missing: { $path }
restore-confirm-newer = Restore to { $target }? Files that are newer there stay as they are.
restore-confirm-overwrite = Restore to { $target }? Files there are replaced with the ones in the backup, even if they are newer.
restore-confirm-version = Restore to { $target }? Files that differ are added as new versions.
restore-started = Started restoring to { $target }
restore-done = { $count ->
    [one] Restored { $count } file to { $volume } { $ago }
   *[other] Restored { $count } files to { $volume } { $ago }
}
restore-ended = { $count ->
    [one] Ended after { $count } file: { $why }
   *[other] Ended after { $count } files: { $why }
}

## Schedules.
backup-schedules = Schedules
backup-schedules-none = No schedules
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
backup-row-cycle = All files again after
backup-cycle-days = days (0 is every time)
# {"{date}"} is typed as it is.
backup-path-date = {"{date}"} in the name becomes the day of the backup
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

## Backups made.
backup-made = Backups
backup-made-none = No backups yet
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
