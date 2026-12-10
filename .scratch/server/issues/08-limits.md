# Flood ban and limits

Status: ready-for-agent
Type: task
Blocked by: 01

Add the connection limit of `docs/protocol/sequences.md`: 30 connections from
one address in 300 seconds blocks it for 3600 seconds. Add the server's own
ban list, and the other limits the handlers check, such as the number of
users and the number of connections for each account.

Done when a test shows the 31st connection closed, and the limits each have a
test.
