## The Interactive Terminal Service page (src/ui/pages/terminal.rs).

its-title = Interactive Terminal Service
its-rename = Rename…

## The figures across the top.
# $on users are logged on of the $max it takes.
its-users-of = { $on } of { $max }
# No page count was set, so each user has the most the service allows.
its-pages-most = 10,000

## The service.
its-row-name = Name
its-row-description = Description
# Where terminals call (the profile's ITS Address).
its-row-address = Terminal Address

## Its resources.
its-row-users = Users Allowed
its-row-pages = File Pages per User
# $users is how many users may be on at once.
its-saved-resources = The Interactive Terminal Service now takes { $users } users

## The sessions on it.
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

its-logged-on = Logged On
its-status = { $count ->
    [one] { $count } session
   *[other] { $count } sessions
}
its-col-time-on = Time On
its-settings = Settings
