# Decide if the server sends the license reminder

Status: needs-triage
Type: grilling
Blocked by: 07

This is for later. A client tells the server in
[118 (unnamed)](../../../docs/protocol/messages/session.md#m118) if it has a
purchase certificate. About 60 hours after it starts, Server 1.620 begins to
send a [155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155)
that asks users without one to buy a license (`FUN_080531f0`,
`FUN_0804b7c8`). The section of
[118 (unnamed)](../../../docs/protocol/messages/session.md#m118) gives the
times and the conditions.

Our server keeps what the client said, and sends no reminder. Haxial no longer
sells licenses, so the reminder probably has no use now.

Done when the decision is here. If the server never sends the reminder,
`docs/divergences.md` must say so.
