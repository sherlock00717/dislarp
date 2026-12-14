# Discord voice message requirements

What a voice message has to be, from the official Discord developer docs.

## Verified

- A voice message is a message with the `IS_VOICE_MESSAGE` flag, `1 << 13`
  (8192). Verified against the Message Resource's message flags table and
  the Create Message request's `flags` param, which only allows `SUPPRESS_EMBEDS`,
  `SUPPRESS_NOTIFICATIONS`, `IS_VOICE_MESSAGE` and `IS_COMPONENTS_V2`.
- They cannot be edited.
- Only a single audio attachment is allowed. No content, stickers, etc.
- The attachment's `Content-Type` must begin with `audio/`.
- The attachment has additional fields: `duration_secs` (float) and
  `waveform` (base64 encoded bytearray). The Attachment Request Structure
  says `duration_secs` is required for voice messages and `waveform` too.
- The waveform is a preview of the entire voice message, with 1 byte per
  datapoint, base64 encoded. Clients sample the recording at most once per
  100 milliseconds, but will downsample so that no more than 256 datapoints
  are in the waveform.
- As of 2023-04-14, clients upload a 1 channel, 48000 Hz, 32kbps Opus stream
  in an OGG container.
- The encoding, and the waveform details, are an implementation detail and
  may change without warning or documentation.

## Unverified

- Whether the per-file upload size limit applies specifically to voice
  messages. The Uploading Files docs say the limit applies to each file in a
  request, the default being 20 MiB for all users, but higher for users with
  Nitro or a server's Boost tier.
