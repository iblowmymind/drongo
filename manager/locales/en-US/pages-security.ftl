## The Security page (src/ui/pages/security.rs): management tokens and
## the token in use.

security-title = Security
security-new-token-button = New Token…
security-token-label = Token
security-scope-label = Scope
security-address-label = Address
security-unencrypted = Connection not encrypted
security-last-used-header = Last Used
# A token never used yet.
security-never-used = Never
security-revoke-button = Revoke…
security-revoke-title = Revoke Token
security-revoke-text = Revoke the token { $name }? Anything using it is refused from now on.
security-revoke-confirm = Revoke
security-revoked = Revoked token { $name }
security-new-token-title = New Token
security-name-label = Name
# $scope is the scope's name, $description what it allows.
security-scope-choice = { $scope } · { $description }
security-make-token-button = Make Token
security-token-made-title = Token Made
security-token-made-text = This is the only time the token for { $name } is shown. Copy it now.
security-done-button = Done
security-made-token = Made token { $name }
security-signed-in-as = Signed In As
security-signed-in-as-value = { $name }, { $scope }
security-all-scopes = All scopes
security-created-header = Created
security-this-connection = This connection
security-unencrypted-hint = Others on the network can read the token. Connect through an SSH tunnel or a secure proxy.
security-status = { $count ->
    [one] { $count } token
   *[other] { $count } tokens
}
