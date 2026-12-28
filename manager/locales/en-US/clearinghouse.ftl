### The Clearinghouse page, but for its list of objects (clearinghouse-list.ftl)

## Well-known Clearinghouse property numbers, by name

clearinghouse-property-members = Members
clearinghouse-property-address-list = Address List
clearinghouse-property-authentication-keys = Authentication Keys
clearinghouse-property-authentication-level = Authentication Level
clearinghouse-property-mailboxes = Mailboxes
clearinghouse-property-file-service = File Service
clearinghouse-property-print-service = Print Service
clearinghouse-property-internetwork-routing-service = Internetwork Routing Service
clearinghouse-property-user = User
clearinghouse-property-mail-service = Mail Service
clearinghouse-property-workstation = Workstation
clearinghouse-property-external-communication-service = External Communication Service
clearinghouse-property-rs232c-port = RS-232-C Port
clearinghouse-property-interactive-terminal-service = Interactive Terminal Service
clearinghouse-property-gateway-service = Gateway Service
clearinghouse-property-ibm-3270-host = IBM 3270 Host
clearinghouse-property-siemens-9750-host = Siemens 9750 Host
clearinghouse-property-fujitsu-6650-host = Fujitsu 6650 Host
clearinghouse-property-hitachi-560-host = Hitachi 560 Host
clearinghouse-property-nec-6300-host = NEC 6300 Host
clearinghouse-property-univac-50-host = Univac 50 Host
clearinghouse-property-tcp-ip-service = TCP-IP Service
clearinghouse-property-emulated-host-data = Emulated Host Data
clearinghouse-property-ibm-3270-host-data = IBM 3270 Host Data
clearinghouse-property-siemens-9750-host-data = Siemens 9750 Host Data
clearinghouse-property-ibm-3270-host-port = IBM 3270 Host Port
clearinghouse-property-mail-gateway = Mail Gateway
clearinghouse-property-authentication-service = Authentication Service
clearinghouse-property-remote-batch-service = Remote Batch Service
clearinghouse-property-network = Network
clearinghouse-property-communications-interface-unit = Communications Interface Unit
clearinghouse-property-clearinghouse-service = Clearinghouse Service
clearinghouse-property-user-group = User Group
clearinghouse-property-boot-service = Boot Service
clearinghouse-property-user-data = User Data
clearinghouse-property-rs232c-data = RS-232-C Data
clearinghouse-property-user-password = User Password
clearinghouse-property-associated-workstation = Associated Workstation
clearinghouse-property-workarounds = Workarounds
clearinghouse-property-clock-offset = Clock Offset
# A property with no well-known name; $number is its number.
clearinghouse-property-unknown = Property { $number }
# In the property menu: $name is the property's name, $number its number.
clearinghouse-property-choice = { $name } ({ $number })

## The kinds of object Add Object can add

clearinghouse-kind-user = User
clearinghouse-kind-group = Group
clearinghouse-kind-workstation = Workstation
clearinghouse-kind-alias = Alias
clearinghouse-kind-member = Member of a group
clearinghouse-kind-domain = Domain
# Also shown as an object's kind when the server names none.
clearinghouse-kind-other = Other object

## Why Add Object can't add yet

clearinghouse-error-name-too-long = First, middle and last names together must be 40 characters or fewer.
clearinghouse-error-passwords-differ = The passwords differ.
clearinghouse-error-processor = That is not a processor number.

## What a change says when it is done (in toasts and Activity). $name, $alias, $member, $group and $domain are full Clearinghouse names (name:domain:organization, or domain:organization for a domain).

clearinghouse-added-user = Added user { $name }
clearinghouse-added-group = Added group { $name }
clearinghouse-added-workstation = Added workstation { $name }
clearinghouse-added-alias = Added alias { $alias }
clearinghouse-added-member = Added { $member } to { $group }
clearinghouse-added-domain = Added domain { $domain }
clearinghouse-created = Created { $name }
clearinghouse-added-mailbox = Added a mailbox for { $name }
clearinghouse-deleted-domain = Deleted domain { $domain }
clearinghouse-deleted-alias = Deleted alias { $alias }
clearinghouse-removed-member = Removed { $member } from { $group }
clearinghouse-deleted-object = Deleted { $name }
# $property is the property's name.
clearinghouse-deleted-property = Deleted { $property } from { $name }
clearinghouse-set-password-done = Set the password of { $name }
clearinghouse-changed-description = Changed the description of { $name }
clearinghouse-changed-workstation = Changed workstation { $name }
clearinghouse-changed-home = Changed the home File Service of { $name }
# $property is the property's name.
clearinghouse-set-property-done = Set { $property } of { $name }

## The page

