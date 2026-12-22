## The Clearinghouse page (src/ui/pages/chs.rs): domains, the objects in
## each, and an inspector for one object.

## Well-known Clearinghouse property numbers, by name.

chs-property-members = Members
chs-property-address-list = Address List
chs-property-authentication-keys = Authentication Keys
chs-property-authentication-level = Authentication Level
chs-property-mailboxes = Mailboxes
chs-property-file-service = File Service
chs-property-print-service = Print Service
chs-property-internetwork-routing-service = Internetwork Routing Service
chs-property-user = User
chs-property-mail-service = Mail Service
chs-property-workstation = Workstation
chs-property-external-communication-service = External Communication Service
chs-property-rs232c-port = RS-232-C Port
chs-property-interactive-terminal-service = Interactive Terminal Service
chs-property-gateway-service = Gateway Service
chs-property-ibm-3270-host = IBM 3270 Host
chs-property-mail-gateway = Mail Gateway
chs-property-authentication-service = Authentication Service
chs-property-remote-batch-service = Remote Batch Service
chs-property-network = Network
chs-property-communications-interface-unit = Communications Interface Unit
chs-property-clearinghouse-service = Clearinghouse Service
chs-property-user-group = User Group
chs-property-boot-service = Boot Service
chs-property-user-data = User Data
chs-property-rs232c-data = RS-232-C Data
chs-property-user-password = User Password
chs-property-associated-workstation = Associated Workstation
chs-property-workarounds = Workarounds
# A property with no well-known name; $number is its number.
chs-property-unknown = Property { $number }
# In the property menu: $name is the property's name, $number its number.
chs-property-choice = { $name } ({ $number })

## The tabs of the list: every object, or those of one kind.

chs-kinds-all = All
chs-kinds-users = Users
chs-kinds-groups = Groups
chs-kinds-workstations = Workstations
chs-kinds-servers = Servers
chs-kinds-clearinghouse-services = Clearinghouse Services
chs-kinds-file-services = File Services
chs-kinds-print-services = Print Services
chs-kinds-mail-services = Mail Services
chs-kinds-ports = RS-232-C Ports
chs-kinds-other = Other
# The menu of kinds without a tab, and a line in it.
chs-kinds-more = More
chs-kinds-more-item = { $kind }  { $count }

## The kinds of object Add Object can add.

chs-kind-user = User
chs-kind-group = Group
chs-kind-workstation = Workstation
chs-kind-alias = Alias
chs-kind-member = Member of a group
chs-kind-domain = Domain
# Also shown as an object's kind when the server names none.
chs-kind-other = Other object

## Why Add Object can't add yet.

chs-error-user-name = Type the user's name.
chs-error-name-too-long = First, middle and last names together must be 40 characters or fewer.
chs-error-password = Type a password.
chs-error-passwords-differ = The passwords differ.
chs-error-name = Type a name.
chs-error-no-domain = Choose a domain.
chs-error-alias = Type the name and its new alias.
chs-error-member = Type the group and its new member.
chs-error-domain = Type a domain and its organization.

## What a change says when it is done (in toasts and Activity). $name,
## $alias, $member, $group and $domain are full Clearinghouse names
## (name:domain:organization, or domain:organization for a domain).

chs-added-user = Added user { $name }
chs-added-group = Added group { $name }
chs-added-workstation = Added workstation { $name }
chs-added-alias = Added alias { $alias }
chs-added-member = Added { $member } to { $group }
chs-added-domain = Added domain { $domain }
chs-created = Created { $name }
chs-added-mailbox = Added a mailbox for { $name }
chs-deleted-domain = Deleted domain { $domain }
chs-deleted-alias = Deleted alias { $alias }
chs-removed-member = Removed { $member } from { $group }
chs-deleted-object = Deleted { $name }
# $property is the property's name.
chs-deleted-property = Deleted { $property } from { $name }
chs-set-password-done = Set the password of { $name }
chs-changed-description = Changed the description of { $name }
chs-changed-workstation = Changed workstation { $name }
chs-changed-home = Changed the home File Service of { $name }
# $property is the property's name.
chs-set-property-done = Set { $property } of { $name }

