## A server's Configuration page: its profile (src/ui/pages/config.rs).

config-title = Configuration
# The button that sends every edited entry.
config-apply = { $count ->
    [0] Apply
    [one] Apply { $count } Change
   *[other] Apply { $count } Changes
}
# Beside the title: how many entries are edited and not yet applied.
config-unsaved = { $count ->
    [one] { $count } unsaved change
   *[other] { $count } unsaved changes
}
# Shown in Activity once done. $entry is the entry's name, $value its new value.
config-set-done = Set { $entry } to { $value }
config-revert = Revert
# The title over the server's own words on what a value risks.
config-risk = Set { $entry } to { $value }?
config-risk-set = Set
# Beside a value that isn't the default. $value is the default.
config-default = Default
config-was = was { $value }

# Why a value doesn't fit its kind.
config-check-name = A full name: object:domain:organization.
config-check-number = A number from { $min } to { $max }.
# $choices lists the choices, separated by commas.
config-check-choice = One of { $choices }.
# What an address looks like.
config-check-address = host:port
