## The Dashboard: the fleet at a glance (src/ui/pages/dashboard.rs).

dashboard-title = Dashboard
# How far back the trends reach.
dashboard-span-15-minutes = Last 15 minutes
dashboard-span-hour = Last hour
dashboard-services-by-server = Services by Server
dashboard-open-alarms = Open Alarms
dashboard-all-alarms = All alarms

# The figures at the top.
dashboard-servers-online = Servers online
# $online servers are online out of $all.
dashboard-servers-online-value = { $online } / { $all }
dashboard-users = Users logged in
dashboard-workstations = Workstations connected
# A figure no server can tell.
dashboard-unknown = —
dashboard-alarms = Alarms
# How many of the alarms are major or critical.
dashboard-alarms-serious = { $count } serious

# The services matrix.
dashboard-no-servers = Add a server with File › Add Server… to see it here.
dashboard-column-server = Server
dashboard-column-uptime = Uptime
# The tooltip of a service's lamp: its name, and its state or its alarm.
dashboard-service-state = { $service }: { $state }

# The open alarms list.
dashboard-no-alarms = Nothing needs attention.
# $server is the server's name, $text what the alarm says.
dashboard-alarm-line = { $server }: { $text }
# $severity is the alarm's severity, $source what it is about, $since how long ago it began.
dashboard-alarm-detail = { $severity } · { $source } · { $since }
dashboard-more-alarms = { $count } more…
