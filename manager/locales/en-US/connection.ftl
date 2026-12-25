### The connection to a server: its state, and why it failed

## A server's state

connection-connecting = Connecting…
connection-online = Online
connection-logged-off = Not logged on
# $why is the reason the connection failed.
connection-unreachable = Unreachable: { $why }
connection-not-set-up = Not set up

## Why a connection or a call failed

connection-no-thread = no thread to poll with ({ $error })
connection-connection-closed = the connection is closed
# $method is the name of an API method.
connection-not-polled = { $method }: not polled
connection-error-unreachable = The server cannot be reached: { $why }
connection-error-logged-off = Nobody is logged on to this server.
connection-error-not-understood = The server's answer was not understood: { $why }
connection-error-no-result = an answer without a result
connection-error-no-reason = The server gave no reason.
connection-error-batch-one-result = a batch was answered with one result
connection-error-not-json-rpc = the answer is not a JSON-RPC response
connection-error-no-answer = no answer to this call
connection-error-no-host = the address names no host
connection-error-http-status = HTTP status { $status }
connection-error-closed = the server closed the connection
connection-error-not-http = not an HTTP/1 answer
connection-error-too-long = the answer is too long
