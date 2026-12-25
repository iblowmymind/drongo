### The Librarian page

## The page

librarian-title = Librarian Service
librarian-create = Create Database…
librarian-tab-libjects = Libjects
librarian-tab-settings = Settings
librarian-status = { $count ->
    [one] { $count } database
   *[other] { $count } databases
}
librarian-status-out = { $count ->
    [one] { $count } libject checked out
   *[other] { $count } libjects checked out
}

## The databases

librarian-col-database = Database
librarian-col-size = Size
librarian-col-registered = Registered
librarian-yes = Yes
librarian-no = No
librarian-col-authentication = Authentication
librarian-auth-strong = Strong
librarian-auth-simple = Simple
librarian-col-backup = Backup Path
librarian-no-backup = None

## Libjects

# $name is the database's name.
librarian-filter = Libject
librarian-all-libjects = All libjects
librarian-only-checked-out = Checked out
librarian-col-libject = Libject
librarian-col-versions = Versions
librarian-col-changed = Changed
librarian-col-checked-out = Checked Out
librarian-col-checked-out-by = Checked Out By
librarian-check-in = Check In…
librarian-check-in-title = Check In Libject
librarian-check-in-text = Check in { $name } without the changes { $user } has made?
librarian-check-in-button = Check In
# $name is the libject's name.
librarian-checked-in = Checked in { $name }

## Settings

librarian-row-readers = Readers
librarian-row-writers = Writers
librarian-row-authentication = Authentication
librarian-row-backup-path = Backup Path
librarian-row-versions = Versions Kept
# $name is the database's name.
librarian-saved = Saved { $name }

## A database's buttons

librarian-back-up-now = Back Up Now
# $name is the database's name.
librarian-backed-up = { $name }: backup completed.
librarian-register = Register
librarian-registered = Registered { $name }
librarian-unregister = Unregister
librarian-unregistered = Unregistered { $name }
librarian-destroy-ask = Destroy…
librarian-stop-first = Stop the Librarian Service first
librarian-destroy-title = Destroy Database
librarian-destroy-text = Destroy { $name } and every libject in it? This cannot be undone.
librarian-destroy = Destroy
librarian-destroyed = Destroyed { $name }

## Create Database

librarian-create-title = Create Database
librarian-row-name = Name
librarian-create-button = Create
# $name is the new database's name.
librarian-created = Created database { $name }
