# UDP: tracker registration

For hex and field notation, see [Conventions](README.md#conventions).

A server tells a tracker that it exists with one UDP datagram. This is a
separate protocol from the TCP connections in [framing.md](framing.md). The
datagram has no handshake, no message header, and no reply, and it has a
different cipher and checksum. [tracker.md](tracker.md) describes the TCP side
of the tracker, where clients browse. Frame numbers on this page are from
`captures/linux-tracker.pcapng`.

A server sends one datagram to each tracker in its settings. <!-- [S server
`FUN_08060e4c`] --> It registers when it starts or when its settings are saved.
Then it registers again every 400000 ms, while its Register with Trackers flag
(settings +0x27c) is on. Frames 23, 78, 146, and 239 are 400 s apart, and frame
255 comes right after the [172 Set Server
Settings](messages/administration.md#m172) in frame 252. <!-- [S server
`FUN_0805f638`, `FUN_08061230`; O frames 23, 78, 146, 239, 255] --> A tracker
sends the same datagram to its own upstream trackers, with flags bit 0
set. <!-- [S tracker `FUN_0804df70`] --> Neither waits for a reply, and the
tracker sends none:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant S as Server
    participant T as Tracker
    S-->>T: registration datagram
    Note over S,T: no reply, repeated every 400 s
```

## Encryption

The whole datagram is XORed, word by word, with an LCG stream: <!-- [S server
`FUN_0804a454`, tracker `FUN_0804a370`, tracker `FUN_0804a3d0`; O frame 23] -->

```
s = 0xa5a16c4a
for each 32-bit big-endian word w[i]:
    w[i] ^= s
    s = s * 0x41d28485 + 0x322b    (mod 2^32)
```

Only whole words are XORed, so the sender pads the datagram to a multiple of 4.

`kdx-proto` decodes registrations 23, 78, and 255, and encodes them again byte
for byte. <!-- [O] crates/kdx-proto/tests/linux_tracker.rs -->

## Layout

The datagram is a 64-byte header, then the strings with no length bytes between
them, then padding to a multiple of 4. Frame 23 is 92 bytes: server port 0x29cc,
1 user, the Login `trk-login`, the name `Lab Server`, and one group, `Lab,
Lab2`. <!-- [O] --> The client's Groups field is one text field, sent as group 0
as typed. The server does not send Comments, Address, or the password. <!-- [O]
--> Server 1.620 does not clear the padding: frame 255 is 86 bytes of header and
strings, then `12 22`. <!-- [O] -->

### Senders
<!-- [S server `FUN_08060e4c`, tracker `FUN_0804df70`] -->

Server 1.620 and Tracker 1.110 build the datagram in the same way. Each clears
the 64-byte header, and then sets the protocol, the version, the flags, the
server ID, the port, the users, and the lengths at 0x34 to 0x36 and 0x38 to
0x3d. So the bytes at 0x1c and 0x26 are always 0, and the strings of the lengths
at 0x33, 0x37, 0x3e, and 0x3f are always empty. <!-- [S server `FUN_08060e4c`,
tracker `FUN_0804df70`; O frames 23, 78, 255] --> Server 0.921 for Mac does the
same. <!-- [S server `FUN_10007e90`] -->

The fields come from different places in each sender:

- Server 1.620 sends its server ID, its port (settings +0x258), and its users.
  The server makes the server ID on its first run. <!-- [S server
  `FUN_080535b4`, `FUN_08060e4c`] --> It keeps the users XORed with 0x2ba9 in
  memory, and sends them plain. <!-- [S server `FUN_080528c8`, `FUN_0804a930`]
  -->
- Tracker 1.110 sends flags bit 0, its own server ID, its own port, and in
  `users` the number of servers that it lists (tracker +0x30, the same count as
  `servers` in [721 TrackerServ
  Statistics](messages/tracker.md#m721)). <!-- [S tracker `FUN_0804df70`,
  `FUN_0804b180`] --> A new tracker makes its server ID from three random words
  and saves it in `KDXTrackerServ.stg`. <!-- [S tracker `FUN_0804c7a8`] --> The
  name and the description are the tracker's own, from the general section of
  its settings. <!-- [S tracker `FUN_0804df70`] -->

Both take the Login and the six groups from the tracker entry, and send one
datagram for each entry that has an address. <!-- [S server `FUN_08060e4c`,
tracker `FUN_0804df70`] --> Tracker 1.110 adds `:10800` to an address without a
port, and sends again every 400000 ms while its Register with Trackers flag is
on. <!-- [S tracker `FUN_0804df70`, `FUN_0804e350`, `FUN_080a3090`] --> No
capture has a registration from a tracker yet.

Struct `Registration` (dynamic):<a id="sRegistration"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `char[4]` | `protocol` | not stored. `"%KDX"` (0x254b4458) <!-- [S tracker `FUN_0804c048`; O frame 23] --> |
| 0x04 | 2 | `u16` | `version` | not stored. 0x0010. The tracker drops any other value. <!-- [S tracker `FUN_0804c048`; O frame 23] --> |
| 0x06 | 2 | `u16` | `flags` | Bit 0 is set if the sender is a tracker. Server 1.620 sends 0, <!-- [O frames 23, 78] --> and Tracker 1.110 sends 1. <!-- [S tracker `FUN_0804df70`] --> |
| 0x08 | 4 | `u32` | `checksum` | not stored. See [Checksum](#checksum). |
| 0x0c | 12 | `u96` | `server_id` | Three random words that the sender makes on its first run and keeps in its settings. No tracker reads it. |
| 0x18 | 4 | `u32` | `server_port` | The sender's TCP port. Server 1.620 keeps it at settings +0x258, 10700 by default. |
| 0x1c | 8 | `u8[8]` | `ignored_1c` | Unused: 0 from every sender. |
| 0x24 | 2 | `u16` | `users` | The number of users logged in. A tracker sends the number of servers that it lists. |
| 0x26 | 13 | `u8[13]` | `ignored_26` | Unused: 0 from every sender. |
| 0x33 | 1 | `u8` | `ignored_33_len` |  |
| 0x34 | 1 | `u8` | `login_len` |  |
| 0x35 | 1 | `u8` | `name_len` |  |
| 0x36 | 1 | `u8` | `description_len` |  |
| 0x37 | 1 | `u8` | `ignored_37_len` |  |
| 0x38 | 6 | `u8[6]` | `groups_len` |  |
| 0x3e | 1 | `u8` | `ignored_3e_len` |  |
| 0x3f | 1 | `u8` | `ignored_3f_len` |  |
| 0x40 | `ignored_33_len` | `str` | `ignored_33` | Unused: empty from every sender. |
|  | `login_len` | `str` | `login` | The Login of the sender's tracker entry. The tracker skips it. |
|  | `name_len` | `str` | `name` | The server name. |
|  | `description_len` | `str` | `description` | The server description. |
|  | `ignored_37_len` | `str` | `ignored_37` | Unused: empty from every sender. |
|  | `groups_len` | `str[6]` | `groups` | The group names of the tracker entry. Server 1.620 sends its Groups field as group 0, as typed. |
|  | `ignored_3e_len` | `str` | `ignored_3e` | Unused: empty from every sender. |
|  | `ignored_3f_len` | `str` | `ignored_3f` | Unused: empty from every sender. |
|  | pad4 | `u8[]` | `padding` | The datagram is padded to a multiple of 4. Server 1.620 does not clear the padding. |

The strings follow in the order that the table shows.
<!-- [S tracker `FUN_0804c048`, `FUN_0804b960`, server `FUN_08060e4c`] -->

## Checksum

The checksum is CRC-32 with polynomial 0x04c11db7, MSB first (entry 1 of the
table is `0x04c11db7`), initial value 0xdeadbeef, and no final XOR. The sender
sets the checksum field to the bytes `ca d3 1e cc` (0xcc1ed3ca stored
little-endian), and computes the CRC over the padded datagram. Then it stores
the result in the field, big-endian. `kdx-proto` verifies this. <!-- [S server
`FUN_08060e4c`, server `FUN_0806fa28`, tracker `FUN_08067ee4`; O frames 23, 78,
255] --> With the placeholder stored big-endian, the checksum of frame 23 does
not match.

## What the tracker checks

The client's Edit Tracker dialog edits the server's tracker entry: Name,
Comments, Address, Login, Password, and up to six Groups. <!-- [S client
`FUN_0808b290`, `FUN_0808b4d4`] --> The server's settings store Name, Comments,
Address, Login, a 32-byte password key, an unused string, and the
groups. <!-- [S] --> The registration sends only the Login and the groups. No
password or key goes on the wire.

The tracker decrypts the datagram, and keeps it only if all of these are
true: <!-- [S tracker `FUN_0804c048`] -->

- The length is more than 0x40.
- The protocol is `%KDX`, and the version is 0x0010.
- The 13 length bytes at 0x33 to 0x3f are not all 0, and 0x40 plus their sum
  fits in the datagram.
- The checksum, computed over the received length, matches.

The tracker reads only the flags, the port, the users, the lengths, the name,
the description, and the groups. It steps over the Login, `ignored_33`, and
`ignored_37` by their lengths, and counts `ignored_3e` and `ignored_3f` only in
the length check. It never reads the server ID or the bytes at 0x1c and 0x26.
<!-- [S tracker `FUN_0804c048`, `FUN_0804b604`, `FUN_0804b960`] --> Tracker
1.110 for Windows reads the same fields. <!-- [S tracker `FUN_00402960`,
`FUN_00402040`, `FUN_00402330`] --> So no tracker that knows this format reads
the server ID. Only trackers receive the datagram, so the server ID probably has
no reader at all. <!-- [I] -->

## Tracker side

The tracker identifies each server by its source IP address and the port
field: <!-- [S tracker `FUN_0804b960`] -->

- A new server gets a new record, but only while the IP address has fewer than 5
  records. <!-- [S `FUN_0804b494`, `FUN_0804b604`] -->
- For a known server whose name, description, and group names have not changed,
  the tracker updates the users, flags, and last-seen time.
- If not, the tracker makes the record again from the datagram, and keeps its
  first-seen time. <!-- [S `FUN_0804b960`] -->
- A registration with an empty name makes no record, and removes a known
  one. <!-- [S `FUN_0804b604`] -->

The tracker cuts the name to 64 bytes, and keeps the whole description. It lists
the record in each of the record's groups that the tracker has, compared byte
for byte. <!-- [S `FUN_0806774c`] --> A group whose flag (+0x0c) is set takes
only records with flags bit 0 set. A record with no matching group goes into a
default group, <!-- [S `FUN_0804b604`] --> which is General: the tracker listed
`Lab, Lab2` there in frame 37. <!-- [O] --> After the tracker had a group `Lab`,
it listed the registration with group `Lab` (frame 255) in that group (frame
257). <!-- [O] -->

A new group list from [712 Set TrackerServ Settings](messages/tracker.md#m712)
removes all records. Frame 244 is an empty General, right after the group edit
in frame 240. <!-- [S `FUN_0804ab2c`; O frame 244] --> So frame 257 gives the
arrival time of frame 255, not of frame 23. <!-- [O] -->

The tracker removes records that it has not seen for more than 850 seconds
(0x352). The sweep runs from the [700 Get Tracker Group
List](messages/tracker.md#m700) handler, at most once every 600 seconds. Both
compare `time()` values, which count seconds, and a record's last-seen time is
also from `time()`. <!-- [S `FUN_0804abf4`, `FUN_0804b604`, `FUN_0804b960`,
`FUN_08085b84`, `FUN_080a2c94`] --> So a record can stay listed for up to about
1450 seconds after its last registration. <!-- [I] --> Tracker 0.902 has the same
sweep with the same values, in seconds from the Mac's `GetDateTime`. <!-- [S
tracker `FUN_100005f0`, tracker `FUN_10001250`] -->
