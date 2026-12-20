## A server's Overview page (src/ui/pages/overview.rs).

overview-refresh = Refresh
overview-server = Server
overview-name = Name
# The Drongo version the server runs.
overview-drongo = Drongo
overview-network-number = Network number
overview-ethernet = Ethernet
overview-prefix = Prefix
overview-up-for = Up for
overview-address = Address
overview-signed-in-as = Signed in as
# $name is who the manager signed in as, $scope their access ("admin").
overview-signed-in-as-value = { $name } ({ $scope } access)

overview-services = Services
# A service's state.
overview-started = Started
overview-stopped = Stopped
overview-not-run = Not run
overview-off = Off

# The figures: a service's name, a number, and what the number counts.
overview-figure-clearinghouse = Clearinghouse
overview-figure-domains = domains
overview-figure-files = File Service
# Under the number of drawers. $pages is the number of pages.
overview-figure-drawers = drawers, { $pages } pages
overview-figure-print = Print Service
# Under the number of print jobs.
overview-figure-waiting = waiting
overview-figure-mail = Mail Service
# Under the number of mail messages.
overview-figure-held = held
overview-figure-held-unread = held, { $unread } unread
overview-figure-communication = Communication
# Under the number of ports in use. $ports is the number of ports.
overview-figure-ports-in-use = of { $ports } ports in use
overview-figure-routing = Routing
overview-figure-circuits-up = circuits up

# The trend graphs.
overview-chart-print-queue = Print queue
overview-chart-boot-files = Boot files sent / s
overview-chart-routed-packets = Routed packets / s

# Over the list of what the manager couldn't read from the server.
overview-couldnt-read = Couldn't read

## Stop Server, as the Executive's command: it ends the server and every session on it.
overview-stop-server = Stop Server
overview-stop-server-title = Stop Server
overview-stop-server-text = Stop { $server } and end every session on it? It starts again only from the program that runs it.
overview-stop-server-button = Stop Server
overview-stopped-server = Stopped the server
