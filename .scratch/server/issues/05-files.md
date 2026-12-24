# Files and folder access

Status: done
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

## Comments

Done. `FileStore` serves a folder of base folders, and test `linux_files`
replays the file and folder access steps of `captures/linux-files.md`. It gets
the same replies, apart from times and the sizes of folders and of unattached
aliases. The docs gained:

- How the server picks a base folder, and the folders a new server makes.
- The access check: the governing item, the owner rule, and the class rules.
- How the server makes a kind from a name, and the kind codes of
  [401 File List](../../../docs/protocol/messages/files.md#m401).
- The checks, errors, and history records of each request.

The answers to the questions above:

- A path is a list of names, each checked, under the base folder. Our server
  also refuses a path that a symbolic link takes out of the base folder, and
  shows such a link as an unattached alias.
- An account's base folder comes from its privileges, its login, and its
  class. Folder access does not change it.
- The server keeps no type, creator, or resource fork. The kind comes from the
  name's extension. Issue 06 handles the resource fork of a transfer.
- Moves to the trash go to one trash folder, with a number after a name that
  is already there. Aliases are symbolic links. Volumes are not served:
  [420 Launch File](../../../docs/protocol/messages/files.md#m420) and
  [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423) are
  refused. [Issue 24](24-volumes.md) can add them.
