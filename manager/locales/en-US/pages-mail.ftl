## The Mail Service page (src/ui/pages/mail.rs): mailboxes and the
## messages in one.

mail-title = Mail Service
# Beside the title: how many messages are unread; $shown is $count formatted.
mail-unread = { $count ->
    [one] { $shown } unread
   *[other] { $shown } unread
}
mail-add-mailbox-button = Add Mailbox…
mail-mailboxes-title = Mailboxes
mail-filter-mailboxes = Filter mailboxes
mail-no-mailboxes = No mailboxes yet. Use Add Mailbox, or give a user one when you add them.
mail-mailbox-header = Mailbox
mail-messages-header = Messages
mail-unread-header = Unread
mail-choose-mailbox = Choose a mailbox.
mail-delete-mailbox-button = Delete Mailbox
mail-delete-mailbox-title = Delete Mailbox
# $name is the mailbox's (its user's) name.
mail-delete-mailbox-text = Delete the mailbox of { $name } and every message in it? This cannot be undone.
mail-delete-button = Delete
mail-deleted-mailbox = Deleted the mailbox of { $name }
# The message's number in the mailbox.
mail-number-header = #
mail-from-header = From
mail-posted-header = Posted
mail-size-header = Size
mail-status-header = Status
mail-status-read = Read
mail-status-new = New
mail-add-mailbox-title = Add Mailbox
mail-user-label = User
mail-add-button = Add
mail-added-mailbox = Added a mailbox for { $name }
# Fills "Your token can't see …", "This server's Drongo is too old to show …" and "No … reported yet."
mail-unavailable-mailboxes = mailboxes
# Fills "Your token can't see …", "This server's Drongo is too old to show …" and "No … reported yet."
mail-unavailable-messages = messages
