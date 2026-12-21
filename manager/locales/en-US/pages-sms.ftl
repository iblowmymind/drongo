## The Server Monitor Service page (src/ui/pages/sms.rs).

sms-title = Server Monitor Service
sms-add-server = Add Server…
sms-verify-all = Verify All

## What the server said about the last changes made here.
# $name is the monitored server's name.
sms-added-server = Now monitoring { $name }.
sms-removed-server = No longer monitoring { $name }.

## The figures across the top.

## The list of monitored servers.
sms-servers = Monitored Servers
sms-col-server = Server
sms-col-state = State
sms-col-rate = Rate
sms-col-checked = Checked
sms-col-changes = Ups and Downs

## The selected server.
sms-row-rate = Sampling rate
sms-verify = Verify
sms-change-rate = Change Rate…
sms-remove-server = Remove…

## The users told when the selected server goes up or down.
sms-users = Users Told
sms-col-user = User
sms-add-user = Add User…
sms-remove-user = Remove User
# $user is the user's name, $server the monitored server's.
sms-removed-user = { $user } is no longer told about { $server }
sms-added-user = { $user } is now told about { $server }

## This server's own event recipients (Event Site Registration).
sms-recipients = Event Recipients
sms-col-entity = Entity
sms-col-recipient = Recipient
sms-col-registered-by = Registered By
sms-col-privileged = Privileged
sms-yes = Yes
sms-no = No

## The dialogs.
sms-add-title = Add Monitored Server
sms-rate-title = Change Sampling Rate
sms-user-title = Add User Notification
sms-remove-title = Remove Monitored Server
# $name is the monitored server's name.
sms-remove-text = Stop monitoring { $name }? Its users are no longer told about it.
sms-row-server-name = Server name
sms-row-server = Server
sms-row-user = User
sms-immediate = Tell a workstation at once
sms-row-workstation = Workstation
sms-minutes = minutes
sms-add-button = Add
sms-save-button = Save
sms-remove-button = Remove
# $name is the monitored server's name; $minutes the new sampling rate.
sms-changed-rate = { $minutes ->
    [one] { $name } is now polled every minute
   *[other] { $name } is now polled every { $minutes } minutes
}
sms-verified-all = Verified all servers
sms-verified = Verified { $name }

sms-status = { $count ->
    [one] { $count } server monitored
   *[other] { $count } servers monitored
}, { $down } not responding
sms-col-network = Network
sms-col-answered = Answered
sms-col-up = Time Up
sms-col-down = Time Down
sms-minutes-short = { $minutes } min
# $time is when this monitoring session began.
sms-since = Since { $time }
sms-col-told-by = Told By
sms-by-mail = Mail
sms-by-workstation = Workstation { $name } and mail
