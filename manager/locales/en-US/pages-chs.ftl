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
# A property with no well-known name; $number is its number.
chs-property-unknown = Property { $number }
# In the property menu: $name is the property's name, $number its number.
chs-property-choice = { $name } ({ $number })

## The menu that narrows the object list to one kind.

chs-filter-all-objects = All objects
chs-filter-users = Users
chs-filter-user-groups = User groups
chs-filter-workstations = Workstations
chs-filter-file-services = File services
chs-filter-print-services = Print services
chs-filter-mail-services = Mail services
chs-filter-rs232c-ports = RS-232-C ports
chs-filter-clearinghouse-services = Clearinghouse services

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
chs-changed-home = Changed the home File Service of { $name }
# $property is the property's name.
chs-set-property-done = Set { $property } of { $name }

## The page.

chs-title = Clearinghouse
chs-add-object-button = Add Object…
chs-domains-title = Domains
chs-add-domain-button = Add…
chs-delete-domain-button = Delete…
chs-delete-domain-title = Delete Domain
chs-delete-domain-text = Delete the domain { $domain } and every object in it, users included? This cannot be undone.
chs-delete-button = Delete
chs-filter-names = Filter names
chs-name-header = Name
# Under the object list: how many names are shown of how many there are.
chs-list-count = { $shown } of { $total }

## The inspector.

chs-choose-object = Choose an object to see it.
chs-full-name-label = Full name
chs-kind-label = Kind
chs-description-label = Description
chs-description-none = None
chs-change-button = Change…
chs-set-button = Set…
chs-home-label = Home File Service
chs-home-none = None
chs-password-label = Password
# The object has a password.
chs-password-is-set = Set
chs-password-none = None
chs-aliases-title = Aliases
chs-no-aliases = No aliases
chs-add-alias-button = Add Alias…
chs-members-title = Members
chs-no-members = No members
chs-add-member-button = Add Member…
chs-member-of-title = Member of
chs-no-groups = No groups
chs-add-to-group-button = Add to Group…
chs-remove-button = Remove
chs-all-properties = All properties
chs-delete-object-button = Delete Object
chs-delete-object-title = Delete Object
chs-delete-object-text = Delete { $name } and everything it holds? Its aliases are deleted too. This cannot be undone.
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
chs-first-names-label = First and middle names
chs-last-name-label = Last name
chs-again-label = Again
# Placeholder for a home File Service left blank.
chs-home-hint = none
chs-aliases-label = Aliases
chs-aliases-hint = separated by commas
chs-name-label = Name
chs-alias-for-label = Alias for
chs-object-name-hint = an object's name
chs-new-alias-label = New alias
chs-group-label = Group
chs-group-name-hint = a group's name
chs-member-label = Member
# "*:domain:organization" stands for everyone in a domain.
chs-member-hint = a name, or *:domain:organization
chs-domain-label = Domain
chs-organization-label = Organization
# Under Add Object: the full name the object will have.
chs-full-name-preview = Full name: { $name }
chs-add-button = Add
chs-set-password-title = Set Password
chs-set-confirm = Set
chs-change-description-title = Change Description
chs-change-confirm = Change
chs-change-home-title = Change Home File Service
chs-add-alias-title = Add Alias
chs-alias-label = Alias
chs-add-to-group-title = Add to Group
chs-set-property-title = Set Property
chs-property-label = Property
chs-text-label = Text
chs-add-member-title = Add Member
