## The File Service page (src/ui/pages/files.rs).

files-title = File Service
# Fills "Your token can't see …", "No … reported yet." (said of volumes).
files-unavailable-volumes = volumes
# The page's note: how many volumes, drawers and pages in all. $shown is
# $pages as shown, as "1.2 K".
files-header-note = { $volumes ->
    [one] { $volumes } volume
   *[other] { $volumes } volumes
}, { $drawers ->
    [one] { $drawers } drawer
   *[other] { $drawers } drawers
}, { $pages ->
    [one] { $shown } page
   *[other] { $shown } pages
}
files-add-drawer = Add Drawer…
files-new-volume = New Volume…
files-no-volumes = No volumes yet
files-no-volumes-hint = Files live in drawers on a volume. Make a volume with New Volume, put it online so users can reach it, then add a drawer for each user or group.
files-tab-drawers = Volumes and Drawers
files-tab-browse = Browse Files

## The list of volumes and a volume's state.
files-volumes = Volumes
# Under a volume's name: $state is its state (Online, Open, Closed).
files-volume-line = { $drawers ->
    [one] { $state } · { $drawers } drawer
   *[other] { $state } · { $drawers } drawers
}
files-volume-state = Volume state
# $state is the new state (Online, Open, Closed).
files-set-volume-state = Set { $name } { $state }
files-delete-volume = Delete Volume…
files-delete-volume-title = Delete Volume
# $count is how many drawers the volume has.
files-delete-volume-text = { $count ->
    [one] Delete the volume { $name } with its { $count } drawer and every file in them? This cannot be undone.
   *[other] Delete the volume { $name } with its { $count } drawers and every file in them? This cannot be undone.
}
files-delete-button = Delete
files-deleted-volume = Deleted volume { $name }

## A volume's drawers.
files-drawers-on = Drawers on { $volume }
files-filter-hint = Filter drawers or owners
files-copy-csv = Copy as CSV
files-col-drawer = Drawer
files-col-owner = Owner
files-col-pages = Pages
files-col-limit = Limit
files-col-used = Used
files-csv-page-limit = Page limit
files-no-drawers = No drawers here yet.
# A drawer's page limit when it has none.
files-limit-none = None
# How full a drawer is; $percent is a whole number.
files-used-percent = { $percent }%
files-no-limit = No limit
files-delete-drawer = Delete Drawer
files-delete-drawer-text = Delete the drawer { $name } on { $volume } and every file in it? This cannot be undone.
files-deleted-drawer = Deleted drawer { $name }
files-properties = Properties…
files-add-access = Add Access…
files-access-list = Access list
files-access-only-owner = Only the owner.
files-access-remove = Remove
# $member is a user or group taken off the drawer's access list.
files-access-removed = Removed { $member } from { $drawer }
files-access-too-old = This server's Drongo is too old to change access here. Use the Executive.
files-browse = Browse Files

## Dialogs.
files-row-name = Name
files-row-volume = Volume
files-row-drawer = Drawer
files-row-owner = Owner
files-row-page-limit = Page limit
files-row-member = Member
files-row-rights = Rights
files-add-button = Add
files-create-button = Create
files-save-button = Save
files-new-volume-title = New Volume
# An example volume name.
files-new-volume-name-hint = Archive
files-created-volume = Created volume { $name }
files-add-drawer-title = Add Drawer
files-owner-hint = a user
files-page-limit-zero = 0 is no limit
files-added-drawer = Added drawer { $name }
files-add-access-title = Add Access
files-member-hint = a user or group, or *:domain:org
# $rights lists what the member may do, as "read, write".
files-gave-access = Gave { $member } { $rights } on { $drawer }
files-change-drawer-title = Change Drawer
files-changed-drawer = Changed drawer { $drawer }
