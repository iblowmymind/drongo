## A server's Services page, and the switch that starts and stops a service (src/ui/pages/services.rs).

services-title = Services
# Beside the title: how many services are enabled but not started.
services-not-started = { $count } enabled but not started
# Buttons for the services ticked in the list.
services-stop-chosen = Stop { $count }
services-start-chosen = Start { $count }
services-chosen = { $count } chosen
services-none-on = Nothing runs on this server yet. Enable the services it should offer; each one's page appears in the sidebar once it is enabled.

# Shown in Activity once done. $name is the service's name.
services-stopped-done = Stopped { $name }
services-started-done = Started { $name }
services-ran-done = Ran { $name }
services-enabled-done = Enabled { $name }
services-disabled-done = Disabled { $name }

services-enable = Enable
services-disable = Disable
services-cant-enable = Your token can't enable or disable services. It needs admin access.
# A service's state.
services-state-disabled = Disabled
services-state-started = Started
services-state-stopped = Stopped
services-state-enabled = Enabled, runs at next start

services-disable-title = Disable Service
services-disable-text = Disable { $name }? It stops now and stays off after a restart.

# The start/stop switch's tooltips.
services-stop-this = Stop this service
services-start-this = Start this service
# $scope is the access the token needs ("admin").
services-cant-start-stop = Your token can't start or stop services. It needs { $scope } access.
services-too-old = This server's Drongo is too old for this.
services-waiting = Waiting for the server.
