## The Dashboard: the fleet at a glance (src/ui/pages/dashboard.rs).

dashboard-title = Dashboard
# How far back the trends reach.
dashboard-span-15-minutes = Last 15 minutes
dashboard-span-hour = Last hour
dashboard-services-by-server = Services by server
dashboard-open-alarms = Open alarms

# The figures at the top.
dashboard-servers-online = Servers online
# $online servers are online out of $all.
dashboard-servers-online-value = { $online } / { $all }
dashboard-unreachable = { $count } unreachable
dashboard-print-queue = Print queue
dashboard-printers-stopped = { $count ->
    [one] { $count } printer stopped
   *[other] { $count } printers stopped
}
dashboard-mail-held = Mail held
# $shown is the number of unread messages.
dashboard-unread = { $shown } unread
dashboard-alarms = Alarms
# How many alarms are open, of every severity.
dashboard-open-in-all = { $count } open in all

# The services matrix.
dashboard-no-servers = Add a server with File › Add Server… to see it here.
dashboard-column-server = Server
dashboard-column-uptime = Uptime
# A service that is turned off.
dashboard-service-off = Off

# The open alarms list.
dashboard-no-alarms = Nothing needs attention.
# $server is the server's name, $text what the alarm says.
dashboard-alarm-line = { $server }: { $text }
# $severity is the alarm's severity, $source what it is about, $since how long ago it began.
dashboard-alarm-detail = { $severity } · { $source } · { $since }
dashboard-more-alarms = { $count } more…

# The trend graphs.
dashboard-chart-print-queue = Print queue
dashboard-chart-boot-files = Boot files sent / s
dashboard-chart-serial-traffic = Serial traffic
dashboard-chart-routed-packets = Routed packets / s
dashboard-chart-mail-held = Mail held
dashboard-chart-fs-pages = File Service pages used
# $amount is an amount of data, as "1.2 KB".
dashboard-bytes-per-second = { $amount }/s
