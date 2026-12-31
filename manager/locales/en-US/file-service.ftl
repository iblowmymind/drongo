### The File Service page: volumes, drawers and access

file-service-add-volume = Add Volume…
file-service-tab-volumes = Volumes
file-service-tab-access = Access
file-service-tab-browse = File Manager
file-service-tab-backup = Backup & Restore
# In the status bar: $count volumes, $offline of them not online.
file-service-status = { $count ->
    [one] { $count } volume
   *[other] { $count } volumes
}{ $offline ->
    [0] {""}
   *[other] , { $offline } offline
}

## The volumes at the left: every one, or those not online

file-service-filter-volumes = Filter volumes
file-service-volumes-all = All
file-service-volumes-offline = Offline

## The menu of a volume. Its three states are Xerox's: Online Volume and
## Offline Volume in the Executive go between online and open, Open Volume
## and Close Volume between open and closed.

file-service-menu-open = Open (offline)
file-service-menu-closed = Closed (offline)
file-service-aliases = Aliases…
# Why Aliases is off for a volume that was never online.
file-service-aliases-unregistered = Bring the volume online first

## A volume's drawers

file-service-drawer-count = { $count ->
    [one] { $count } drawer
   *[other] { $count } drawers
}
file-service-filter-drawers = Filter drawers
file-service-add-drawer = Add Drawer…
file-service-properties = Properties…
file-service-col-drawer = Drawer
file-service-col-owner = Owner
# How many names the drawer's access list has.
file-service-col-entries = Entries
# What everyone on the network may do with the drawer.
file-service-col-everyone = Everyone

## Access lists. A name is shown in its three parts.

file-service-col-name = Name
file-service-col-domain = Domain
file-service-col-organization = Organization
file-service-col-volume = Volume
file-service-open-in-manager = Open in File Manager
file-service-add-entry = Add Access Entry…
file-service-remove-entry = Remove Access Entry

## The menu of a drawer

file-service-menu-rename = Rename
file-service-menu-delete = Delete
file-service-access-who = User or group
file-service-access-everyone = Everyone
file-service-access-any-right = Any right
file-service-access-all-volumes = All volumes
# $member is a user or group taken off the drawer's access list.
file-service-access-removed = Removed { $member } from { $drawer }
# $rights lists what the member may do, as "read, write".
file-service-gave-access = Gave { $member } { $rights } on { $drawer }

## Dialogs

file-service-row-name = Name
file-service-row-description = Description
file-service-row-state = State
file-service-row-page-limit = Page limit
# A drawer's page limit when it has none.
file-service-limit-none = None
file-service-row-pages = Used
# $size is the space the pages take, as "1.2 MB".
file-service-pages-used = { $pages } pages, { $size }
file-service-row-member = Name
file-service-member-hint = a user or group, or *:domain:org
file-service-row-rights = Rights
file-service-add-button = Add
file-service-save-button = Save
file-service-delete-button = Delete
file-service-add-volume-title = Add Volume
file-service-created-volume = Created volume { $name }
file-service-described-volume = Changed the description of { $name }
# $state is the new state (Online, Open, Closed).
file-service-set-volume-state = Set { $name } { $state }
file-service-delete-volume = Delete Volume…
file-service-delete-volume-online = Close the volume before deleting it
file-service-delete-volume-title = Delete Volume
# $count is how many drawers the volume has.
file-service-delete-volume-text = { $count ->
    [one] Delete the volume { $name } with its { $count } drawer and every file in it? This cannot be undone.
   *[other] Delete the volume { $name } with its { $count } drawers and every file in them? This cannot be undone.
}
file-service-deleted-volume = Deleted volume { $name }
# Asked before a volume in use goes offline. $users are the names of those
# connected, as "Ann Ames, Bob Bell".
file-service-disconnect-title = Take Volume Offline
file-service-disconnect-text = { $name } is in use by { $users }. Taking it offline disconnects them.
file-service-disconnect-unknown = Taking { $name } offline disconnects anyone who is using it.
file-service-disconnect-button = Disconnect
# Ends a list of names: how many are not in it.
file-service-more-users = { $count } more
file-service-add-drawer-title = Add Drawer
file-service-added-drawer = Added drawer { $name }
file-service-changed-drawer = Changed drawer { $drawer }
file-service-delete-drawer = Delete Drawer…
file-service-delete-drawer-title = Delete Drawer
file-service-delete-drawer-text = Delete the drawer { $name } on { $volume } and every file in it? This cannot be undone.
file-service-deleted-drawer = Deleted drawer { $name }
file-service-add-entry-title = Add Access Entry
# $name is the drawer's old name, $to its new one.
file-service-renamed-drawer = Renamed drawer { $name } to { $to }

## A volume's state

file-service-volume-online = Online
file-service-volume-open = Open
file-service-volume-closed = Closed

## Rights

file-service-right-read = Read
file-service-right-write = Write
file-service-right-owner = Owner
file-service-right-add = Add
file-service-right-remove = Remove
file-service-rights-all = All
file-service-rights-none = None
