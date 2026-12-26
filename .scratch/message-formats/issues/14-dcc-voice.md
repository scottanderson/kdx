# Client-to-client (DCC) and voice: 117, 100/300 on DCC, 1000–1003

Status: done
Type: research
Targets: [117 SKPK](../../../docs/protocol/messages/session.md#m117),
[300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
on a DCC connection, [1000 to 1003](../../../docs/protocol/messages/voice.md)

Docs: `docs/protocol/dcc.md`. `captures/linux-dcc-voice-failed.pcapng` has
[117 SKPK](../../../docs/protocol/messages/session.md#m117),
[300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300),
and [1000 to 1002](../../../docs/protocol/messages/voice.md#m1000), but no
[1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003)
(`.scratch/capture-gaps/issues/07-dcc-voice.md`). Do
the static gaps here, and add what a capture must show to issue 07 rather
than a new capture-gaps issue.

## Gaps

- [x] Which side opens the primary connection, and from which UI action:
  the Connect dialog's Type "Client", or the member who joins a voice chat
  (`docs/protocol/dcc.md`, Primary connection).
- [x] [117 SKPK](../../../docs/protocol/messages/session.md#m117): 0x2a (2
  bytes) and 0x2c (4 bytes) are 0 in frames 22, 25,
  119, and 122; name them. Does the server name
  [117 SKPK](../../../docs/protocol/messages/session.md#m117) at all? The
  server's name table has it; its dispatcher ignores it.
- [x] [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
  on a DCC connection: "u32, 12 bytes, then the text". Name the u32 and the 12
  bytes, as for
  [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
  on a server (issue 06).
- [x] [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001):
  values besides 0 and 0x00640007.
- [x] [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002):
  0x00, 0xc bytes of 0; the codecs besides
  `ADPC`.
- [x] [1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003): confirm
  nothing precedes the ADPCM bytes.
- [x] Audit (01): no codec for
  [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001) or
  [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002)
  (`linux-dcc-voice-failed` 135, 136).

## Comments

2026-12-24: Done from the Client 1.620 beta 5 and Server 1.620 decompiles, with
the existing capture. Nothing is left that only a Windows or Mac build could
settle.

- [117 SKPK](../../../docs/protocol/messages/session.md#m117): the sender
  writes a u16 0 at 0x2a and a u32 0 at 0x2c, and the receiver reads nothing
  after 0x29, so both are unused (`Skpk::ignored`). The
  server's name table names the type "SKPK"; its dispatcher has no case for it.
- [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
  on DCC: the u32 is the peer's user ID, always 1, and the receiver drops the
  message otherwise; the 12 bytes are unused and 0. `PrivateMessage` keeps its
  field names, which issue 06 owns.
- [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001): the
  sender writes only 0 and 0x00640007 ("Voice controls not shown.", class
  0x64); a failed
  [1000 Start Voice](../../../docs/protocol/messages/voice.md#m1000) gets an
  8-byte error [1 Status](../../../docs/protocol/messages/status.md#m1)
  instead. The caller treats every value that is not 0 as a refusal.
- [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002):
  0x00 to 0x0b are unused and 0. Every client build with voice writes only
  `ADPC`, and the receiver reads only the sample rate and the buffer. The
  client sends it again when its user changes either during a call.
- [1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003): nothing
  precedes the ADPCM bytes. <!-- [S] --> A capture with working sound must
  still show it; `.scratch/capture-gaps/issues/07-dcc-voice.md` lists what
  to look for.
- New codecs `StartVoiceReply` and `VoiceFormat` re-encode frames 40, 135, 136,
  and 138 byte for byte, and `kdx-dissect --audit` covers them.
