# Transfers

Status: ready-for-agent
Type: task
Blocked by: 05

Serve these on attached connections, as `docs/protocol/transfers.md` says:
one transfer at a time, resume, both forks, encryption, and the speed limit.

- [412 Download File](../../../docs/protocol/messages/files.md#m412)
- [413 Download File (R)](../../../docs/protocol/messages/files.md#m413)
- [414 Download File (D)](../../../docs/protocol/messages/files.md#m414)
- [415 Upload File](../../../docs/protocol/messages/files.md#m415)
- [416 Upload File (R)](../../../docs/protocol/messages/files.md#m416)
- [417 Upload File (D)](../../../docs/protocol/messages/files.md#m417)
- [418 Upload File (C)](../../../docs/protocol/messages/files.md#m418)
- [419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419)

Done when `kdx-client` downloads and uploads a file through it in a test,
with resume and both forks.
