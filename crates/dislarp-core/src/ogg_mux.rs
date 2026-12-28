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

/// The Opus comment header packet (OpusTags), with Vencord's vendor string
/// as the original VoiceMessages plugin writes it.
pub fn opus_tags() -> Vec<u8> {
    let vendor = b"Vencord";
    let mut header = b"OpusTags".to_vec();
    header.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    header.extend_from_slice(vendor);
    header.extend_from_slice(&0u32.to_le_bytes()); // comment count
    header
}

/// Encodes `samples` into the Ogg packets a voice message's recording
/// file has: the planned OpusHead and OpusTags packets, then one packet
/// per Opus frame, each ending at the granule position of its last
/// sample.
///
/// `samples` are mono, 48 kHz, f32. A trailing partial frame is kept: the
/// last frame is padded with silence and its granule position counts only
/// the samples that were really recorded, so up to 19 ms at the end aren't
/// lost as they were when only whole frames were encoded. The Opus encoder
/// is the libopus already linked via `dislarp_discord::opus`.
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
    let mut frame = vec![0f32; FRAME];
    for chunk in samples.chunks(FRAME) {
        frame.fill(0.0);
        frame[..chunk.len()].copy_from_slice(chunk);
        let size = encoder.encode_float(&frame, &mut buffer)?;
        anyhow::ensure!(size > 0, "Opus made no packet for a frame");
        let data = buffer[..size].to_vec();
        absgp += chunk.len() as u64;
        packets.push(OggPacket::new(data, absgp));
    }
    Ok(packets)
}

/// Remuxes the Opus packets of a WebM file (as Chromium's MediaRecorder
/// writes them) into Ogg/Opus, as Vencord's `webmToOgg.ts` does: reads the
/// EBML/SimpleBlocks and OpusHead, rebuilds the Ogg pages with OpusTags
/// carrying the "Vencord" vendor, and takes each packet's granule position
/// from its Opus TOC.
pub fn webm_to_ogg(webm: &[u8]) -> anyhow::Result<Vec<u8>> {
    const EBML_SEGMENT: u64 = 0x1853_8067;
    const EBML_TRACKS: u64 = 0x1654_AE6B;
    const EBML_TRACK_ENTRY: u64 = 0xAE;
    const EBML_CLUSTER: u64 = 0x1F43_B675;
    const EBML_TRACK_NUMBER: u64 = 0xD7;
    const EBML_CODEC_ID: u64 = 0x86;
    const EBML_CODEC_PRIVATE: u64 = 0x63A2;
    const EBML_SIMPLE_BLOCK: u64 = 0xA3;
    const MASTERS: [u64; 4] = [EBML_SEGMENT, EBML_TRACKS, EBML_TRACK_ENTRY, EBML_CLUSTER];
    let read_vint = |data: &[u8], at: &mut usize, keep_marker: bool| -> Option<u64> {
        let first = *data.get(*at)?;
        // An ID's length is one plus the leading zeros before its first set
        // bit; a size's is one plus the leading ones after its marker. Both
        // must be read separately: a 2-byte size starts with 0xC0.., which
        // has no leading zeros, so the ID rule would report 24 bytes.
        let length = if keep_marker {
            usize::try_from(first.leading_zeros()).ok()? + 1
        } else {
            let mut length = 1usize;
            let mut bit = 0x40u8;
            while first & bit != 0 && length < 8 {
                length += 1;
                bit >>= 1;
            }
            length
        };
        if length > 8 || *at + length > data.len() {
            return None;
        }
        let mut value = if keep_marker {
            u64::from(first)
        } else {
            u64::from(first & (0xFFu8 >> length.min(8)))
        };
        for i in 1..length {
            value = (value << 8) | u64::from(data[*at + i]);
        }
        *at += length;
        Some(value)
    };
    let mut opus_head: Option<Vec<u8>> = None;
    let mut audio_track: Option<u64> = None;
    let mut current_track: Option<u64> = None;
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut track_codec = String::new();
    let mut in_track = false;
    let mut at = 0usize;
    while at < webm.len() {
        let Some(id) = read_vint(webm, &mut at, true) else {
            break;
        };
        let Some(size) = read_vint(webm, &mut at, false) else {
            break;
        };
        if MASTERS.contains(&id) {
            if id == EBML_TRACK_ENTRY {
                in_track = true;
                current_track = None;
                track_codec.clear();
            } else if id == EBML_CLUSTER {
                in_track = false;
                if audio_track.is_none() && !track_codec.is_empty() {
                    audio_track = current_track;
                }
            }
            continue;
        }
        let end = at.saturating_add(usize::try_from(size).unwrap_or(usize::MAX));
        let Some(body) = webm.get(at..end.min(webm.len())) else {
            break;
        };
        at = end.min(webm.len()).max(at);
        match id {
            EBML_CODEC_PRIVATE => opus_head = Some(body.to_vec()),
            EBML_CODEC_ID => {
                if let Ok(text) = std::str::from_utf8(body) {
                    text.trim_end_matches('\0').clone_into(&mut track_codec);
                    if in_track && track_codec == "A_OPUS" {
                        audio_track = current_track;
                    }
                }
            }
            EBML_TRACK_NUMBER => {
                if in_track {
                    let mut p = 0;
                    current_track = read_vint(body, &mut p, false);
                }
            }
            EBML_SIMPLE_BLOCK => {
                let mut p = 0;
                let Some(track) = read_vint(body, &mut p, false) else {
                    continue;
                };
                if audio_track.is_some_and(|audio| track != audio) {
                    continue;
                }
                if p + 3 > body.len() {
                    continue;
                }
                let packet = &body[p + 3..];
                if !packet.is_empty() {
                    packets.push(packet.to_vec());
                }
            }
            _ => {}
        }
    }
    let head = opus_head.ok_or_else(|| anyhow::anyhow!("WebM file has no OpusHead"))?;
    if packets.is_empty() {
        anyhow::bail!("WebM file has no Opus audio packets");
    }
    let mut ogg = vec![OggPacket::new(head, 0), OggPacket::new(opus_tags(), 0)];
    let mut granule: u64 = 0;
    for packet in &packets {
        granule += opus_packet_samples(packet);
        ogg.push(OggPacket::new(packet.clone(), granule));
    }
    Ok(mux(&ogg))
}

