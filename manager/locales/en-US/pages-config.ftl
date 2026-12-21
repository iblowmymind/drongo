## A server's Configuration page: its profile (src/ui/pages/config.rs).

config-title = Configuration
# The button that sends every edited entry.
config-apply = Apply
# Beside the title: how many entries are edited and not yet applied.
config-unsaved = { $count ->
    [one] { $count } unsaved change
   *[other] { $count } unsaved changes
}
# Shown in Activity once done. $entry is the entry's name, $value its new value.
config-set-done = Set { $entry } to { $value }
config-revert = Revert
config-reload = Reload
config-filter = Filter settings
config-none-match = No setting matches.
# An entry or a section with an edit not yet applied. $entry is its name.
config-edited-entry = { $entry } •
# Beside a value that isn't the default. $value is the default.
config-default = default { $value }
config-cant-change = Your token can't change settings. It needs admin access.
# A value that doesn't fit its kind. $entry is the entry's name, $problem why.
config-problem = { $entry }: { $problem }

# Why a value doesn't fit its kind.
config-check-name = A full name: object:domain:organization.
config-check-number = A number from { $min } to { $max }.
# $choices lists the choices, separated by commas.
config-check-choice = One of { $choices }.
# What an address looks like.
config-check-address = host:port
