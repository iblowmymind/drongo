## The Librarian Service page (src/ui/pages/librarian.rs).

lib-title = Librarian Service
lib-create = Create Database…
lib-back-up-now = Back Up Now

## What the server said about the last backup.
# $name is the database's name.
lib-backed-up = { $name }: backup completed.

## The list of databases.
lib-col-database = Database
lib-col-authentication = Authentication
lib-col-backup = Backup Path
lib-col-registered = Registered
lib-col-size = Size
lib-auth-strong = Strong
lib-auth-simple = Simple
lib-no-backup = None
lib-yes = Yes
lib-no = No

## The selected database's settings.
lib-row-readers = Readers
lib-row-writers = Writers
lib-row-authentication = Authentication
lib-row-backup-path = Backup Path
lib-row-versions = Versions Kept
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
lib-filter = Libject
lib-col-libject = Libject
lib-col-checked-out-by = Checked Out By
lib-check-in = Check In…
# $name is the libject's name.
lib-checked-in = Checked in { $name }

## Create Database.
lib-create-title = Create Database
lib-row-name = Name
lib-create-button = Create
# $name is the new database's name.
lib-created = Created database { $name }

lib-status = { $count ->
    [one] { $count } database
   *[other] { $count } databases
}
lib-status-out = { $count ->
    [one] { $count } libject checked out
   *[other] { $count } libjects checked out
}
lib-col-checked-out = Checked Out
lib-col-versions = Versions
lib-col-changed = Changed
lib-destroy-ask = Destroy…
lib-tab-libjects = Libjects
lib-tab-settings = Settings
lib-all-libjects = All libjects
lib-only-checked-out = Checked out
lib-check-in-title = Check In Libject
lib-check-in-text = Check in { $name } without the changes { $user } has made?
lib-check-in-button = Check In
