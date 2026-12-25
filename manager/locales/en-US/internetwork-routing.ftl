### The Internetwork Routing page

## The page

internetwork-routing-title = Internetwork Routing Service
internetwork-routing-add-circuit = Add Circuit…
internetwork-routing-circuits = Circuits
internetwork-routing-routes = Routes
internetwork-routing-status-circuits = { $count ->
    [one] { $count } circuit
   *[other] { $count } circuits
}, { $up } up
internetwork-routing-status-networks = { $count ->
    [one] { $count } network reachable
   *[other] { $count } networks reachable
}

## The circuits

internetwork-routing-col-circuit = Circuit
internetwork-routing-col-kind = Kind
internetwork-routing-kind-auto-dialed = Auto-dialed
internetwork-routing-kind-manually-dialed = Manually dialed
internetwork-routing-kind-dedicated = Dedicated
internetwork-routing-col-speed = Speed
# A line speed; $rate is in bits per second, as "9600".
internetwork-routing-speed-bps = { $rate } bps
internetwork-routing-col-state = State
internetwork-routing-state-up = Up
internetwork-routing-state-waiting = Waiting
internetwork-routing-circuit-stopped = Stopped
internetwork-routing-circuit-acquired = Waiting for the other end
# $router is the other server's name, $network its network number.
internetwork-routing-circuit-up = Up to { $router } (network { $network })
internetwork-routing-col-sent = Sent
internetwork-routing-col-received = Received
internetwork-routing-col-rejected = Rejected
internetwork-routing-col-unanswered = Unanswered

## The routes

internetwork-routing-col-network = Network
internetwork-routing-col-hops = Hops
internetwork-routing-col-router = Router

## Add Circuit, and the chosen circuit

internetwork-routing-add-circuit-title = Add Circuit
internetwork-routing-row-description = Description
internetwork-routing-row-kind = Kind
internetwork-routing-row-speed = Speed
internetwork-routing-row-phones = Numbers to call
internetwork-routing-phones-hint = host:port, host:port
internetwork-routing-row-line = Line
internetwork-routing-line-hint = host:port to call, :port to answer
internetwork-routing-row-options = Line Options
internetwork-routing-autostart = Start with the service
internetwork-routing-full-duplex = Full duplex
internetwork-routing-row-clusternet = Clusternet
internetwork-routing-add-button = Add
internetwork-routing-saved-circuit = Saved circuit { $name }
internetwork-routing-stop-to-change = Stop the circuit to change it

## Starting, stopping and deleting a circuit. $name is its description.

internetwork-routing-start = Start
internetwork-routing-stop = Stop
# $name is the circuit's description.
internetwork-routing-started-circuit = Started circuit { $name }
internetwork-routing-stopped-circuit = Stopped circuit { $name }
internetwork-routing-delete-ask = Delete…
internetwork-routing-delete-circuit-title = Delete Circuit
# $name is the circuit's description.
internetwork-routing-delete-circuit-text = Delete circuit { $name }?
internetwork-routing-delete-button = Delete
internetwork-routing-deleted-circuit = Deleted circuit { $name }
