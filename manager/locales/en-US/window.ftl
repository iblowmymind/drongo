### The window around the pages: the top bar, the sidebar, the status bar, Add Server

## The top bar

window-title = Drongo Manager
window-search = Search…
window-alarm-count = { $count ->
    [one] { $count } alarm
   *[other] { $count } alarms
}
window-nothing-matches = Nothing matches.
# Go To palette entries. $server is the server's name; $page a page's name.
window-find-page = { $page } · { $server }
# $name is the printer's name.
window-find-printer = Printer { $name } · { $server }
# $name is the volume's name.
window-find-volume = Volume { $name } · { $server }
window-find-mailbox = Mailbox { $name } · { $server }
window-find-port = Port { $name } · { $server }
# $name is the service's name, as the server gives it.
window-find-service = { $name } · { $server }

## The sidebar

window-sidebar-servers = Servers
window-filter = Filter
window-no-servers = No servers
window-edit-server = Edit Server…
window-remove-server = Remove Server…

## The status bar

window-servers-online = { $total ->
    [one] { $online } of { $total } server online
   *[other] { $online } of { $total } servers online
}
# When the servers last answered, "21:11:59".
window-updated-at = Updated { $time }

## Before a server's pages show

# A server page before the first poll has answered.
window-connecting = Connecting…
window-not-set-up = This server is not set up

## Add Server and Edit Server

window-add-server-title = Add Server
window-edit-server-title = Edit Server
window-server-name = Name
window-server-address = Address
window-add = Add
window-save = Save
window-bad-address = The address is host:port, such as localhost:3335.
window-server-name-taken = A server is already called { $server }.

## Remove Server

window-remove-server-title = Remove Server
window-remove-server-text = Remove { $server } from the Manager?
window-remove-server-button = Remove
window-removed-server = Removed { $server }

## About Drongo Manager

window-about-title = About Drongo Manager
window-about-version = Drongo Manager { $version }

## Notices in the corner

# A change made on a server, as a note in the corner. $change says what it did ("Started Mail Service").
window-change-done = { $server }: { $change }
window-change-failed = { $server }: { $change } failed. { $error }
# A new server was set up. $name is its Clearinghouse name, $network its network number.
window-set-up = { $server } is set up as { $name } on network { $network }.
window-settings-unreadable = The saved servers could not be read: { $error }
window-settings-no-home = Settings cannot be saved: there is no home folder.
window-settings-not-saved = Settings could not be saved: { $error }
window-no-window = cannot open a window ({ $error })