/// The number of samples at 48 kHz one Opus packet carries, from its TOC
/// byte, as Vencord's `getOpusSampleCount` reads it.
fn opus_packet_samples(packet: &[u8]) -> u64 {
    let Some(&toc) = packet.first() else {
        return 0;
    };
    let config = toc >> 3;
    let frame_size: u64 = if config < 12 {
        [480, 960, 1920, 2880][usize::from(config & 3)]
    } else if config < 16 {
        [480, 960][usize::from(config & 1)]
    } else {
        [120, 240, 480, 960][usize::from(config & 3)]
    };
    let frames: u64 = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => u64::from(packet.get(1).copied().unwrap_or(0) & 0x3F),
    };
    frame_size * frames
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
        // The 23-byte OpusTags: vendor "Vencord" (7 bytes), as the original.
        assert_eq!(opus_tags(), {
            let mut expected = b"OpusTags".to_vec();
            expected.extend_from_slice(&7u32.to_le_bytes());
            expected.extend_from_slice(b"Vencord");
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
    fn encode_recording_keeps_a_trailing_partial_frame() {
        // 1000 samples: one whole frame and a partial frame that is padded
        // and kept, its granule counting only the 1000 samples recorded.
        let samples = &tone(1)[..1000];
        let packets = encode_recording(samples).expect("encode a recording");
        assert_eq!(packets.len(), 2 + 2);
        assert_eq!(packets[2].absgp, 960);
        assert_eq!(packets[3].absgp, 1000);
        assert!(!packets[3].data.is_empty());
    }

    /// A tiny EBML writer for a synthetic WebM with one Opus track.
    fn webm_with(opus_head: &[u8], packets: &[&[u8]]) -> Vec<u8> {
        fn vint_size(size: usize, out: &mut Vec<u8>) {
            // Standard EBML: `bytes` bytes, the first holding the marker and
            // `bytes - 1` leading ones, then the value's remaining bits.
            let mut bytes = 1usize;
            // A 1-byte size holds 0..=63 (the next length marker starts at
            // 0xC0); longer sizes hold 2^(7*bytes) - 1.
            let max = |bytes: usize| -> usize {
                if bytes == 1 {
                    63
                } else {
                    (1usize << (7 * bytes)) - 1
                }
            };
            while size > max(bytes) {
                bytes += 1;
            }
            let mut rest = size;
            let mut body = Vec::with_capacity(bytes - 1);
            for _ in 1..bytes {
                body.push((rest & 0xFF) as u8);
                rest >>= 8;
            }
            let first = (0xFFu8 << (8 - bytes)) | (rest as u8 & ((1 << (8 - bytes)) - 1) as u8);
            out.push(first);
            out.extend_from_slice(&body);
        }
        fn element(id: &[u8], body: &[u8], out: &mut Vec<u8>) {
            out.extend_from_slice(id);
            vint_size(body.len(), out);
            out.extend_from_slice(body);
        }
        fn track_entry(opus_head: &[u8], out: &mut Vec<u8>) {
            let mut body = Vec::new();
            element(&[0xD7], &[0x81], &mut body); // TrackNumber = 1
            element(&[0x86], b"A_OPUS", &mut body);
            element(&[0x63, 0xA2], opus_head, &mut body);
            element(&[0xAE], &body, out);
        }
        let mut tracks = Vec::new();
        // The Tracks master's id and size are written by element().
        track_entry(opus_head, &mut tracks);
        let mut cluster = Vec::new();
        for (index, packet) in packets.iter().enumerate() {
            let mut body = vec![0x81, 0x00, 0x00, 0x80]; // track 1, timecode 0, flags
            let _ = index;
            body.extend_from_slice(packet);
            element(&[0xA3], &body, &mut cluster);
        }
        let mut tracks_el = Vec::new();
        element(&[0x16, 0x54, 0xAE, 0x6B], &tracks, &mut tracks_el);
        let mut cluster_el = Vec::new();
        element(&[0x1F, 0x43, 0xB6, 0x75], &cluster, &mut cluster_el);
        let mut segment_body = tracks_el;
        segment_body.extend_from_slice(&cluster_el);
        let mut out = Vec::new();
        element(&[0x18, 0x53, 0x80, 0x67], &segment_body, &mut out);
        out
    }

    #[test]
    fn webm_opus_remuxes_to_ogg_with_vencord_tags_and_toc_granules() {
        let head = opus_head_with_preskip(312);
        // Two 20 ms SILK packets (TOC config 0, frame count 1 => 480 samples)
        // and one CELT 20 ms packet (config 31 => 960 samples).
        let p0: &[u8] = &[0x00, 0x01];
        let p1: &[u8] = &[0x00, 0x02];
        let p2: &[u8] = &[0xF8, 0x03];
        let packets = [p0, p1, p2];
        let webm = webm_with(&head, &packets);
        let ogg = webm_to_ogg(&webm).expect("remux");
        let out = read_packets(&ogg);
        assert_eq!(out.len(), 2 + packets.len());
        assert_eq!(out[0].data, head);
        assert_eq!(out[1].data, opus_tags());
        assert_eq!(out[2].data, packets[0]);
        // Each packet's TOC says its samples; the page ends at the sum.
        assert_eq!(opus_packet_samples(p0), 480);
        assert_eq!(opus_packet_samples(p1), 480);
        assert_eq!(opus_packet_samples(p2), 960);
        assert_eq!(out[4].absgp, 480 + 480 + 960);
    }

    #[test]
    fn webm_sizes_larger_than_a_byte_are_read() {
        // A 300-byte SimpleBlock forces EBML sizes of two bytes (0xC0..),
        // which the ID length rule alone would misread. The packet is still
        // a valid TOC/payload for the muxer, which only copies it.
        let head = opus_head_with_preskip(312);
        let mut packet = vec![0x00u8];
        packet.extend(std::iter::repeat_n(0x11u8, 299));
        let packet: &[u8] = &packet;
        let webm = webm_with(&head, &[packet]);
        let ogg = webm_to_ogg(&webm).expect("remux a WebM with large elements");
        let out = read_packets(&ogg);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].data, head);
        assert_eq!(out[1].data, opus_tags());
        assert_eq!(out[2].data, packet);
        assert_eq!(out[2].absgp, 480);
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
