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

## Internet mail: the accounts users linked

mail-tab-mailboxes = Mailboxes
mail-tab-internet = Internet Mail
mail-internet-allow = Internet mail
mail-internet-turned-on = Turned internet mail on
mail-internet-turned-off = Turned internet mail off
mail-internet-link-button = Link Account…
mail-internet-link-title = Link Internet Account
mail-internet-link = Link
# $address is the email address.
mail-internet-linked = Linked { $address }
mail-internet-unlink-button = Unlink…
mail-internet-unlink-title = Unlink Internet Account
# $name is the mailbox's (its user's) name.
mail-internet-unlink-text = Unlink { $address } from the mailbox of { $name }?
mail-internet-unlink = Unlink
mail-internet-unlinked = Unlinked { $address }
mail-internet-address-header = Address
mail-internet-read-header = Incoming Server
mail-internet-send-header = Outgoing Server
# When the account was last looked at.
mail-internet-checked-header = Checked
# The account works.
mail-internet-fine = OK
mail-internet-address-label = Email address
mail-internet-login-label = Account name
mail-internet-password-label = Password
mail-internet-read-label = Incoming server (IMAP)
mail-internet-send-label = Outgoing server (SMTP)
mail-internet-days-label = Days of earlier mail
mail-internet-status = { $count ->
    [one] { $count } linked account
   *[other] { $count } linked accounts
}
mail-internet-waiting = { $count } waiting to be sent
