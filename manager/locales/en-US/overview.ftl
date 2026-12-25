### A server's Overview page

## Server

overview-server = Server
overview-name = Name
overview-address = Address
# The Drongo version the server runs.
overview-drongo = Version
overview-description = Description
overview-up-since = Up Since
overview-up-since-value = { $time }, { $span }
overview-xns-network = XNS Network
overview-pup-network = Pup Network
overview-attachment = Attachment
overview-logged-on-as = Logged On As
overview-logged-on-as-value = { $name }, { $scope }
# Under the number of users logged in: how many use the File Service, and how many are logged on to an Executive.
overview-users-note = { $filing } Filing · { $executive } Executive

## Services and Alarms

overview-services = Services
overview-all-services = All services
overview-alarms = Alarms
overview-all-alarms = All alarms

## What could not be read

# Over the list of what the manager couldn't read from the server.
overview-couldnt-read = Could not read
overview-column-read = Read
overview-column-problem = Problem

## The status bar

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

## Stop Server

overview-stop-server = Stop Server…
overview-stop-server-title = Stop Server
overview-stop-server-text = Stop { $server } and end every session on it? It cannot be started again from here.
overview-stop-server-button = Stop Server
overview-stopped-server = Stopped the server
