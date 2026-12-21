## A server's Overview page (src/ui/pages/overview.rs).

# The figures at the top.
# $time is when the server was started.

overview-server = Server
overview-name = Name
overview-address = Address
# The Drongo version the server runs.
overview-drongo = Version
# $name is who the manager signed in as, $scope their access ("admin").

overview-services = Services
# A link to the Services page.

# Over the list of what the manager couldn't read from the server.
overview-couldnt-read = Couldn't read

## Stop Server, as the Executive's command: it ends the server and every session on it.
overview-stop-server-title = Stop Server
overview-stop-server-text = Stop { $server } and end every session on it? It starts again only from the program that runs it.
overview-stop-server-button = Stop Server
overview-stopped-server = Stopped the server
overview-stop-server = Stop Server…
overview-alarms = Alarms
overview-all-alarms = All alarms
overview-services-disabled = { $count } disabled
overview-description = Description
overview-up-since = Up Since
overview-up-since-value = { $time }, { $span }
overview-xns-network = XNS Network
overview-pup-network = Pup Network
overview-attachment = Attachment
overview-signed-in-as = Signed In As
overview-signed-in-as-value = { $name }, { $scope }
overview-column-read = Read
overview-column-problem = Problem
overview-status-workstations = { $count ->
    [one] { $count } workstation
   *[other] { $count } workstations
}
overview-status-sessions = { $count ->
    [one] { $count } session
   *[other] { $count } sessions
}
overview-status-executives = { $count ->
    [one] { $count } Executive
   *[other] { $count } Executives
}
