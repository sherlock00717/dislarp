//! An Ogg muxer: writes an Ogg stream from packets, and plans the Ogg/Opus
//! header packets a Discord voice message needs (1 channel, 48000 Hz,
//! 32000 bit/s, as `docs/discord-voice-message.md` records).

use ogg::{PacketWriteEndInfo, PacketWriter};

/// One Ogg packet: its data and the absolute granule position (in the
/// codec's timebase) the packet ends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPacket {
    /// The packet's bytes.
    pub data: Vec<u8>,
    /// The absolute granule position, in the codec's timebase.
    pub absgp: u64,
}

impl OggPacket {
    /// A packet of `data` that ends on granule position `absgp`.
    pub fn new(data: Vec<u8>, absgp: u64) -> Self {
        Self { data, absgp }
    }
}

/// Muxes `packets` into an Ogg stream.
pub fn mux(packets: &[OggPacket]) -> Vec<u8> {
    let mut writer = PacketWriter::new(Vec::new());
    // RFC 7845: a nonzero serial number, and each of OpusHead and OpusTags
    // on its own page, with the first audio packet after them. opusinfo
    // rejects a page that carries OpusTags and audio together.
    let serial = 0x4449_534c;
    let last = packets.len().saturating_sub(1);
    for (i, packet) in packets.iter().enumerate() {
        let end = if i == last {
            PacketWriteEndInfo::EndStream
        } else if i < 2 {
            PacketWriteEndInfo::EndPage
        } else {
            PacketWriteEndInfo::NormalPacket
        };
        writer
            .write_packet(&packet.data[..], serial, end, packet.absgp)
            .expect("write Ogg packet");
    }
    writer.into_inner()
}

/// The Opus identification header packet (OpusHead) for a Discord voice
/// message: version 1, 1 channel, 48000 Hz, gain 0, channel mapping 0.
pub fn opus_head() -> Vec<u8> {
    // 312 samples is libopus's default 48 kHz encoder delay; an encoder
    // writes its own value through `opus_head_with_preskip`.
    opus_head_with_preskip(312)
}

/// The Opus identification header with the encoder's pre-skip, in samples
/// at 48 kHz.
pub fn opus_head_with_preskip(preskip: u16) -> Vec<u8> {
    let mut header = b"OpusHead".to_vec();
    header.extend_from_slice(&1u8.to_le_bytes()); // version
    header.extend_from_slice(&1u8.to_le_bytes()); // channels
    header.extend_from_slice(&preskip.to_le_bytes()); // preskip
    header.extend_from_slice(&48000u32.to_le_bytes()); // input sample rate
    header.extend_from_slice(&0i16.to_le_bytes()); // gain
    header.extend_from_slice(&0u8.to_le_bytes()); // channel mapping
    header
}

/// The Opus comment header packet (OpusTags).
pub fn opus_tags() -> Vec<u8> {
    let mut header = b"OpusTags".to_vec();
    header.extend_from_slice(&8u32.to_le_bytes()); // vendor length
    header.extend_from_slice(b"dislarp\0");
    header.extend_from_slice(&0u32.to_le_bytes()); // comment count
    header
}

/// Encodes `samples` into the Ogg packets a voice message's recording
/// file has: the planned OpusHead and OpusTags packets, then one packet
/// per Opus frame, each ending at the granule position of its last
/// sample.
///
/// `samples` are mono, 48 kHz, f32; only whole frames are encoded, so a
/// trailing partial frame is not. The Opus encoder is the libopus
/// already linked via `dislarp_discord::opus`.
#[cfg(feature = "discord")]
pub fn encode_recording(samples: &[f32]) -> anyhow::Result<Vec<OggPacket>> {
    use dislarp_discord::opus::{self, Encoder};
    // One frame: 20 ms at 48 kHz.
    const FRAME: usize = 960;
    // The most an Opus packet for 32 kbit/s can be: 20 ms is 80 bytes,
    // plus the packet's header.
    const MAX_PACKET: usize = 1500;
    let mut encoder = Encoder::new(1, opus::Application::Voice, 32_000)?;
    let preskip = encoder.lookahead()?;
    let mut packets = vec![
        OggPacket::new(opus_head_with_preskip(preskip), 0),
        OggPacket::new(opus_tags(), 0),
    ];
    let mut buffer = vec![0u8; MAX_PACKET];
    let mut absgp: u64 = 0;
    for frame in samples.chunks(FRAME) {
        if frame.len() < FRAME {
            break;
        }
        let size = encoder.encode_float(frame, &mut buffer)?;
        anyhow::ensure!(size > 0, "Opus made no packet for a frame");
        let data = buffer[..size].to_vec();
        absgp += frame.len() as u64;
        packets.push(OggPacket::new(data, absgp));
    }
    Ok(packets)
}

