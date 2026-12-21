## The API Console: any method on any server (src/ui/pages/console.rs).

console-title = API Console
console-no-servers = Add a server first.
console-methods = Methods
console-filter = Filter
# A method's tooltip. $summary is the server's description of the method, $scope the access it needs ("admin").
console-method-hover =
    { $summary }
    Needs { $scope } scope.
console-call = Call
console-method = Method
# Under the method. $summary is the server's description of it, $scope the access it needs.
console-method-summary = { $summary } Needs { $scope } scope.
console-changes-server = This method changes the server.
console-parameters = Parameters (a JSON object)
# $error is what the JSON reader says is wrong.
console-not-json = Not JSON: { $error }
# The button that calls the method.
console-call-button = Call
console-answer = Answer
console-copy = Copy
console-recent = Recent calls
# A call made earlier. $server is the server's name, $method the method, $params its parameters as typed.
console-recent-call = { $server } · { $method } { $params }
console-called = Called { $method }
