## The File Service page (src/ui/pages/files.rs).

files-title = File Service
files-add-volume = Add Volume…
files-tab-volumes = Volumes
files-tab-access = Access
files-tab-browse = File Manager
files-tab-backup = Backup & Restore
# In the status bar: $count volumes, $offline of them not online.
files-status = { $count ->
    [one] { $count } volume
   *[other] { $count } volumes
}{ $offline ->
    [0] {""}
   *[other] , { $offline } offline
}

## The volumes at the left: every one, or those not online.
files-filter-volumes = Name or description
files-volumes-all = All
files-volumes-offline = Offline

## A volume's drawers.
files-drawer-count = { $count ->
    [one] { $count } drawer
   *[other] { $count } drawers
}
files-filter-drawers = Filter drawers
files-add-drawer = Add Drawer…
files-properties = Properties…
files-col-drawer = Drawer
files-col-owner = Owner
# How many names the drawer's access list has.
files-col-entries = Entries
# What everyone on the network may do with the drawer.
files-col-everyone = Everyone

## Access lists. A name is shown in its three parts.
files-col-name = Name
files-col-domain = Domain
files-col-organization = Organization
files-col-volume = Volume
files-open-in-manager = Open in File Manager
files-add-entry = Add Entry…
files-remove-entry = Remove Entry
files-access-who = User or group
files-access-everyone = Everyone
files-access-any-right = Any right
files-access-all-volumes = All volumes
# $member is a user or group taken off the drawer's access list.
files-access-removed = Removed { $member } from { $drawer }
# $rights lists what the member may do, as "read, write".
files-gave-access = Gave { $member } { $rights } on { $drawer }

## Dialogs.
files-row-name = Name
files-row-description = Description
files-row-state = State
files-row-page-limit = Page limit
# A drawer's page limit when it has none.
files-limit-none = None
files-row-pages = Used
# $size is the space the pages take, as "1.2 MB".
files-pages-used = { $pages } pages, { $size }
files-row-member = Name
files-member-hint = a user or group, or *:domain:org
files-row-rights = Rights
files-add-button = Add
files-create-button = Create
files-save-button = Save
files-delete-button = Delete
files-new-volume-title = New Volume
files-created-volume = Created volume { $name }
files-described-volume = Changed the description of { $name }
# $state is the new state (Online, Open, Closed).
files-set-volume-state = Set { $name } { $state }
files-delete-volume = Delete Volume…
files-delete-volume-online = Close the volume before deleting it
files-delete-volume-title = Delete Volume
# $count is how many drawers the volume has.
files-delete-volume-text = { $count ->
    [one] Delete the volume { $name } with its { $count } drawer and every file in it? This cannot be undone.
   *[other] Delete the volume { $name } with its { $count } drawers and every file in them? This cannot be undone.
}
files-deleted-volume = Deleted volume { $name }
files-add-drawer-title = Add Drawer
files-added-drawer = Added drawer { $name }
files-changed-drawer = Changed drawer { $drawer }
files-delete-drawer = Delete Drawer…
files-delete-drawer-title = Delete Drawer
files-delete-drawer-text = Delete the drawer { $name } on { $volume } and every file in it? This cannot be undone.
files-deleted-drawer = Deleted drawer { $name }
files-add-entry-title = Add Entry