/// Muxes a recording, as [`encode_recording`] gives the packets, into
/// the Ogg file a voice message's recording is.
#[cfg(feature = "discord")]
pub fn mux_recording(samples: &[f32]) -> anyhow::Result<Vec<u8>> {
    let packets = encode_recording(samples)?;
    Ok(mux(&packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ogg::PacketReader;

    /// Reads all packets of an Ogg stream.
    fn read_packets(data: &[u8]) -> Vec<OggPacket> {
        let mut reader = PacketReader::new(std::io::Cursor::new(data.to_vec()));
        let mut packets = Vec::new();
        loop {
            match reader.read_packet() {
                Ok(Some(packet)) => {
                    let absgp = packet.absgp_page();
                    packets.push(OggPacket::new(packet.data, absgp));
                }
                Ok(None) => break,
                Err(error) => panic!("could not read Ogg packet: {error}"),
            }
        }
        packets
    }

    fn fixture_bytes() -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../testing/fixtures/voice-tone.ogg"),
        )
        .unwrap()
    }

    fn fixture_packets() -> Vec<OggPacket> {
        read_packets(&fixture_bytes())
    }

    fn data_sequences(packets: &[OggPacket]) -> Vec<&[u8]> {
        packets.iter().map(|packet| &packet.data[..]).collect()
    }

    #[test]
    fn muxes_the_fixture_to_itself() {
        // The muxed output is parsed with the ogg crate's PacketReader
        // (an independent reader from the muxer) and its packets are
        // compared with the fixture's.
        let packets = fixture_packets();
        let out = mux(&packets);
        let out_packets = read_packets(&out);
        assert_eq!(packets.len(), out_packets.len());
        assert_eq!(data_sequences(&packets), data_sequences(&out_packets));
    }

    #[test]
    fn muxes_planned_headers() {
        let packets = vec![
            OggPacket::new(opus_head(), 0),
            OggPacket::new(opus_tags(), 0),
        ];
        let out = mux(&packets);
        assert_eq!(packets, read_packets(&out));
    }

    #[test]
    fn planned_opus_head_and_tags() {
        // The standard 19-byte OpusHead: version 1, 1 channel,
        // 48000 Hz, gain 0, channel mapping 0.
        assert_eq!(opus_head(), {
            let mut expected = b"OpusHead".to_vec();
            expected.extend_from_slice(&1u8.to_le_bytes());
            expected.extend_from_slice(&1u8.to_le_bytes());
            expected.extend_from_slice(&312u16.to_le_bytes());
            expected.extend_from_slice(&48000u32.to_le_bytes());
            expected.extend_from_slice(&0i16.to_le_bytes());
            expected.extend_from_slice(&0u8.to_le_bytes());
            expected
        });
        // The 24-byte OpusTags: vendor "dislarp\0" (8 bytes).
        assert_eq!(opus_tags(), {
            let mut expected = b"OpusTags".to_vec();
            expected.extend_from_slice(&8u32.to_le_bytes());
            expected.extend_from_slice(b"dislarp\0");
            expected.extend_from_slice(&0u32.to_le_bytes());
            expected
        });
    }

    #[cfg(feature = "discord")]
    #[test]
    fn the_fixture_opens_as_sound() {
        // The fixture, read by the independent FFmpeg-based reader, has
        // the Discord voice message sound: 1 channel, 48000 Hz.
        let fixture_data = fixture_bytes();
        let fixture_file = crate::video::Video::open_sound(std::io::Cursor::new(&fixture_data))
            .expect("the fixture opens");
        assert_eq!(fixture_file.sound, Some((48000, 1)));
    }

    /// A mono 48 kHz tone, `seconds` long.
    fn tone(seconds: u64) -> Vec<f32> {
        (0..(seconds * 48_000) as usize)
            .map(|at| (at as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5)
            .collect()
    }

    #[cfg(feature = "discord")]
    #[test]
    fn encode_recording_gives_each_packet_its_end_granule() {
        // One second: 50 frames of 20 ms.
        let samples = tone(1);
        let packets = encode_recording(&samples).expect("encode a recording");
        assert_eq!(packets.len(), 2 + 48000 / 960);
        assert_eq!(packets[0].data, opus_head_with_preskip(312));
        assert_eq!(packets[1].data, opus_tags());
        for (index, packet) in packets.iter().enumerate().skip(2) {
            assert!(!packet.data.is_empty());
            assert_eq!(packet.absgp, ((index - 1) * 960) as u64);
        }
    }

    #[cfg(feature = "discord")]
    #[test]
    fn encode_recording_ignores_a_trailing_partial_frame() {
        // 1000 samples: one whole frame, the rest not.
        let samples = &tone(1)[..1000];
        let packets = encode_recording(samples).expect("encode a recording");
        assert_eq!(packets.len(), 3);
    }

    #[cfg(feature = "discord")]
    #[test]
    fn mux_recording_matches_the_encoded_packets() {
        // Muxing a recording gives the encoded packets back.
        let samples = tone(1);
        let packets = encode_recording(&samples).expect("encode a recording");
        let out = mux_recording(&samples).expect("mux a recording");
        let out_packets = read_packets(&out);
        assert_eq!(packets.len(), out_packets.len());
        assert_eq!(data_sequences(&packets), data_sequences(&out_packets));
    }

    #[cfg(feature = "discord")]
    #[test]
    fn mux_recording_opens_as_sound() {
        // A one-second tone: mux it as a recording and open it with the
        // independent FFmpeg-based reader, like the fixture test. This
        // needs the OpusHead alone on the first page.
        let samples = tone(1);
        let out = mux_recording(&samples).expect("mux a recording");
        let video = crate::video::Video::open_sound(std::io::Cursor::new(&out))
            .expect("the muxed recording opens");
        assert_eq!(video.sound, Some((48000, 1)));
    }
}
