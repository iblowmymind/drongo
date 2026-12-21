## The Server Monitor Service page (src/ui/pages/sms.rs).

sms-title = Server Monitor
# The page's note: how many monitored servers don't answer.
sms-header-down = { $count ->
    [one] { $count } server not responding
   *[other] { $count } servers not responding
}
sms-add-server = Add Server…
sms-verify-all = Verify All
sms-start-first = Start the Server Monitor first.

## What the server said about the last changes made here.
sms-results = Results
sms-clear-results = Clear
# $name is the monitored server's name.
sms-added-server = Now monitoring { $name }.
sms-removed-server = No longer monitoring { $name }.

## The figures across the top.
sms-tile-servers = Monitored servers
sms-tile-responding = Responding
sms-tile-not-responding = Not responding
sms-tile-changes = Ups and downs this session

## The list of monitored servers.
sms-servers = Monitored Servers
sms-no-servers = No servers are monitored yet.
sms-col-server = Server
sms-col-state = State
sms-col-rate = Sampling
sms-col-checked = Last checked
sms-col-response = Last response
sms-col-changes = Ups and downs
# A sampling rate; $minutes is the time between polls.
sms-every = { $minutes ->
    [one] Every minute
   *[other] Every { $minutes } minutes
}
# Not polled or not answered yet.
sms-never = Never

## The selected server.
sms-row-network = Network
# $number is the network number as Xerox writes it.
sms-network-number = { $number }
sms-row-processor = Processor
sms-row-rate = Sampling rate
sms-row-state = State
sms-row-session = Session started
sms-row-up = Time up
sms-row-down = Time down
sms-row-checked = Last checked
sms-row-response = Last response
sms-row-restart = Last restart
sms-verify = Verify
sms-change-rate = Change Rate…
sms-remove-server = Remove

## The users told when the selected server goes up or down.
sms-users = Users Told
sms-no-users = Nobody is told about this server.
sms-col-user = User
sms-col-workstation = Workstation
# A user told by mail alone, with no workstation told at once.
sms-mail-only = Mail only
sms-add-user = Add User…
sms-remove-user = Remove User
# $user is the user's name, $server the monitored server's.
sms-removed-user = { $user } is no longer told about { $server }
sms-added-user = { $user } is now told about { $server }

## This server's own event recipients (Event Site Registration).
sms-recipients = Event Recipients
sms-no-recipients = No server has asked for this server's events.
sms-col-entity = Entity
sms-col-recipient = Recipient
sms-col-registered-by = Registered by
sms-col-address = Address
sms-col-privileged = Privileged
# $network is the network number, $processor the processor number.
sms-address = { $network } / { $processor }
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