clearinghouse-add-object-button = Add Object…
clearinghouse-delete-domain-button = Delete Domain…
clearinghouse-delete-domain-title = Delete Domain
clearinghouse-delete-domain-text = Delete the domain { $domain } and every object in it, users included? This cannot be undone.
# When other servers keep a copy too.
clearinghouse-delete-copy-text = Delete this server's copy of the domain { $domain }? The other servers that have it keep it.
# $servers is the servers that keep the domain, with commas.
clearinghouse-served-by = Served by { $servers }
clearinghouse-server-down = { $server } (down)
clearinghouse-join-network-button = Join Network…
clearinghouse-join-network-title = Join Network
clearinghouse-join-network-confirm = Join
clearinghouse-join-administrator-label = Network Administrator
clearinghouse-joined-network = Joined the network
clearinghouse-delete-button = Delete
# In the status bar: how many objects the server holds.
clearinghouse-status = { $count } objects

## The organizations and domains at the left

clearinghouse-saved-searches = Saved Searches

## The search and what it found

clearinghouse-save-search = Save Search…
clearinghouse-save-search-title = Save Search
clearinghouse-selected = { $count } selected
clearinghouse-add-to-group-button = Add to Group…
clearinghouse-set-home-button = Set Home File Service…
clearinghouse-set-home-title = Set Home File Service
clearinghouse-copy-csv = Copy as CSV
clearinghouse-delete-object-title = Delete Object
clearinghouse-delete-object-text = Delete { $name } and everything it holds? Its aliases are deleted too. This cannot be undone.
clearinghouse-delete-objects-text = Delete { $count } objects and everything they hold? Their aliases are deleted too. This cannot be undone.
clearinghouse-deleted-objects = Deleted { $count } objects

## The chosen object

clearinghouse-type-label = Type
clearinghouse-description-label = Description
clearinghouse-change-button = Change…
clearinghouse-set-button = Set…
clearinghouse-home-label = Home File Service
clearinghouse-processor-label = Processor Number
clearinghouse-workarounds-label = Workarounds
clearinghouse-workaround-hide-clearinghouse = For Tajo 11 on a Dolphin
clearinghouse-workaround-fix-color-canvas = For GlobalView for Windows
clearinghouse-workaround-clock-offset = For software that needs an earlier date, applied on top of the server's own Clock Offset
# The boxes of a workstation's clock offset, each a signed number.
clearinghouse-clock-years = Years
clearinghouse-clock-months = Months
clearinghouse-clock-days = Days
clearinghouse-clock-hours = Hours
clearinghouse-clock-minutes = Minutes
clearinghouse-clock-seconds = Seconds
clearinghouse-password-label = Password
# $name is the object they are of.
clearinghouse-aliases-title = Aliases of { $name }
# Under a volume's aliases. "Installation Server" is the name workstations look for: never translate it.
clearinghouse-aliases-installation-hint = To use an Installation Drawer from a volume, give it the alias "Installation Server".
clearinghouse-members-title = Members
clearinghouse-no-members = No members
clearinghouse-add-member-button = Add Member…
clearinghouse-member-of-title = Member Of
clearinghouse-remove-button = Remove
clearinghouse-filter = Filter
# The tab of the file drawers it can use: the drawer, its volume, what
# it may do there, and the names on the access list that let it.
clearinghouse-access-title = Drawer Access
clearinghouse-column-drawer = Drawer
clearinghouse-column-volume = Volume
clearinghouse-column-rights = Rights
clearinghouse-column-through = Through
clearinghouse-access-administrator = Domain administrator: every drawer
clearinghouse-properties-title = Properties
# Beside a property's name: its number and that it holds one item.
clearinghouse-property-item = { $number } · item
# Beside a property's name: its number and that it holds a group of names.
clearinghouse-property-group = { $number } · group
clearinghouse-delete-property-title = Delete Property
# $property is the property's name, $name the object's.
clearinghouse-delete-property-text = Delete { $property } from { $name }?
clearinghouse-edit-button = Edit…
# In place of a password or key the server holds.
clearinghouse-hidden = (hidden)
# An item that isn't text: $count words, the first twelve as hex in $words.
clearinghouse-property-words = { $count } words: { $words }
clearinghouse-add-property-button = Add Property…

## Add Object and the other dialogs

clearinghouse-add-object-title = Add Object
clearinghouse-kind-label = Kind
clearinghouse-first-names-label = First and middle names
clearinghouse-last-name-label = Last name
clearinghouse-again-label = Repeat password
clearinghouse-aliases-label = Aliases
clearinghouse-aliases-hint = separated by commas
clearinghouse-name-label = Name
clearinghouse-alias-for-label = Alias for
clearinghouse-new-alias-label = New alias
clearinghouse-group-label = Group
clearinghouse-member-label = Member
clearinghouse-domain-label = Domain
clearinghouse-organization-label = Organization
clearinghouse-add-button = Add
clearinghouse-set-password-title = Set Password
clearinghouse-set-confirm = Set
clearinghouse-add-to-group-title = Add to Group
clearinghouse-set-property-title = Set Property
clearinghouse-property-label = Property
clearinghouse-text-label = Text
clearinghouse-add-member-title = Add Member
