### The Server Monitor page

## The page

server-monitor-title = Server Monitor Service
server-monitor-servers = Monitored Servers
server-monitor-add-server = Add Server…
server-monitor-verify-all = Verify All
server-monitor-status = { $count ->
    [one] { $count } server monitored
   *[other] { $count } servers monitored
}, { $down } not responding

## The servers

server-monitor-col-server = Server
server-monitor-col-state = State
server-monitor-state-unknown = Unknown
server-monitor-state-responding = Responding
server-monitor-state-not-sure = Not sure
server-monitor-state-not-responding = Not responding
server-monitor-col-network = Network
server-monitor-col-rate = Rate
server-monitor-minutes-short = { $minutes } min
server-monitor-col-checked = Checked
server-monitor-col-answered = Answered
server-monitor-col-changes = Ups and Downs
server-monitor-col-up = Time Up
server-monitor-col-down = Time Down
# $time is when this monitoring session began.
server-monitor-since = Since { $time }

## The chosen server

server-monitor-verify = Verify
server-monitor-change-rate = Change Rate…
server-monitor-remove-server = Remove…

## Notified Users

server-monitor-users = Notified Users
server-monitor-add-user = Add User…
server-monitor-remove-user = Remove User
server-monitor-col-user = User
server-monitor-col-notified-by = Notified By
server-monitor-by-mail = Mail
server-monitor-by-workstation = Workstation { $name } and mail

## Event Recipients

server-monitor-recipients = Event Recipients
server-monitor-col-entity = Entity
server-monitor-col-recipient = Recipient
server-monitor-col-registered-by = Registered By
server-monitor-col-privileged = Privileged
server-monitor-yes = Yes
server-monitor-no = No

## The dialogs

server-monitor-add-title = Add Monitored Server
server-monitor-rate-title = Change Sampling Rate
server-monitor-user-title = Add User
server-monitor-remove-title = Remove Monitored Server
# $name is the monitored server's name.
server-monitor-remove-text = Stop monitoring { $name }?
server-monitor-row-server-name = Server name
server-monitor-row-server = Server
server-monitor-row-rate = Sampling rate
server-monitor-minutes = minutes
server-monitor-row-user = User
server-monitor-immediate = Notify a workstation
server-monitor-row-workstation = Workstation
server-monitor-add-button = Add
server-monitor-save-button = Save
server-monitor-remove-button = Remove

## What Activity says

# $name is the monitored server's name.
server-monitor-added-server = Added { $name }
server-monitor-removed-server = Removed { $name }
# $name is the monitored server's name; $minutes the new sampling rate.
server-monitor-changed-rate = { $minutes ->
    [one] { $name } is now polled every minute
   *[other] { $name } is now polled every { $minutes } minutes
}
server-monitor-verified = Verified { $name }
server-monitor-verified-all = Verified all servers
server-monitor-added-user = { $user } is notified about { $server }
# $user is the user's name, $server the monitored server's.
server-monitor-removed-user = { $user } is no longer notified about { $server }