## The page.

chs-title = Clearinghouse
chs-add-object-button = Add Object…
chs-add-domain-button = Add Domain…
chs-delete-domain-button = Delete Domain…
chs-delete-domain-title = Delete Domain
chs-delete-domain-text = Delete the domain { $domain } and every object in it, users included? This cannot be undone.
chs-delete-button = Delete
# In the status bar: how many objects the server holds.
chs-status = { $count } objects

## The organizations and domains at the left.

chs-filter-domains = Filter domains
chs-all-organizations = All organizations
chs-saved-searches = Saved Searches

## The search and what it found.

chs-search-hint = Name or description
# Between the search field and where it looks: a domain, an organization
# or all domains.
chs-search-in = in
chs-all-domains = All domains
chs-save-search = Save Search…
chs-save-search-title = Save Search
chs-column-name = Name
chs-column-domain = Domain
chs-column-organization = Organization
# How many drawers' access lists name the object itself.
chs-column-access = Direct Access
# How many drawers the object owns.
chs-column-owner = Owner Of
chs-selected = { $count } selected
chs-add-to-group-button = Add to Group…
chs-set-home-button = Set Home File Service…
chs-set-home-title = Set Home File Service
chs-copy-csv = Copy as CSV
chs-delete-object-title = Delete Object
chs-delete-object-text = Delete { $name } and everything it holds? Its aliases are deleted too. This cannot be undone.
chs-delete-objects-text = Delete { $count } objects and everything they hold? Their aliases are deleted too. This cannot be undone.
chs-deleted-objects = Deleted { $count } objects

## The chosen object.

chs-type-label = Type
chs-description-label = Description
chs-change-button = Change…
chs-set-button = Set…
chs-home-label = Home File Service
chs-processor-label = Processor Number
chs-workarounds-label = Workarounds
chs-workaround-hide-clearinghouse = This machine's searches for a Clearinghouse are not answered. For Tajo 11 on a Dolphin.
chs-workaround-fix-color-canvas = Color canvases this machine prints have each two neighboring pixels exchanged. For GlobalView for Windows.
chs-password-label = Password
chs-aliases-title = Aliases
chs-members-title = Members
chs-no-members = No members
chs-add-member-button = Add Member…
chs-member-of-title = Member Of
chs-remove-button = Remove
chs-filter = Filter
# The tab of the file drawers it can use: the drawer, its volume, what
# it may do there, and the names on the access list that let it.
chs-access-title = Drawer Access
chs-column-drawer = Drawer
chs-column-volume = Volume
chs-column-rights = Rights
chs-column-through = Through
chs-access-administrator = Domain administrator: every drawer
chs-properties-title = Properties
# Beside a property's name: its number and that it holds one item.
chs-property-item = { $number } · item
# Beside a property's name: its number and that it holds a group of names.
chs-property-group = { $number } · group
chs-delete-property-title = Delete Property
# $property is the property's name, $name the object's.
chs-delete-property-text = Delete { $property } from { $name }?
chs-edit-button = Edit…
# In place of a password or key the server holds.
chs-hidden = (hidden)
# An item that isn't text: $count words, the first twelve as hex in $words.
chs-property-words = { $count } words: { $words }
chs-add-property-button = Add Property…

## Add Object and the other dialogs.

chs-add-object-title = Add Object
chs-kind-label = Kind
chs-first-names-label = First and middle names
chs-last-name-label = Last name
chs-again-label = Again
chs-aliases-label = Aliases
chs-aliases-hint = separated by commas
chs-name-label = Name
chs-alias-for-label = Alias for
chs-new-alias-label = New alias
chs-group-label = Group
chs-member-label = Member
chs-domain-label = Domain
chs-organization-label = Organization
# Under Add Object: the full name the object will have.
chs-full-name-preview = Full name: { $name }
chs-add-button = Add
chs-set-password-title = Set Password
chs-set-confirm = Set
chs-add-to-group-title = Add to Group
chs-set-property-title = Set Property
chs-property-label = Property
chs-text-label = Text
chs-add-member-title = Add Member
