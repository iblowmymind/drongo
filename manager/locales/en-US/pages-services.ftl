## A server's Services page, and the switch that starts and stops a service (src/ui/pages/services.rs).

services-title = Services
# Beside the title: how many of the server's services are started.
services-column-service = Service
services-column-state = State
# Buttons for the services ticked in the list.

# Shown in Activity once done. $name is the service's name.
services-stopped-done = Stopped { $name }
services-started-done = Started { $name }
services-ran-done = Ran { $name }
services-enabled-done = Enabled { $name }
services-disabled-done = Disabled { $name }

services-enable = Enable
services-disable = Disable
# A service's state.
services-state-disabled = Disabled
services-state-started = Started
services-state-stopped = Stopped
# A started service with an open alarm.
services-state-alarm = Alarm

services-disable-title = Disable Service
services-disable-text = Disable { $name }? It stops now and stays off after a restart.

# The start/stop switch's tooltips.
services-stop-this = Stop this service
services-start-this = Start this service
# $scope is the access the token needs ("admin").
services-cant-start-stop = Your token can't start or stop services. It needs { $scope } access.
services-too-old = This server's Drongo is too old for this.
services-waiting = Waiting for the server.
services-column-condition = Condition
services-condition-of = { $source }: { $condition }
services-start = Start
services-stop = Stop
services-disable-ask = Disable…
services-open-page = Open { $page }
services-event-log = Event Log
services-status = { $started } started, { $stopped } stopped, { $disabled } disabled
