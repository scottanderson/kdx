# Files: plain transfers and the File Info window

Status: ready-for-human
Scenario: `linux-plain-transfer`
Targets: [412 Download File](../../../docs/protocol/messages/files.md#m412)
and [415 Upload File](../../../docs/protocol/messages/files.md#m415) byte 0x17
(options bit 0), the plain data in
[414 Download File (D)](../../../docs/protocol/messages/files.md#m414) and
[417 Upload File (D)](../../../docs/protocol/messages/files.md#m417), and
[411 Set File/Folder Info](../../../docs/protocol/messages/files.md#m411)
flags 0x02, 0x04, and 0x80 with byte 0x18 and the strings
Origin: message-formats 07

Static analysis gives both layouts, but no capture shows them. The Linux client
sets 412 byte 0x17 to 1 when bit 0x40 of its connection options is set
(`FUN_080771cc`). That bit is probably the bookmark's Encrypt File Transfers
check box, cleared. <!-- [I] --> A plain transfer needs Disable Encryption
(65) (`FUN_08050984`, `FUN_08051750`).

Setup (agent): server detached; `Bases/Default/lab-files/` with `a.txt` (6
bytes) and `plain.bin` (5000 bytes); an upload source file of 100 bytes. Check
from the first
[506 Account Class List](../../../docs/protocol/messages/accounts.md#m506)
that Administrator has Disable Encryption (65); if not, set it in step 1.

1. Connect as admin. If needed, Account Classes → Administrator: tick Disable
   Encryption, Save
   ([504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504)).
2. Disconnect. Edit the bookmark: clear Encrypt File Transfers, save, and
   connect again.
3. Files button, open `lab-files`, download `plain.bin`
   ([412 Download File](../../../docs/protocol/messages/files.md#m412) with
   options 1, then
   [413 Download File (R)](../../../docs/protocol/messages/files.md#m413) and
   [414 Download File (D)](../../../docs/protocol/messages/files.md#m414) whose
   data is probably not encrypted <!-- [I] -->). Compare the saved file with
   the source.
4. Upload the 100-byte file into `lab-files`
   ([415 Upload File](../../../docs/protocol/messages/files.md#m415) with
   options 1,
   [416 Upload File (R)](../../../docs/protocol/messages/files.md#m416),
   [417 Upload File (D)](../../../docs/protocol/messages/files.md#m417),
   [418 Upload File (C)](../../../docs/protocol/messages/files.md#m418)).
5. Right-click `a.txt`, Get Info
   ([409 Get File/Folder Info](../../../docs/protocol/messages/files.md#m409)
   and
   [410 File/Folder Info](../../../docs/protocol/messages/files.md#m410)). Type
   `lab comment` in Comments, `text/x-lab` in Type, pick the third Color, and
   save
   ([411 Set File/Folder Info](../../../docs/protocol/messages/files.md#m411)
   with flags 0x86, the kind and the comments after the path, and the color in
   the top 4 bits of byte 0x18 <!-- [I] -->). The server probably sends no reply
   and changes nothing. <!-- [I] -->
6. Get Info on `a.txt` again
   ([410 File/Folder Info](../../../docs/protocol/messages/files.md#m410)
   probably unchanged <!-- [I] -->).
7. Disconnect, set Encrypt File Transfers again on the bookmark.

If step 3 has options 0, the check box is not the option bit; note it and stop.
