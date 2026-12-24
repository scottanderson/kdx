# Ban, user info on a second account, and history of monitoring

Status: ready-for-human
Scenario: `linux-ban-user-info`
Targets:
[150 Disconnect User](../../../docs/protocol/messages/administration.md#m150)
0x08 and the ban rule,
[151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
flag 2,
[153 User Info](../../../docs/protocol/messages/administration.md#m153)
0x3f, 0x41, and the transfer records,
[143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
0x3c during an upload, and the history records of kinds
[140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140),
[141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141),
[150 Disconnect User](../../../docs/protocol/messages/administration.md#m150),
and
[182 Server History Leave](../../../docs/protocol/messages/administration.md#m182)
Origin: message-formats 04

The static reading in `docs/protocol/messages/administration.md` and
`docs/protocol/messages/monitoring.md` gives the expected values. This
capture confirms them.

Setup by the agent: start the Linux server with the `admin` account, and add
an account `tester` with the name `Test Account` in a class that is not
Administrator, such as `Users`. Give that class a low download speed limit.
Put a file of a few MB in a shared folder. Start two GUI clients.

1. Client A connects as `admin` and opens Server History
   ([180 Server History Join](../../../docs/protocol/messages/administration.md#m180)).
2. Client B connects as `tester` and starts a download of the large file
   ([412 Download File](../../../docs/protocol/messages/files.md#m412)).
   The speed limit keeps it running
   during step 3.
3. Client A gets info on Client B
   ([152 Get User Info](../../../docs/protocol/messages/administration.md#m152)).
   Expect
   [153 User Info](../../../docs/protocol/messages/administration.md#m153)
   with `Test Account` at 0x3f, `Users` at 0x41, and one transfer record.
   <!-- [I] -->
4. Client B starts an upload. Client A opens the Connection Monitor
   ([140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140))
   and closes it
   ([141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141)).
   Expect [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
   with the type of
   [415 Upload File](../../../docs/protocol/messages/files.md#m415)
   at 0x3c. <!-- [I] -->
5. Client A disconnects Client B with a ban of 60 seconds and the message
   `lab ban` ([150 Disconnect User](../../../docs/protocol/messages/administration.md#m150)).
   Expect [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
   with flag 2 to Client B. <!-- [I] -->
6. Client A closes Server History
   ([182 Server History Leave](../../../docs/protocol/messages/administration.md#m182)),
   then opens it again to see the records of steps 3 to 6.
