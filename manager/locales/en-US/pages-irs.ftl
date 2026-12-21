## The Internetwork Routing Service page (src/ui/pages/irs.rs).

irs-title = Internetwork Routing Service
irs-add-circuit = Add Circuit…

## Kinds of circuit and their speeds.
irs-kind-auto-dialed = Auto-dialed
irs-kind-manually-dialed = Manually dialed
irs-kind-dedicated = Dedicated
# A line speed; $rate is in bits per second, as "9600".
irs-speed-bps = { $rate } bps

## The list of circuits.
irs-circuits = Circuits
irs-col-circuit = Circuit
irs-col-kind = Kind
irs-col-state = State
irs-col-rejected = Rejected
irs-start = Start
irs-stop = Stop
# $name is the circuit's description.
irs-started-circuit = Started circuit { $name }
irs-stopped-circuit = Stopped circuit { $name }
irs-delete-button = Delete
irs-delete-circuit-title = Delete Circuit
# $name is the circuit's description.
irs-delete-circuit-text = Delete circuit { $name }?
irs-deleted-circuit = Deleted circuit { $name }

## The routing table and topology.
irs-col-network = Network
irs-col-hops = Hops

## Adding or editing a circuit.
irs-add-circuit-title = Add Circuit
irs-row-description = Description
irs-row-kind = Kind
irs-row-speed = Speed
irs-autostart = Start with the service
irs-full-duplex = Full duplex
irs-row-phones = Numbers to call
irs-phones-hint = host:port, host:port
irs-row-line = Line
irs-line-hint = host:port to call, :port to answer
irs-row-clusternet = Clusternet
irs-saved-circuit = Saved circuit { $name }

irs-status-circuits = { $count ->
    [one] { $count } circuit
   *[other] { $count } circuits
}, { $up } up
irs-status-networks = { $count ->
    [one] { $count } network reachable
   *[other] { $count } networks reachable
}
irs-routes = Routes
irs-state-up = Up
irs-state-waiting = Waiting
irs-col-speed = Speed
irs-col-router = Router
irs-col-sent = Sent
irs-col-received = Received
irs-col-unanswered = Unanswered
irs-delete-ask = Delete…
irs-stop-to-change = Stop the circuit to change it
irs-row-options = Line Options
irs-add-button = Add
