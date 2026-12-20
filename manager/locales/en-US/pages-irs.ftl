## The Internetwork Routing Service page (src/ui/pages/irs.rs).

irs-title = Internetwork Routing
# Fills "Your token can't see …", "No … reported yet." (said of circuits).
irs-unavailable-circuits = circuits
# The page's note: how many circuits aren't up.
irs-header-down = { $count ->
    [one] { $count } circuit down
   *[other] { $count } circuits down
}
irs-add-circuit = Add Circuit…
irs-off-hint = Internetwork Routing is off, so circuits can't start. Turn it on in Services.

## Kinds of circuit and their speeds.
irs-kind-auto-dialed = Auto-dialed
irs-kind-manually-dialed = Manually dialed
irs-kind-dedicated = Dedicated
# A circuit that starts with the service; $kind is its kind (as "Dedicated").
irs-kind-starts-itself = { $kind }, starts itself
# A line speed; $rate is in bits per second, as "9600".
irs-speed-bps = { $rate } bps

## The list of circuits.
irs-circuits = Circuits
irs-no-circuits = No circuits yet. A circuit links this server to another so their networks can reach each other.
# The column of circuit numbers.
irs-col-number = #
irs-col-circuit = Circuit
irs-col-kind = Kind
irs-col-state = State
irs-col-packets = Packets
irs-col-rejected = Rejected
irs-col-line = Line
# Packets sent and received; $sent and $received are counts as shown, as "1.2 K".
irs-packets = { $sent } out, { $received } in
irs-start = Start
irs-stop = Stop
# $name is the circuit's description.
irs-started-circuit = Started circuit { $name }
irs-stopped-circuit = Stopped circuit { $name }
irs-edit-circuit = Edit…
irs-stop-first = Stop the circuit first.
irs-delete-button = Delete
irs-delete-circuit-title = Delete Circuit
# $id is the circuit's number, $name its description.
irs-delete-circuit-text = Delete circuit { $id } ({ $name })?
irs-deleted-circuit = Deleted circuit { $name }
# The selected circuit's traffic: $sent and $received are amounts of data
# (as "1.2 KB"); $connections and $unanswered are counts.
irs-circuit-traffic = { $sent } sent, { $received } received · { $connections } connections, { $unanswered } unanswered

## The routing table and topology.
irs-routing-table = Routing table
irs-no-routes = No other networks are reachable yet. They appear once a circuit is up.
irs-col-network = Network
irs-col-hops = Hops
irs-col-through = Through circuit
# A network number: $number in Xerox notation, $octal the same in octal.
irs-network-number = { $number } ({ $octal }B)
irs-topology = Topology
# A circuit that is up: $router is the router at its far end, $network the network number there.
irs-topology-up =
    { $router }
    net { $network }
# A circuit waiting for its far end; $name is its description.
irs-topology-waiting =
    { $name }
    waiting
# A circuit that is stopped; $name is its description.
irs-topology-stopped =
    { $name }
    stopped
# Networks further out, reached through a circuit.
irs-topology-more = { $count ->
    [one] { $count } more net
   *[other] { $count } more nets
}
# This server, in the middle; $network is its network number.
irs-topology-here =
    This server
    net { $network }
irs-topology-none = No circuits
irs-packets-per-second = Routed packets per second
# The graph's series: packets routed each second.
irs-graph-packets = packets/s

## Adding or editing a circuit.
irs-add-circuit-title = Add Circuit
irs-edit-circuit-title = Edit Circuit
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
irs-clusternet-zero = 0 is none
irs-save-button = Save
irs-saved-circuit = Saved circuit { $name }
