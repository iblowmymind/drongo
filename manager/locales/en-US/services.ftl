### A server's Services page

## The columns

services-column-service = Service
services-column-state = State
services-column-condition = Condition
services-condition-of = { $source }: { $condition }

## State

services-state-started = Started
services-state-stopped = Stopped
# A service's state.
services-state-disabled = Disabled
# A started service with an open alarm.
services-state-alarm = Alarm
services-run-not-run = Not run
services-run-started = Started
services-run-stopped = Stopped

## A service's buttons and menu

services-start = Start
services-stop = Stop
services-enable = Enable
services-disable = Disable
services-disable-ask = Disable…
services-open-page = Open { $page }
services-event-log = Event Log

## Disable Service

services-disable-title = Disable Service
services-disable-text = Disable { $name }? It stops now and stays off after a restart.

## The status bar

services-status = { $started } started, { $stopped } stopped, { $disabled } disabled

## What Activity says

services-started-done = Started { $name }
# Shown in Activity once done. $name is the service's name.
services-stopped-done = Stopped { $name }
services-ran-done = Ran { $name }
services-enabled-done = Enabled { $name }
services-disabled-done = Disabled { $name }
