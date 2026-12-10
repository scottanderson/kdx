# Audit which captured payloads the codecs reproduce

Status: done
Type: task
Targets: every message type in `captures/*.pcapng`

The doc tables can look complete while a `kdx-proto` decoder drops bytes.
Find those cases mechanically, so issues 02–14 can't miss them.

Write a test (or a `kdx-dissect` mode) that, for every message in every
capture:

- decodes the payload with the `kdx-proto` type for its message type;
- re-encodes it and compares with the payload byte for byte;
- reports the types it has no codec for, and the frames whose bytes don't
  come back.

As of 2026-10-13, `kdx-dissect` prints no decoded form for these captured
types, though some have empty payloads:
[108 Ping](../../../docs/protocol/messages/session.md#m108),
[109 Pong](../../../docs/protocol/messages/session.md#m109),
[112 (unnamed)](../../../docs/protocol/messages/session.md#m112),
[113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113),
[115 Get My Address](../../../docs/protocol/messages/session.md#m115),
[140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140),
[141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141),
[142 Get Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m142),
[170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170),
[173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173),
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175),
[180 Server History Join](../../../docs/protocol/messages/administration.md#m180),
[182 Server History Leave](../../../docs/protocol/messages/administration.md#m182),
[200 Create Private Chat](../../../docs/protocol/messages/chat.md#m200),
[213 Must Join Chat](../../../docs/protocol/messages/chat.md#m213),
[214 Get Chat List](../../../docs/protocol/messages/chat.md#m214),
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223),
[414 Download File (D)](../../../docs/protocol/messages/files.md#m414),
[417 Upload File (D)](../../../docs/protocol/messages/files.md#m417),
[418 Upload File (C)](../../../docs/protocol/messages/files.md#m418),
[421 Empty Trash](../../../docs/protocol/messages/files.md#m421),
[505 Get Account Class List](../../../docs/protocol/messages/accounts.md#m505),
[512 Get Account List](../../../docs/protocol/messages/accounts.md#m512),
[551 Change Own Password Done](../../../docs/protocol/messages/accounts.md#m551),
[605 Get Newsgroup List](../../../docs/protocol/messages/news.md#m605),
[700 Get Tracker Group List](../../../docs/protocol/messages/tracker.md#m700),
[710 Get TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m710),
[713 Set TrackerServ Settings Done](../../../docs/protocol/messages/tracker.md#m713),
[720 Get TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m720),
[800 Open Process Monitor](../../../docs/protocol/messages/processes.md#m800),
[801 Close Process Monitor](../../../docs/protocol/messages/processes.md#m801),
[802 Get Process List](../../../docs/protocol/messages/processes.md#m802), and
[900 to 905](../../../docs/protocol/messages/view-display.md). Some of them
have a codec in `kdx-proto` that `kdx-dissect` doesn't call.

## Gaps

- [x] The list of types with no codec, by issue number of this effort.
- [x] The list of decoders that dropped bytes, with the bytes they drop.
- [x] Keep every dropped byte in the decoded type, so each payload comes
  back byte for byte.
- [x] Store the header gaps that every other codec wrote as zeros, and the
  padding of list records, so a nonzero byte there comes back too.
- [x] Bytes after the last string or record of a payload: `msg::Decoded<T>`
  keeps them beside the value and writes them back, so the message types stay
  limited to their wire fields. `--audit` reports them as `trailing`.
- [ ] `Decoded` needs the payload to start with the value's encoding. A tail
  that begins inside a record's padding gains zeros, since the types that
  keep their padding pad the result to 4, and
  [401 File List](../../../docs/protocol/messages/files.md#m401),
  [453 File Search (R)](../../../docs/protocol/messages/files.md#m453), and
  [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703)
  encode no records as an empty payload, so a bare zero count comes back empty.
- [x] Add each finding to the issue for its area as a new gap.
- [x] The type catalog (now `docs/protocol/messages/README.md`) has no rows for
  [4000 Open Window](../../../docs/protocol/messages/gconsole.md#m4000),
  [4001 Draw](../../../docs/protocol/messages/gconsole.md#m4001),
  [4200 Key](../../../docs/protocol/messages/gconsole.md#m4200), and
  [4201 Mouse](../../../docs/protocol/messages/gconsole.md#m4201). Their layouts
  are in `docs/protocol/messages/gconsole.md`.

Done when the test runs in `cargo test`, no payload comes back different,
and every missing codec is recorded in an issue here.

## Comments

2026-10-14: `kdx-dissect --audit` decodes each payload with its `kdx-proto`
type, encodes it again, and prints `~ no codec`, or `~ mismatch` with the first
differing offset and a note when the lengths differ. Empty payloads with no
codec are not flagged. `crates/kdx-dissect/tests/captures.rs` runs it over every
capture and pins the findings in `NO_CODEC`, so a fixed or new gap fails
the test until the list changes.

No codec, by issue:

| Issue | Types |
|---|---|
| 12 | [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902), [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903), [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904), [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905) |
| 14 | [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001), [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002) |

Mismatches found on 2026-10-14, by issue (each issue gives the frames), all
fixed the same day:

| Issue | Type | Bytes |
|---|---|---|
| 02 | [102 User Changed](../../../docs/protocol/messages/session.md#m102), [103 User Joined](../../../docs/protocol/messages/session.md#m103) | 1 to 3 trailing zero bytes after the record |
| 04 | [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143) | non-zero bytes in the last 2 |
| 06 | [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209) | 4 bytes after the topic (`probe` 73) |
| 07 | [410 File/Folder Info](../../../docs/protocol/messages/files.md#m410) | 0x37 |
| 07 | [415 Upload File](../../../docs/protocol/messages/files.md#m415) | two times at 0x18 and 0x20, and 0x33 |
| 08 | [503 Account Class Info](../../../docs/protocol/messages/accounts.md#m503) | the editor login at 0x36; non-zero bytes in the last 3 |
| 08 | [513 Account List](../../../docs/protocol/messages/accounts.md#m513) | 0x97 |
| 09 | [608 News Messages](../../../docs/protocol/messages/news.md#m608), [610 News Message](../../../docs/protocol/messages/news.md#m610) | non-zero bytes after strings |
| 09 | [611 Post News Message](../../../docs/protocol/messages/news.md#m611) | the encoder pads to 4; the client doesn't |
| 10 | [803 Process List](../../../docs/protocol/messages/processes.md#m803) | 0x1dc |
| 11 | [1100 Create Folder Access](../../../docs/protocol/messages/folder-access.md#m1100), [1104 Folder Access Info](../../../docs/protocol/messages/folder-access.md#m1104) | 0xc1, in the last 3 |

The spec's never-captured list had
[117 SKPK](../../../docs/protocol/messages/session.md#m117),
[1000 to 1002](../../../docs/protocol/messages/voice.md#m1000), and
[108 Ping](../../../docs/protocol/messages/session.md#m108) and
[109 Pong](../../../docs/protocol/messages/session.md#m109) from a GUI client,
all in `linux-dcc-voice-failed`, and said
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223) was
captured only empty, but frames 109 and 155 there hold addresses. The list is
fixed.

2026-10-14: Data must round trip losslessly, so a difference is a codec bug,
never an accepted category, and the audit no longer masks padding before
comparing. Each type in the table above now stores its padding and unknown bytes
and writes them back, `NO_CODEC` lists only `no codec` types, and
`crates/kdx-proto/tests/round_trip.rs` re-encodes the fixtures' payloads of
those types. [401 File List](../../../docs/protocol/messages/files.md#m401) and
[510 Account Info](../../../docs/protocol/messages/accounts.md#m510), whose
padding the audit used to mask, keep it too. What the stored bytes mean stays
open in each issue.

2026-10-14: The audit only sees the bytes the captures hold, so it missed
header gaps that happen to be zero. Every codec in `kdx-proto/src/msg` now
stores those gaps as `unknown_*` fields and each list record's padding, with
zero defaults so new messages encode as before.
[181 Server History Join (R)](../../../docs/protocol/messages/administration.md#m181)
has a `HistoryList` type for its leading u32. A
[4001 Draw](../../../docs/protocol/messages/gconsole.md#m4001) record whose
length isn't its kind's decodes as `Other`, and `Draw::padding` keeps each
record's padding.
[105 Server Info](../../../docs/protocol/messages/session.md#m105)'s u16 at 0x2a
and 0x46 are stored as read. `crates/kdx-proto/tests/round_trip.rs` sets every
gap of each codec to nonzero bytes in a synthetic payload and checks it comes
back.

2026-10-14: `msg::Decoded<T>` pairs a value with the bytes after its encoding,
found by re-encoding and taking what follows. `--audit` prints `~ trailing`
for a payload that has them and `~ mismatch` only when the encoding differs.
`crates/kdx-proto/tests/round_trip.rs` appends bytes to a payload of each
single-message type and list that has strings or records.
