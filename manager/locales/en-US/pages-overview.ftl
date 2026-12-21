## A server's Overview page (src/ui/pages/overview.rs).

# The figures at the top.
overview-uptime = Uptime
# $time is when the server was started.
overview-since = Since { $time }
overview-services-started = { $started } of { $all }
overview-services-stopped = { $count } stopped
overview-users = Users logged in
overview-workstations = Workstations connected

overview-server = Server
overview-name = Name
overview-xns-network = XNS network
overview-pup-network = Pup network
overview-ethernet = Ethernet
overview-address = Address
overview-prefix = Prefix
# The Drongo version the server runs.
overview-drongo = Version
overview-signed-in-as = Signed in as
# $name is who the manager signed in as, $scope their access ("admin").
overview-signed-in-as-value = { $name } ({ $scope } access)

overview-services = Services
# A link to the Services page.
overview-manage = Manage
overview-service-state = { $service }: { $state }

# Over the list of what the manager couldn't read from the server.
overview-couldnt-read = Couldn't read

## Stop Server, as the Executive's command: it ends the server and every session on it.
overview-stop-server = Stop Server
overview-stop-server-title = Stop Server
overview-stop-server-text = Stop { $server } and end every session on it? It starts again only from the program that runs it.
overview-stop-server-button = Stop Server
overview-stopped-server = Stopped the server
