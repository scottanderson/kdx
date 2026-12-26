# The two times of a file

Status: ready-for-human
Scenario: `linux-file-times`
Targets: [410 File/Folder Info](../../../docs/protocol/messages/files.md#m410)
0x10 and 0x18, and the two times of
[401 File List](../../../docs/protocol/messages/files.md#m401),
[413 Download File (R)](../../../docs/protocol/messages/files.md#m413), and
[415 Upload File](../../../docs/protocol/messages/files.md#m415), which have the
same order
Origin: message-formats 07

The docs and `kdx-proto` name the first time `created` and the second
`modified`. The servers write the last modification first, and then the last
status change (Linux) or the creation (Windows). The client's info window
probably shows the first time as Modified and the second as Created. <!-- [I]
--> If this capture confirms that, the two names must change places.

Setup (agent): server detached; `Bases/Default/lab-files/` with a file
`old.txt`. Set its last modification to a time far in the past, which leaves
the status change at the present:

```sh
touch -d '2001-02-03 04:05:06 UTC' old.txt
```

Check both times with `stat`, and write them in the capture's note.

1. Connect as admin. Files button, open `lab-files`
   ([400 Get File List](../../../docs/protocol/messages/files.md#m400) and
   [401 File List](../../../docs/protocol/messages/files.md#m401)). If the
   window shows a date for `old.txt`, note the column's name and the date.
2. Right-click `old.txt`, Get Info
   ([409 Get File/Folder Info](../../../docs/protocol/messages/files.md#m409)
   and
   [410 File/Folder Info](../../../docs/protocol/messages/files.md#m410) with
   2001 at 0x10 and the present at 0x18 <!-- [I] -->). Take a screenshot of the
   window, and note the text of Created and of Modified. Modified probably
   shows 2001. <!-- [I] -->
3. Download `old.txt`
   ([412 Download File](../../../docs/protocol/messages/files.md#m412) and
   [413 Download File (R)](../../../docs/protocol/messages/files.md#m413) with
   the same two times <!-- [I] -->). Note the times of the saved file with
   `stat`.
4. Close the window and disconnect.

If Modified shows 2001, swap the names in the docs and in `kdx-proto`: the
first time becomes `modified`, and the second `created`. If Created shows 2001,
keep the names, and correct the docs' guess about the window.
