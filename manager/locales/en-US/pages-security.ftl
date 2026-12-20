## The Security page (src/ui/pages/security.rs): management tokens and
## the token in use.

security-title = Security
security-new-token-button = New Token…
security-connection-title = This connection
security-token-label = Token
security-scope-label = Scope
security-address-label = Address
security-unencrypted = This connection isn't encrypted, so others on the network could see the token. For a server on another machine, connect through an SSH tunnel or a secure proxy.
security-tokens-title = Tokens
# Fills "Your token can't see …", "This server's Drongo is too old to show …" and "No … reported yet."
security-unavailable-tokens = tokens
security-filter-tokens = Filter tokens
security-name-header = Name
security-scope-header = Scope
# When the token was made.
security-made-header = Made
security-last-used-header = Last used
# The token this connection uses; $name is its name.
security-token-this-one = { $name } (this one)
# A token never used yet.
security-never-used = Never
security-revoke-button = Revoke
security-revoke-title = Revoke Token
security-revoke-text = Revoke the token { $name }? Anything using it is refused from now on.
security-revoke-confirm = Revoke
security-revoked = Revoked token { $name }
security-new-token-title = New Token
security-name-label = Name
security-name-hint = what or who uses it
# $scope is the scope's name, $description what it allows.
security-scope-choice = { $scope } · { $description }
security-make-token-button = Make Token
security-token-made-title = Token Made
security-token-made-text = This is the only time the token for { $name } is shown. Copy it now.
security-done-button = Done
