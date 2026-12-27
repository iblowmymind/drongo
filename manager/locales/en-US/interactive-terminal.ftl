### The Interactive Terminal page

## The page

interactive-terminal-title = Interactive Terminal Service
interactive-terminal-rename = Rename…
interactive-terminal-status = { $count ->
    [one] { $count } session
   *[other] { $count } sessions
}

## The sessions

interactive-terminal-col-session = Session
interactive-terminal-col-user = User
interactive-terminal-col-since = Since
interactive-terminal-col-time-on = Time On
interactive-terminal-col-state = State
interactive-terminal-state-on = Logged on
interactive-terminal-state-logging-on = Logging on
interactive-terminal-state-ending = Ending

## Settings

interactive-terminal-settings = Settings
interactive-terminal-logged-on = Logged On
# $on users are logged on of the $max it takes.
interactive-terminal-users-of = { $on } of { $max }
interactive-terminal-row-name = Name
interactive-terminal-row-description = Description
interactive-terminal-row-users = Users Allowed
interactive-terminal-row-pages = File Pages per User
# No page count was set, so a user's files may be of any size.
interactive-terminal-pages-most = No Limit
# $users is how many users may be on at once.
interactive-terminal-saved-resources = Set the Interactive Terminal Service to { $users } users

## Addresses

# Where terminals call, by Telnet.
interactive-terminal-addresses = Terminal Addresses
interactive-terminal-moved = Changed the Interactive Terminal Service's addresses

## Rename

interactive-terminal-rename-title = Rename the Interactive Terminal Service
interactive-terminal-rename-button = Rename
# $name is the new name.
interactive-terminal-renamed = Renamed the Interactive Terminal Service { $name }
