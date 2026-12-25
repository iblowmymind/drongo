### The Mail Service page

## The mailboxes

mail-add-mailbox-button = Add Mailbox…
mail-filter-mailboxes = Name
mail-all-mailboxes = All mailboxes
mail-with-new = With new mail
mail-empty = Empty
mail-copy-csv = Copy as CSV
mail-mailbox-header = Mailbox
mail-domain-header = Domain
mail-organization-header = Organization
mail-new-header = New
mail-messages-header = Messages
mail-status-mailboxes = { $count ->
    [one] { $shown } mailbox
   *[other] { $shown } mailboxes
}
mail-status-new = { $count ->
    [one] { $shown } new message
   *[other] { $shown } new messages
}

## The messages of a mailbox

# The message's number in the mailbox.
mail-number-header = #
mail-from-header = From
mail-posted-header = Posted
mail-size-header = Size
mail-status-header = Status
mail-status-read = Read
mail-is-new = New

## Add Mailbox and Delete Mailbox

mail-add-mailbox-title = Add Mailbox
mail-user-label = User
mail-add-button = Add
mail-added-mailbox = Added a mailbox for { $name }
mail-delete-mailbox-button = Delete Mailbox…
mail-delete-mailbox-title = Delete Mailbox
# $name is the mailbox's (its user's) name.
mail-delete-mailbox-text = Delete the mailbox of { $name } and every message in it? This cannot be undone.
mail-delete-button = Delete
mail-deleted-mailbox = Deleted the mailbox of { $name }
