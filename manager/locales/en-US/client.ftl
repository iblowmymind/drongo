## Talking to a server's management API: src/client.rs

client-unreachable = The server cannot be reached: { $why }
client-unauthorized = The server does not accept this management token.
client-not-understood = The server's answer was not understood: { $why }
client-no-result = an answer without a result
client-no-reason = The server gave no reason.
client-batch-one-result = a batch was answered with one result
client-not-json-rpc = the answer is not a JSON-RPC response
client-no-answer = no answer to this call
client-no-host = the address names no host
client-no-connection = no connection
client-http-status = HTTP status { $status }
client-closed = the server closed the connection
client-header-too-long = a header line is too long
client-not-http = not an HTTP/1 answer
client-no-status = no status code
client-bad-length = a bad Content-Length
client-too-many-headers = too many header lines
client-bad-chunk = a bad chunk size
client-too-long = the answer is too long
