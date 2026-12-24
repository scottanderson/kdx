# Voice messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [1000 to 1003](#m1000) carry voice between two clients on a DCC
connection. [dcc.md](../dcc.md#voice) gives the sequence.

## <a id="m1000"></a>1000 Start Voice

Initiator: Client (to client). <!-- [S `FUN_0808f1ac`] --> Only the client
handles it, and only on DCC. <!-- [S `FUN_08094074`] --> Part of the [voice call
sequence](../dcc.md#voice).

No payload.

The caller sends it on the secondary connection, after the login.

## <a id="m1001"></a>1001 Start Voice (R)

Initiator: Client (to client). <!-- [S `FUN_08094074`] --> Part of the [voice
call sequence](../dcc.md#voice).

This is the reply to [1000 Start Voice](#m1000):

Struct `StartVoiceReply` (4 bytes):<a id="sStartVoiceReply"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `result` | See below. |

The peer sends one of two values: <!-- [S `FUN_08094074`] -->

- 0x00640007 if its Voice Controls window is not open. The client's error
  text for this code is "Voice controls not shown." <!-- [S `FUN_0804c550`] -->
- 0 if the window is open. The peer's own [1002 Set Voice Format](#m1002)
  follows.

If the peer cannot handle [1000 Start Voice](#m1000), it sends an error
[1 Status](status.md#m1) in place of this reply. That occurs when the connection
already carries a call, or when it is not a voice connection. <!-- [S
`FUN_08094074`, `FUN_0808f1ac`] -->

If the value is 0, the caller sends its own [1002 Set Voice Format](#m1002). If
not, it shows "The remote user does not have his/her Voice Controls window
open." and closes the connection. So the caller treats every value that is not
0 as a refusal. A reply shorter than 4 bytes is an error. <!-- [S
`FUN_08094218`] -->

## <a id="m1002"></a>1002 Set Voice Format

Initiator: Client (to client). <!-- [S `FUN_08093ae0`, `FUN_080943a0`] --> Part
of the [voice call sequence](../dcc.md#voice).

Struct `VoiceFormat` (24 bytes):<a id="sVoiceFormat"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 12 | `u8[12]` | `ignored_00` | Unused. 0 as sent. |
| 0x0c | 4 | `u32` | `sample_rate` | Hz |
| 0x10 | 4 | `char[4]` | `codec` | `ADPC`. The receiver does not read it. |
| 0x14 | 2 | `u16` | `buffer_ms` | In ms. |
| 0x16 | 1 | `u8` | `channels` | 1. The receiver does not read it. |
| 0x17 | 1 | `u8` | `bits_per_sample` | 16. The receiver does not read it. |

The sender fills the fields from its voice settings, and writes the constants
for the rest. <!-- [S `FUN_08093ae0`] --> The sample rate comes from a 16-bit
setting, so the high 16 bits are always 0. The client compares that setting with
44100, and probably records at that rate and converts down from it. <!-- [S
`FUN_080946a8`; I] -->

Each client build with voice that has a Ghidra project writes `ADPC` and
nothing else: Client 1.110 to 1.600 for Windows, and both Linux betas. Each has
its own builder like `FUN_08093ae0`. <!-- [S] --> So there is no other codec.

The receiver reads only `sample_rate` and `buffer_ms`. <!-- [S `FUN_080943a0`]
--> It ignores a payload shorter than 0x18 bytes. It divides `buffer_ms` by 10,
clamps the result to 35 to 500, and plays the audio in blocks of that many ms of
16-bit samples, rounded up to 0x20 bytes. When the sample rate changes, it opens
its sound output again at the new rate. A [1002 Set Voice Format](#m1002) that
comes before the call starts is an error.

A client sends [1002 Set Voice Format](#m1002) once at the start of the call.
It sends it again on each voice connection when its user changes the sample
rate or the buffer during the call. <!-- [S `FUN_08092748`, `FUN_0809280c`,
`FUN_080935b4`] -->

Both sides sent 11025 Hz (0x2b11), `ADPC`, 500 ms (0x01f4), 1 channel, and 16
bits. <!-- [O `captures/linux-dcc-voice-failed.pcapng` frames 136, 138] -->

## <a id="m1003"></a>1003 Voice Data

Initiator: Client (to client). <!-- [S `FUN_08093670`, `FUN_0809455c`,
`FUN_080e15e4`] --> Part of the [voice call sequence](../dcc.md#voice).

Struct `VoiceData` (dynamic):<a id="sVoiceData"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `audio` | IMA ADPCM |

The payload is IMA ADPCM, with two samples in each byte, high nibble first.
Nothing comes before the first sample: the sender gives the encoder's output to
the connection as it is, and the receiver gives the payload to the decoder from
its first byte. <!-- [S `FUN_080946a8`, `FUN_08093670`, `FUN_0809455c`] --> The
encoder and the decoder start again from zero for each message. The decoder
gives signed 16-bit samples, big-endian, four times the size of the payload.

The sender drops a block of audio while more than 0x100000 bytes wait in its
send queue. <!-- [S `FUN_08093670`] --> It also sends nothing for a block whose
mean level is below the threshold in its voice settings. <!-- [S
`FUN_080946a8`, `FUN_080948ac`] -->
