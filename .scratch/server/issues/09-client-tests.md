# Test the client against the server

Status: ready-for-agent
Type: task
Blocked by: 01

Run `kdx-client`'s tests against `kdx-server` in process, on duplex streams.
Each area issue adds its tests here as it lands. A scripted mock server can
stay for faults the real server never makes, such as a cut connection or a
malformed reply.

Done when the client's tests use the server for every area the server
handles.
