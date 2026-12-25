### The Configuration page

## The page

configuration-default = Default
configuration-was = was { $value }
configuration-revert = Revert
# The button that sends every edited entry.
configuration-apply = { $count ->
    [0] Apply
    [one] Apply { $count } Change
   *[other] Apply { $count } Changes
}
configuration-unsaved = { $count ->
    [one] { $count } unsaved change
   *[other] { $count } unsaved changes
}
# The title over the server's own words on what a value risks.
configuration-risk = Set { $entry } to { $value }?
configuration-risk-set = Set
# Shown in Activity once done. $entry is the entry's name, $value its new value.
configuration-set-done = Set { $entry } to { $value }

## What a value may be

configuration-kind-name = object:domain:organization
configuration-kind-number = { $min } to { $max }
configuration-kind-network = Network number, such as 1-050
configuration-kind-address = host:port
configuration-kind-processor = Processor number, such as 2-852-126-854
configuration-kind-offset = Offset from GMT, such as +5:00

## A value that does not fit

configuration-check-name = A full name: object:domain:organization.
configuration-check-number = A number from { $min } to { $max }.
# $choices lists the choices, separated by commas.
configuration-check-choice = One of { $choices }.
# What an address looks like.
configuration-check-address = host:port
