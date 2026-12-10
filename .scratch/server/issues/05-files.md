# Files and folder access

Status: ready-for-agent
Type: task
Blocked by: 01, 02

Serve the files of a base folder:

- [400 Get File List](../../../docs/protocol/messages/files.md#m400)
- [401 File List](../../../docs/protocol/messages/files.md#m401)
- [402 Create Folder](../../../docs/protocol/messages/files.md#m402)
- [403 Create Alias](../../../docs/protocol/messages/files.md#m403)
- [404 Delete File/Folder](../../../docs/protocol/messages/files.md#m404)
- [405 Move To Trash](../../../docs/protocol/messages/files.md#m405)
- [406 Rename File/Folder](../../../docs/protocol/messages/files.md#m406)
- [407 Move File/Folder](../../../docs/protocol/messages/files.md#m407)
- [408 Copy File/Folder](../../../docs/protocol/messages/files.md#m408)
- [409 Get File/Folder Info](../../../docs/protocol/messages/files.md#m409)
- [410 File/Folder Info](../../../docs/protocol/messages/files.md#m410)
- [411 Set File/Folder Info](../../../docs/protocol/messages/files.md#m411)
- [420 Launch File](../../../docs/protocol/messages/files.md#m420)
- [421 Empty Trash](../../../docs/protocol/messages/files.md#m421)
- [422 Volume Info](../../../docs/protocol/messages/files.md#m422)
- [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423)

And folder access:

- [1100 Create Folder Access](../../../docs/protocol/messages/folder-access.md#m1100)
- [1101 Delete Folder Access](../../../docs/protocol/messages/folder-access.md#m1101)
- [1102 Folder Access Deleted](../../../docs/protocol/messages/folder-access.md#m1102)
- [1103 Get Folder Access](../../../docs/protocol/messages/folder-access.md#m1103)
- [1104 Folder Access Info](../../../docs/protocol/messages/folder-access.md#m1104)
- [1105 Set Folder Access](../../../docs/protocol/messages/folder-access.md#m1105)
- [1106 Get Folder Access List](../../../docs/protocol/messages/folder-access.md#m1106)
- [1107 Folder Access List](../../../docs/protocol/messages/folder-access.md#m1107)

Settle from the handlers:

- how the server maps a path to a file, and what it refuses;
- the base folder of an account, and how folder access changes it;
- what it keeps for the Mac fields: type, creator, and the resource fork;
- the trash, aliases, and volumes.

No path may reach a file outside the base folder. Test that with `..`,
absolute paths, and links.

Done when tests that replay the file steps of `captures/linux-files.md` get the
same replies as the capture.
