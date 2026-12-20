## The Interactive Terminal Service page (src/ui/pages/terminal.rs).

its-title = Interactive Terminal
# The page's note: how many users are logged on.
its-header-on = { $count ->
    [one] { $count } user on
   *[other] { $count } users on
}
its-rename = Rename…
its-start-first = Start the Interactive Terminal Service first.

## The figures across the top.
its-tile-users-on = Users on
# $on users are logged on of the $max it takes.
its-users-of = { $on } of { $max }
its-tile-sessions = Sessions open
its-tile-pages = File pages per user
# No page count was set, so each user has the most the service allows.
its-pages-most = 10,000

## The service.
its-service = Service
its-row-name = Name
its-row-description = Description
# Where terminals call (the profile's ITS Address).
its-row-address = Terminal address

## Its resources.
its-resources = Resources
its-row-users = Users allowed
its-row-pages = File pages per user
its-save = Save
its-revert = Revert
# $users is how many users may be on at once, $pages the file pages each has.
its-saved-resources = The Interactive Terminal Service now takes { $users } users with { $pages } file pages each

## The sessions on it.
its-sessions = Sessions
its-no-sessions = No one is connected.
its-col-session = Session
its-col-user = User
its-col-since = Since
its-col-state = State
its-state-on = Logged on
its-state-logging-on = Logging on
its-state-ending = Ending

## Rename.
its-rename-title = Rename the Interactive Terminal Service
its-rename-button = Rename
# $name is the new name.
its-renamed = The Interactive Terminal Service is now { $name }
