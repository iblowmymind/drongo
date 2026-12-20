## The Librarian Service page (src/ui/pages/librarian.rs).

lib-title = Librarian
# The page's note: how many databases it serves.
lib-header-count = { $count ->
    [one] { $count } database
   *[other] { $count } databases
}
lib-create = Create Database…
lib-back-up-now = Back Up Now
lib-no-backup-paths = No database has a backup path.

## What the server said about the last backup.
lib-results = Results
lib-clear-results = Clear
# $name is the database's name.
lib-backed-up = { $name }: backup completed.
lib-nothing-to-back-up = No database has a backup path.

## The list of databases.
lib-databases = Databases
lib-no-databases = No databases yet.
lib-col-database = Database
lib-col-authentication = Authentication
lib-col-backup = Backup
lib-col-registered = Registered
lib-col-size = Size
lib-auth-strong = Strong
lib-auth-simple = Simple
lib-no-backup = None
# $path is where backups go, $versions how many are kept.
lib-backup-versions = { $path } (keeps { $versions })
lib-yes = Yes
lib-no = No

## The selected database's settings.
lib-choose-database = Choose a database.
lib-row-readers = Readers
lib-row-writers = Writers
lib-row-authentication = Authentication
lib-row-backup-path = Backup path
lib-row-versions = Versions kept
lib-row-registered = In Clearinghouse
lib-row-modified = Last changed
lib-save = Save
lib-revert = Revert
lib-register = Register
lib-unregister = Unregister
lib-destroy = Destroy
lib-stop-first = Stop the Librarian Service first.
# $name is the database's name.
lib-saved = Saved { $name }
lib-registered = Registered { $name } in the Clearinghouse
lib-unregistered = Took { $name } out of the Clearinghouse
lib-destroy-title = Destroy Database
lib-destroy-text = Destroy { $name } and every libject in it? This can't be undone.
lib-destroyed = Destroyed { $name }

## The libjects in the selected database.
# $name is the database's name.
lib-libjects = Libjects in { $name }
lib-filter = Filter libjects
# How many of the libjects listed are checked out.
lib-checked-out-count = { $count } checked out
lib-no-libjects = No libjects.
lib-col-libject = Libject
lib-col-checked-out-by = Checked out by
lib-check-in = Check In
# $name is the libject's name.
lib-checked-in = Checked in { $name }
lib-show-more = Show More
# $count is how many libjects the server lists at most.
lib-first-only = Showing the first { $count }.

## Create Database.
lib-create-title = Create Database
lib-row-name = Name
lib-create-button = Create
# $name is the new database's name.
lib-created = Created database { $name }
