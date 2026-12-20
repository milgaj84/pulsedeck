//! HLS playlist parsing (RFC 8216). Pure: no I/O, no clock.
//!
//! Only what PulseDeck needs for audio-only radio streams is understood.
//! Encryption it cannot undo and video-only variants are rejected with an
//! error whose text says "not supported", so the app can stop reconnecting
//! instead of retrying something that can never work.

use reqwest::Url;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HlsError {
    /// Protected by DRM (FairPlay, Widevine, PlayReady): no plain key exists.
    Drm,
    /// An encryption method PulseDeck cannot undo (SAMPLE-AES-CTR, ...).
    UnsupportedEncryption(String),
    /// A segment could not be decrypted (wrong key or IV, damaged data).
    Decrypt(&'static str),
    VideoOnly,
    /// Audio variants exist but none uses a codec we can decode.
    UnsupportedCodec(String),
    NoAudioVariant,
    Malformed(&'static str),
}

impl fmt::Display for HlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Drm => write!(
                f,
                "HLS: DRM-protected streams (FairPlay, Widevine, PlayReady) are not supported"
            ),
            Self::UnsupportedEncryption(method) => {
                write!(f, "HLS: {method} encryption is not supported")
            }
            Self::Decrypt(why) => write!(f, "HLS: could not decrypt a segment ({why})"),
            Self::VideoOnly => write!(f, "HLS: video-only streams are not supported"),
            Self::UnsupportedCodec(codec) => {
                write!(f, "HLS: {codec} audio is not supported")
            }
            Self::NoAudioVariant => write!(f, "HLS: no audio stream found, not supported"),
            Self::Malformed(why) => write!(f, "HLS: malformed data ({why})"),
        }
    }
}

impl std::error::Error for HlsError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variant {
    pub uri: Url,
    pub bandwidth: u64,
    pub codecs: Option<String>,
}

/// An `#EXT-X-MEDIA:TYPE=AUDIO` rendition that has its own playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rendition {
    pub uri: Url,
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Master {
    pub variants: Vec<Variant>,
    pub renditions: Vec<Rendition>,
}

/// How a segment is encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyMethod {
    /// The whole segment is AES-128-CBC encrypted.
    Aes128,
    /// Only the audio samples are encrypted (Apple's "SAMPLE-AES").
    SampleAes,
}

/// The key a segment is encrypted with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SegmentKey {
    pub method: KeyMethod,
    pub uri: Url,
    /// Explicit `IV` attribute; otherwise the segment's sequence number is used.
    pub iv: Option<[u8; 16]>,
}

/// A part of a resource, from `#EXT-X-BYTERANGE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ByteRange {
    pub offset: u64,
    pub length: u64,
}

/// The media initialization section fragmented MP4 segments need
/// (`#EXT-X-MAP`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapRef {
    pub uri: Url,
    pub range: Option<ByteRange>,
    /// The key in effect where the tag appears, if the section is encrypted.
    pub key: Option<SegmentKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Segment {
    /// Media sequence number (`EXT-X-MEDIA-SEQUENCE` + index).
    pub seq: u64,
    pub uri: Url,
    /// Only this part of the resource is the segment.
    pub range: Option<ByteRange>,
    /// A discontinuity precedes this segment.
    pub discontinuity: bool,
    /// Set when the segment is encrypted.
    pub key: Option<SegmentKey>,
    /// Set for fragmented MP4: the init section the segment is read with.
    pub map: Option<Arc<MapRef>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MediaPlaylist {
    pub target_duration: Duration,
    pub end_list: bool,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Playlist {
    Master(Master),
    Media(MediaPlaylist),
}

/// Parse an attribute list such as `BANDWIDTH=64000,CODECS="mp4a.40.2"`.
/// Keys are upper-cased; quotes around values are removed.
fn parse_attributes(list: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    let mut flush = |current: &mut String| {
        if let Some((key, value)) = current.split_once('=') {
            attrs.push((
                key.trim().to_ascii_uppercase(),
                value.trim().trim_matches('"').to_string(),
            ));
        }
        current.clear();
    };

    for ch in list.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ',' if !in_quotes => flush(&mut current),
            _ => current.push(ch),
        }
    }
    flush(&mut current);
    attrs
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn resolve(base: &Url, uri: &str) -> Result<Url, HlsError> {
    base.join(uri)
        .map_err(|_| HlsError::Malformed("invalid URI"))
}

/// `length[@offset]`. Without an offset the range follows the previous one.
fn parse_byte_range(value: &str, previous_end: u64) -> Result<ByteRange, HlsError> {
    const BAD: HlsError = HlsError::Malformed("invalid byte range");
    let (length, offset) = match value.trim().split_once('@') {
        Some((length, offset)) => (length, Some(offset)),
        None => (value.trim(), None),
    };
    let length: u64 = length.trim().parse().map_err(|_| BAD)?;
    let offset = match offset {
        Some(offset) => offset.trim().parse().map_err(|_| BAD)?,
        None => previous_end,
    };
    if length == 0 || offset.checked_add(length).is_none() {
        return Err(BAD);
    }
    Ok(ByteRange { offset, length })
}

/// Parse a playlist body fetched from `base` (the final URL after redirects).
pub(crate) fn parse(text: &str, base: &Url) -> Result<Playlist, HlsError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());

    if lines.next() != Some("#EXTM3U") {
        return Err(HlsError::Malformed("missing #EXTM3U"));
    }
    let lines: Vec<&str> = lines.collect();

    if lines
        .iter()
        .any(|line| line.starts_with("#EXT-X-STREAM-INF"))
    {
        parse_master(&lines, base).map(Playlist::Master)
    } else {
        parse_media(&lines, base).map(Playlist::Media)
    }
}

fn parse_master(lines: &[&str], base: &Url) -> Result<Master, HlsError> {
    let mut variants = Vec::new();
    let mut renditions = Vec::new();
    let mut pending: Option<Vec<(String, String)>> = None;

    for line in lines {
        if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            pending = Some(parse_attributes(rest));
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_attributes(rest);
            if attr(&attrs, "TYPE") == Some("AUDIO") {
                if let Some(uri) = attr(&attrs, "URI") {
                    renditions.push(Rendition {
                        uri: resolve(base, uri)?,
                        default: attr(&attrs, "DEFAULT") == Some("YES"),
                    });
                }
            }
        } else if !line.starts_with('#') {
            if let Some(attrs) = pending.take() {
                variants.push(Variant {
                    uri: resolve(base, line)?,
                    bandwidth: attr(&attrs, "BANDWIDTH")
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(u64::MAX),
                    codecs: attr(&attrs, "CODECS").map(str::to_string),
                });
            }
        }
    }

    Ok(Master {
        variants,
        renditions,
    })
}

fn parse_media(lines: &[&str], base: &Url) -> Result<MediaPlaylist, HlsError> {
    let mut target_duration = None;
    let mut media_sequence = 0u64;
    let mut end_list = false;

    // First pass: header tags (their position relative to segments is irrelevant
    // for the values we use).
    for line in lines {
        if let Some(value) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            target_duration = value.trim().parse::<u64>().ok();
        } else if let Some(value) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media_sequence = value.trim().parse().unwrap_or(0);
        } else if *line == "#EXT-X-ENDLIST" {
            end_list = true;
        }
    }

    let target_duration = target_duration
        .filter(|seconds| *seconds > 0)
        .ok_or(HlsError::Malformed("missing #EXT-X-TARGETDURATION"))?;

    let mut segments = Vec::new();
    let mut discontinuity = false;
    // Adjacent `EXT-X-KEY` tags form one group (an identity key next to DRM
    // ones, say); a group applies to every following segment until the next.
    let mut key_group: Vec<KeyTag> = Vec::new();
    let mut previous_was_key = false;
    let mut map: Option<Arc<MapRef>> = None;
    let mut pending_range: Option<&str> = None;
    // Where the previous byte range ended, for a range written without an offset.
    let mut range_end = 0u64;

    for line in lines {
        if *line == "#EXT-X-DISCONTINUITY" {
            discontinuity = true;
        } else if let Some(value) = line.strip_prefix("#EXT-X-KEY:") {
            if !previous_was_key {
                key_group.clear();
            }
            key_group.push(parse_key(value, base)?);
            previous_was_key = true;
            continue;
        } else if let Some(value) = line.strip_prefix("#EXT-X-MAP:") {
            // A map applies to every following segment until the next map tag.
            let attrs = parse_attributes(value);
            let uri = attr(&attrs, "URI").ok_or(HlsError::Malformed("map without a URI"))?;
            let range = attr(&attrs, "BYTERANGE")
                .map(|value| parse_byte_range(value, 0))
                .transpose()?;
            map = Some(Arc::new(MapRef {
                uri: resolve(base, uri)?,
                range,
                key: effective_key(&key_group)?,
            }));
        } else if let Some(value) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            pending_range = Some(value);
        } else if !line.starts_with('#') {
            let range = pending_range
                .take()
                .map(|value| parse_byte_range(value, range_end))
                .transpose()?;
            if let Some(range) = range {
                range_end = range.offset + range.length;
            }
            segments.push(Segment {
                seq: media_sequence.saturating_add(segments.len() as u64),
                uri: resolve(base, line)?,
                range,
                discontinuity: std::mem::take(&mut discontinuity),
                key: effective_key(&key_group)?,
                map: map.clone(),
            });
        }
        previous_was_key = false;
    }

    Ok(MediaPlaylist {
        target_duration: Duration::from_secs(target_duration),
        end_list,
        segments,
    })
}

/// One `#EXT-X-KEY` tag.
#[derive(Debug, Clone, PartialEq, Eq)]
enum KeyTag {
    /// `METHOD=NONE`.
    None,
    /// A key PulseDeck can use: AES-128 or SAMPLE-AES with the plain
    /// "identity" key format.
    Usable(SegmentKey),
    /// A DRM key format (FairPlay, Widevine, PlayReady, ...).
    Drm,
    /// A method PulseDeck cannot undo.
    Unsupported(String),
}

fn parse_key(attributes: &str, base: &Url) -> Result<KeyTag, HlsError> {
    let attrs = parse_attributes(attributes);
    let method = attr(&attrs, "METHOD").ok_or(HlsError::Malformed("key without a METHOD"))?;
    if method == "NONE" {
        return Ok(KeyTag::None);
    }
    // Only the plain "identity" key format; anything else is DRM.
    if attr(&attrs, "KEYFORMAT").is_some_and(|format| format != "identity") {
        return Ok(KeyTag::Drm);
    }
    let method = match method {
        "AES-128" => KeyMethod::Aes128,
        "SAMPLE-AES" => KeyMethod::SampleAes,
        other => return Ok(KeyTag::Unsupported(other.to_string())),
    };
    let uri = attr(&attrs, "URI").ok_or(HlsError::Malformed(match method {
        KeyMethod::Aes128 => "AES-128 key without a URI",
        KeyMethod::SampleAes => "SAMPLE-AES key without a URI",
    }))?;
    let iv = attr(&attrs, "IV").map(parse_iv).transpose()?;
    let uri = resolve(base, uri)?;
    // FairPlay keys are named `skd://...`; there is nothing to download.
    if uri.scheme() == "skd" {
        return Ok(KeyTag::Drm);
    }
    Ok(KeyTag::Usable(SegmentKey { method, uri, iv }))
}

/// The key a group of adjacent key tags asks segments to be decrypted with.
/// A usable key wins over DRM alternatives listed beside it.
fn effective_key(group: &[KeyTag]) -> Result<Option<SegmentKey>, HlsError> {
    if let Some(key) = group.iter().find_map(|tag| match tag {
        KeyTag::Usable(key) => Some(key.clone()),
        _ => None,
    }) {
        return Ok(Some(key));
    }
    if group.contains(&KeyTag::Drm) {
        return Err(HlsError::Drm);
    }
    if let Some(KeyTag::Unsupported(method)) = group
        .iter()
        .find(|tag| matches!(tag, KeyTag::Unsupported(_)))
    {
        return Err(HlsError::UnsupportedEncryption(method.clone()));
    }
    Ok(None)
}

/// `IV=0x...`: up to 32 hex digits, left-padded with zeros to 128 bits.
fn parse_iv(value: &str) -> Result<[u8; 16], HlsError> {
    let digits = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .ok_or(HlsError::Malformed("IV without a 0x prefix"))?;
    if digits.is_empty() || digits.len() > 32 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(HlsError::Malformed("invalid IV"));
    }
    let padded = format!("{digits:0>32}");
    let mut iv = [0u8; 16];
    for (index, byte) in iv.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&padded[index * 2..index * 2 + 2], 16)
            .map_err(|_| HlsError::Malformed("invalid IV"))?;
    }
    Ok(iv)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodecClass {
    /// AAC (LC, HE-AAC, HE-AAC v2) or MP3.
    Good,
    /// Opus (in fragmented MP4).
    Opus,
    /// AC-3 or E-AC-3.
    Dolby,
    Video,
    /// Audio we cannot decode.
    Other,
}

fn classify_codecs(codecs: &str) -> CodecClass {
    let mut class = CodecClass::Good;
    for codec in codecs.split(',').map(|c| c.trim().to_ascii_lowercase()) {
        let this = if ["avc", "hvc", "hev", "vp0", "av01", "dvh"]
            .iter()
            .any(|prefix| codec.starts_with(prefix))
        {
            CodecClass::Video
        } else if codec == "mp3"
            || codec == "mp4a.40.34"
            || codec == "mp4a.6b"
            || codec == "mp4a.69"
        {
            CodecClass::Good
        } else if codec == "opus" || codec == "mp4a.ad" {
            CodecClass::Opus
        } else if ["ac-3", "ec-3", "mp4a.a5", "mp4a.a6"].contains(&codec.as_str()) {
            CodecClass::Dolby
        } else if codec.starts_with("mp4a.40.") {
            CodecClass::Good
        } else {
            CodecClass::Other
        };
        class = match (class, this) {
            (CodecClass::Video, _) | (_, CodecClass::Video) => CodecClass::Video,
            (CodecClass::Other, _) | (_, CodecClass::Other) => CodecClass::Other,
            (CodecClass::Opus, _) | (_, CodecClass::Opus) => CodecClass::Opus,
            (CodecClass::Dolby, _) | (_, CodecClass::Dolby) => CodecClass::Dolby,
            _ => CodecClass::Good,
        };
    }
    class
}

/// Pick the playlist to play from a master playlist.
///
/// An audio rendition with its own URI wins (default first). Otherwise the
/// lowest-bandwidth audio-only variant is chosen, preferring AAC/MP3 over Opus
/// and Dolby. A variant without a `CODECS` attribute is accepted as a last resort
/// and the demuxer decides what it really contains.
pub(crate) fn select_variant(master: &Master) -> Result<Url, HlsError> {
    if let Some(rendition) = master
        .renditions
        .iter()
        .find(|rendition| rendition.default)
        .or_else(|| master.renditions.first())
    {
        return Ok(rendition.uri.clone());
    }

    if master.variants.is_empty() {
        return Err(HlsError::NoAudioVariant);
    }

    let classified: Vec<(&Variant, Option<CodecClass>)> = master
        .variants
        .iter()
        .map(|variant| (variant, variant.codecs.as_deref().map(classify_codecs)))
        .collect();

    let lowest = |class: Option<CodecClass>| {
        classified
            .iter()
            .filter(|(_, c)| *c == class)
            .min_by_key(|(variant, _)| variant.bandwidth)
            .map(|(variant, _)| variant.uri.clone())
    };

    if let Some(uri) = lowest(Some(CodecClass::Good))
        .or_else(|| lowest(Some(CodecClass::Opus)))
        .or_else(|| lowest(Some(CodecClass::Dolby)))
        .or_else(|| lowest(None))
    {
        return Ok(uri);
    }

    if classified
        .iter()
        .all(|(_, class)| *class == Some(CodecClass::Video))
    {
        return Err(HlsError::VideoOnly);
    }

    let codec = classified
        .iter()
        .find(|(_, class)| *class == Some(CodecClass::Other))
        .and_then(|(variant, _)| variant.codecs.clone())
        .unwrap_or_else(|| "unknown".to_string());
    Err(HlsError::UnsupportedCodec(codec))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://radio.example/live/index.m3u8").unwrap()
    }

    fn media(text: &str) -> MediaPlaylist {
        match parse(text, &base()).unwrap() {
            Playlist::Media(media) => media,
            other => panic!("expected media playlist, got {other:?}"),
        }
    }

    fn master(text: &str) -> Master {
        match parse(text, &base()).unwrap() {
            Playlist::Master(master) => master,
            other => panic!("expected master playlist, got {other:?}"),
        }
    }

    const LIVE: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:100\n#EXTINF:6.0,\nseg100.ts\n#EXTINF:6.0,\nseg101.ts\n";

    #[test]
    fn parses_a_live_media_playlist() {
        let playlist = media(LIVE);

        assert_eq!(playlist.target_duration, Duration::from_secs(6));
        assert!(!playlist.end_list);
        assert_eq!(playlist.segments.len(), 2);
        assert_eq!(playlist.segments[0].seq, 100);
        assert_eq!(playlist.segments[1].seq, 101);
        assert_eq!(
            playlist.segments[0].uri.as_str(),
            "https://radio.example/live/seg100.ts"
        );
    }

    #[test]
    fn endlist_marks_a_vod_playlist() {
        let playlist = media(&format!("{LIVE}#EXT-X-ENDLIST\n"));
        assert!(playlist.end_list);
    }

    #[test]
    fn media_sequence_defaults_to_zero() {
        let playlist = media("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.aac\n");
        assert_eq!(playlist.segments[0].seq, 0);
    }

    #[test]
    fn resolves_relative_absolute_and_parent_uris() {
        let playlist = media(
            "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\n../audio/a.aac\n#EXTINF:4,\nhttps://cdn.example/b.aac\n#EXTINF:4,\n/root/c.aac\n#EXTINF:4,\nd.aac?token=1\n",
        );
        let uris: Vec<&str> = playlist.segments.iter().map(|s| s.uri.as_str()).collect();

        assert_eq!(
            uris,
            [
                "https://radio.example/audio/a.aac",
                "https://cdn.example/b.aac",
                "https://radio.example/root/c.aac",
                "https://radio.example/live/d.aac?token=1",
            ]
        );
    }

    #[test]
    fn discontinuity_applies_to_the_next_segment_only() {
        let playlist = media(
            "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n#EXT-X-DISCONTINUITY\n#EXTINF:4,\nb.ts\n#EXTINF:4,\nc.ts\n",
        );
        let flags: Vec<bool> = playlist.segments.iter().map(|s| s.discontinuity).collect();
        assert_eq!(flags, [false, true, false]);
    }

    #[test]
    fn handles_crlf_bom_and_blank_lines() {
        let text = "\u{feff}#EXTM3U\r\n\r\n#EXT-X-TARGETDURATION:5\r\n#EXTINF:5,\r\n\r\nseg.ts\r\n";
        let playlist = media(text);
        assert_eq!(playlist.segments.len(), 1);
        assert_eq!(playlist.segments[0].uri.path(), "/live/seg.ts");
    }

    #[test]
    fn rejects_text_without_extm3u() {
        assert_eq!(
            parse("<html>nope</html>", &base()),
            Err(HlsError::Malformed("missing #EXTM3U"))
        );
        assert_eq!(
            parse("", &base()),
            Err(HlsError::Malformed("missing #EXTM3U"))
        );
    }

    #[test]
    fn media_playlist_requires_target_duration() {
        assert_eq!(
            parse("#EXTM3U\n#EXTINF:4,\na.ts\n", &base()),
            Err(HlsError::Malformed("missing #EXT-X-TARGETDURATION"))
        );
        assert!(parse(
            "#EXTM3U\n#EXT-X-TARGETDURATION:0\n#EXTINF:4,\na.ts\n",
            &base()
        )
        .is_err());
    }

    fn with_key(attrs: &str) -> String {
        format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-KEY:{attrs}\n#EXTINF:4,\na.ts\n")
    }

    #[test]
    fn sample_aes_with_the_identity_key_format_is_accepted() {
        for attrs in [
            "METHOD=SAMPLE-AES,URI=\"k.bin\"",
            "METHOD=SAMPLE-AES,URI=\"k.bin\",KEYFORMAT=\"identity\",IV=0x0123",
        ] {
            let segment = media(&with_key(attrs)).segments.remove(0);

            let key = segment.key.expect("a key");
            assert_eq!(key.method, KeyMethod::SampleAes, "{attrs}");
            assert_eq!(key.uri.as_str(), "https://radio.example/live/k.bin");
        }
        let aes = media(&with_key("METHOD=AES-128,URI=\"k.bin\""))
            .segments
            .remove(0);
        assert_eq!(aes.key.map(|key| key.method), Some(KeyMethod::Aes128));
    }

    #[test]
    fn drm_key_formats_are_rejected_as_drm() {
        for attrs in [
            "METHOD=SAMPLE-AES,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"",
            "METHOD=AES-128,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"",
            "METHOD=SAMPLE-AES-CTR,URI=\"data:text/plain;base64,AAAA\",KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\"",
        ] {
            assert_eq!(parse(&with_key(attrs), &base()), Err(HlsError::Drm), "{attrs}");
        }
    }

    #[test]
    fn a_fairplay_key_uri_is_drm_even_without_a_key_format() {
        for method in ["SAMPLE-AES", "AES-128"] {
            let attrs = format!("METHOD={method},URI=\"skd://key-id\"");
            assert_eq!(
                parse(&with_key(&attrs), &base()),
                Err(HlsError::Drm),
                "{method}"
            );
        }
    }

    #[test]
    fn unknown_encryption_methods_are_named() {
        for method in ["SAMPLE-AES-CTR", "SOMETHING-NEW"] {
            let attrs = format!("METHOD={method},URI=\"k\"");
            assert_eq!(
                parse(&with_key(&attrs), &base()),
                Err(HlsError::UnsupportedEncryption(method.to_string())),
                "{method}"
            );
        }
    }

    #[test]
    fn a_usable_key_wins_over_drm_alternatives_listed_beside_it() {
        // Multi-DRM playlists list the plain key next to FairPlay and Widevine.
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"k.bin\",KEYFORMAT=\"identity\"\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES-CTR,URI=\"x\",KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\"\n\
            #EXTINF:4,\na.ts\n";

        let key = media(text).segments[0]
            .key
            .clone()
            .expect("the identity key");

        assert_eq!(key.uri.as_str(), "https://radio.example/live/k.bin");
        assert_eq!(key.method, KeyMethod::SampleAes);
    }

    #[test]
    fn a_new_group_of_key_tags_replaces_the_old_one() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n\
            #EXT-X-KEY:METHOD=AES-128,URI=\"one.key\"\n#EXTINF:4,\na.ts\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"two.key\"\n#EXTINF:4,\nb.ts\n";
        let segments = media(text).segments;

        let methods: Vec<_> = segments
            .iter()
            .map(|s| s.key.as_ref().map(|k| k.method))
            .collect();
        assert_eq!(
            methods,
            vec![Some(KeyMethod::Aes128), Some(KeyMethod::SampleAes)]
        );
    }

    #[test]
    fn drm_only_applies_to_the_segments_it_covers() {
        // A clear stretch before the protected one still plays up to that point.
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n\
            #EXTINF:4,\nb.ts\n";

        assert_eq!(parse(text, &base()), Err(HlsError::Drm));
        // With no segment after the tag, nothing is protected yet.
        let tag_only = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n\
            #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n";
        assert_eq!(media(tag_only).segments.len(), 1);
    }

    #[test]
    fn method_none_means_unencrypted() {
        let none = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4,\na.ts\n";

        let playlist = media(none);

        assert_eq!(playlist.segments.len(), 1);
        assert_eq!(playlist.segments[0].key, None);
    }

    #[test]
    fn aes_128_keys_apply_to_the_following_segments_until_changed_or_cleared() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:10\n#EXTINF:4,\nplain.ts\n#EXT-X-KEY:METHOD=AES-128,URI=\"keys/one.key\"\n#EXTINF:4,\na.ts\n#EXTINF:4,\nb.ts\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example/two.key\",IV=0x01\n#EXTINF:4,\nc.ts\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4,\nd.ts\n";

        let playlist = media(text);
        type KeySummary<'a> = Option<(&'a str, Option<[u8; 16]>)>;
        let keys: Vec<KeySummary> = playlist
            .segments
            .iter()
            .map(|s| s.key.as_ref().map(|k| (k.uri.as_str(), k.iv)))
            .collect();

        let mut iv1 = [0u8; 16];
        iv1[15] = 1;
        assert_eq!(
            keys,
            vec![
                None,
                Some(("https://radio.example/live/keys/one.key", None)),
                Some(("https://radio.example/live/keys/one.key", None)),
                Some(("https://keys.example/two.key", Some(iv1))),
                None,
            ]
        );
    }

    #[test]
    fn iv_attributes_are_parsed_padded_and_validated() {
        let mut full = [0u8; 16];
        for (i, byte) in full.iter_mut().enumerate() {
            *byte = (i as u8) * 0x11;
        }
        assert_eq!(
            parse_iv("0x00112233445566778899aabbccddeeff").unwrap(),
            full
        );
        assert_eq!(
            parse_iv("0X00112233445566778899AABBCCDDEEFF").unwrap(),
            full
        );

        let mut short = [0u8; 16];
        short[14] = 0x0A;
        short[15] = 0xBC;
        assert_eq!(parse_iv("0xabc").unwrap(), short);

        for bad in [
            "",
            "0x",
            "abc",
            "0xzz",
            "0x00112233445566778899aabbccddeeff00",
        ] {
            assert!(parse_iv(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn malformed_key_tags_are_errors() {
        let with_key = |attrs: &str| {
            format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-KEY:{attrs}\n#EXTINF:4,\na.ts\n")
        };

        assert_eq!(
            parse(&with_key("METHOD=AES-128"), &base()),
            Err(HlsError::Malformed("AES-128 key without a URI"))
        );
        assert_eq!(
            parse(&with_key("URI=\"k\""), &base()),
            Err(HlsError::Malformed("key without a METHOD"))
        );
        assert_eq!(
            parse(&with_key("METHOD=AES-128,URI=\"k\",IV=nonsense"), &base()),
            Err(HlsError::Malformed("IV without a 0x prefix"))
        );
    }

    #[test]
    fn a_map_applies_to_the_segments_after_it() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n\
                    #EXTINF:4,\nplain.ts\n\
                    #EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4,\na.m4s\n#EXTINF:4,\nb.m4s\n\
                    #EXT-X-MAP:URI=\"/other/init2.mp4\"\n#EXTINF:4,\nc.m4s\n";
        let segments = media(text).segments;

        assert_eq!(segments.len(), 4);
        assert_eq!(segments[0].map, None);
        let first = segments[1].map.as_ref().expect("map");
        assert_eq!(first.uri.as_str(), "https://radio.example/live/init.mp4");
        assert_eq!(segments[2].map, segments[1].map);
        let second = segments[3].map.as_ref().expect("map");
        assert_eq!(second.uri.as_str(), "https://radio.example/other/init2.mp4");
    }

    #[test]
    fn a_map_without_a_uri_is_malformed() {
        let text =
            "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MAP:BYTERANGE=\"10@0\"\n#EXTINF:4,\na.m4s\n";
        assert_eq!(
            parse(text, &base()),
            Err(HlsError::Malformed("map without a URI"))
        );
    }

    #[test]
    fn the_key_in_effect_at_a_map_is_kept_with_it() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n\
                    #EXT-X-KEY:METHOD=AES-128,URI=\"k.bin\"\n\
                    #EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4,\na.m4s\n";
        let segment = &media(text).segments[0];

        let map_key = segment.map.as_ref().and_then(|map| map.key.clone());
        assert_eq!(map_key, segment.key);
        assert!(map_key.is_some());
    }

    #[test]
    fn byte_ranges_are_read_and_chain_when_the_offset_is_omitted() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n\
                    #EXT-X-MAP:URI=\"main.mp4\",BYTERANGE=\"720@0\"\n\
                    #EXT-X-BYTERANGE:1000@720\n#EXTINF:4,\nmain.mp4\n\
                    #EXT-X-BYTERANGE:500\n#EXTINF:4,\nmain.mp4\n\
                    #EXTINF:4,\nwhole.m4s\n";
        let segments = media(text).segments;

        let range = |index: usize| segments[index].range;
        assert_eq!(
            range(0),
            Some(ByteRange {
                offset: 720,
                length: 1000
            })
        );
        assert_eq!(
            range(1),
            Some(ByteRange {
                offset: 1720,
                length: 500
            })
        );
        assert_eq!(range(2), None);
        assert_eq!(
            segments[0].map.as_ref().and_then(|map| map.range),
            Some(ByteRange {
                offset: 0,
                length: 720
            })
        );
    }

    #[test]
    fn invalid_byte_ranges_are_malformed() {
        for range in [
            "abc",
            "0",
            "10@x",
            "-5@0",
            "18446744073709551615@18446744073709551615",
        ] {
            let text = format!(
                "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-BYTERANGE:{range}\n#EXTINF:4,\na.ts\n"
            );
            assert_eq!(
                parse(&text, &base()),
                Err(HlsError::Malformed("invalid byte range")),
                "{range}"
            );
        }
    }

    #[test]
    fn error_text_says_not_supported_where_retrying_is_pointless() {
        for error in [
            HlsError::Drm,
            HlsError::UnsupportedEncryption("SAMPLE-AES-CTR".to_string()),
            HlsError::VideoOnly,
            HlsError::NoAudioVariant,
            HlsError::UnsupportedCodec("ac-3".to_string()),
        ] {
            assert!(error.to_string().contains("not supported"), "{error}");
            assert!(error.to_string().starts_with("HLS:"));
        }
        assert!(!HlsError::Malformed("x")
            .to_string()
            .contains("not supported"));
    }

    #[test]
    fn attribute_parser_keeps_commas_inside_quotes() {
        let attrs = parse_attributes(r#"BANDWIDTH=64000,CODECS="mp4a.40.2,avc1.4d401f",name=x"#);

        assert_eq!(attr(&attrs, "BANDWIDTH"), Some("64000"));
        assert_eq!(attr(&attrs, "CODECS"), Some("mp4a.40.2,avc1.4d401f"));
        assert_eq!(attr(&attrs, "NAME"), Some("x"));
        assert_eq!(attr(&attrs, "MISSING"), None);
    }

    const MASTER: &str = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000,CODECS=\"mp4a.40.2\"\nhi.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"mp4a.40.2\"\nlo.m3u8\n";

    #[test]
    fn master_picks_the_lowest_bandwidth_audio_variant() {
        let uri = select_variant(&master(MASTER)).unwrap();
        assert_eq!(uri.as_str(), "https://radio.example/live/lo.m3u8");
    }

    #[test]
    fn master_treats_he_aac_like_aac_lc_and_picks_the_lowest_bandwidth() {
        let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=32000,CODECS=\"mp4a.40.5\"\nhe.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=96000,CODECS=\"mp4a.40.2\"\nlc.m3u8\n";
        let uri = select_variant(&master(text)).unwrap();
        assert!(uri.as_str().ends_with("he.m3u8"));
    }

    #[test]
    fn master_picks_he_aac_when_it_is_all_there_is() {
        let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=32000,CODECS=\"mp4a.40.5\"\nhe.m3u8\n";
        let uri = select_variant(&master(text)).unwrap();
        assert!(uri.as_str().ends_with("he.m3u8"));
    }

    #[test]
    fn master_prefers_an_audio_rendition_with_a_uri() {
        let text = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"en\",URI=\"en.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"fr\",DEFAULT=YES,URI=\"fr.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=200000,CODECS=\"avc1.4d401f,mp4a.40.2\",AUDIO=\"a\"\nvideo.m3u8\n";
        let uri = select_variant(&master(text)).unwrap();
        assert!(uri.as_str().ends_with("fr.m3u8"));
    }

    #[test]
    fn master_ignores_audio_renditions_without_a_uri() {
        let text = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"main\"\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"mp4a.40.2\"\naudio.m3u8\n";
        let uri = select_variant(&master(text)).unwrap();
        assert!(uri.as_str().ends_with("audio.m3u8"));
    }

    #[test]
    fn master_with_only_video_variants_is_rejected() {
        let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=900000,CODECS=\"avc1.4d401f,mp4a.40.2\"\nv.m3u8\n";
        assert_eq!(select_variant(&master(text)), Err(HlsError::VideoOnly));
    }

    #[test]
    fn master_with_only_undecodable_audio_names_the_codec() {
        let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"alac\"\na.m3u8\n";
        assert_eq!(
            select_variant(&master(text)),
            Err(HlsError::UnsupportedCodec("alac".to_string()))
        );
    }

    #[test]
    fn dolby_variants_are_chosen_after_the_other_playable_ones() {
        let text = "#EXTM3U\n\
            #EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"ec-3\"\ndolby.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=192000,CODECS=\"mp4a.40.2\"\naac.m3u8\n";
        assert!(select_variant(&master(text))
            .unwrap()
            .as_str()
            .ends_with("aac.m3u8"));

        let only_dolby = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"ac-3\"\ndolby.m3u8\n";
        assert!(select_variant(&master(only_dolby))
            .unwrap()
            .as_str()
            .ends_with("dolby.m3u8"));
    }

    #[test]
    fn master_variant_without_codecs_is_a_last_resort() {
        let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000\nplain.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=900000,CODECS=\"avc1.4d401f\"\nvideo.m3u8\n";
        let uri = select_variant(&master(text)).unwrap();
        assert!(uri.as_str().ends_with("plain.m3u8"));
    }

    #[test]
    fn master_without_variants_has_no_audio() {
        let master = Master {
            variants: vec![],
            renditions: vec![],
        };
        assert_eq!(select_variant(&master), Err(HlsError::NoAudioVariant));
    }

    #[test]
    fn codec_classes_cover_common_radio_strings() {
        assert_eq!(classify_codecs("mp4a.40.2"), CodecClass::Good);
        assert_eq!(classify_codecs("mp3"), CodecClass::Good);
        assert_eq!(classify_codecs("mp4a.40.34"), CodecClass::Good);
        assert_eq!(classify_codecs("mp4a.40.5"), CodecClass::Good);
        assert_eq!(classify_codecs("mp4a.40.29"), CodecClass::Good);
        assert_eq!(classify_codecs("avc1.4d401f,mp4a.40.2"), CodecClass::Video);
        assert_eq!(classify_codecs("ec-3"), CodecClass::Dolby);
        assert_eq!(classify_codecs("ac-3"), CodecClass::Dolby);
        assert_eq!(classify_codecs("mp4a.a6"), CodecClass::Dolby);
        assert_eq!(classify_codecs("alac"), CodecClass::Other);
        assert_eq!(classify_codecs("opus"), CodecClass::Opus);
        assert_eq!(classify_codecs("mp4a.ad"), CodecClass::Opus);
    }

    mod property_tests {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #[test]
            fn parse_never_panics_on_arbitrary_text(text in ".*") {
                let _ = parse(&text, &base());
            }

            #[test]
            fn parse_never_panics_on_playlist_like_text(
                lines in proptest::collection::vec(
                    prop_oneof![
                        Just("#EXTM3U".to_string()),
                        Just("#EXT-X-ENDLIST".to_string()),
                        Just("#EXT-X-DISCONTINUITY".to_string()),
                        "#EXT-X-[A-Z-]{1,12}:[ -~]{0,30}",
                        "[ -~]{0,30}",
                    ],
                    0..20,
                )
            ) {
                let _ = parse(&lines.join("\n"), &base());
            }

            #[test]
            fn segment_numbers_count_up_from_media_sequence(
                start in 0u64..1_000_000,
                count in 1usize..40,
            ) {
                let mut text = format!(
                    "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:{start}\n"
                );
                for index in 0..count {
                    text.push_str(&format!("#EXTINF:6,\nseg{index}.ts\n"));
                }

                let playlist = media(&text);

                prop_assert_eq!(playlist.segments.len(), count);
                for (index, segment) in playlist.segments.iter().enumerate() {
                    prop_assert_eq!(segment.seq, start + index as u64);
                }
            }
        }
    }

    #[test]
    fn parse_media_saturates_extreme_media_sequence_without_overflow() {
        let body = format!(
            "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:{}\n#EXTINF:6.0,\nseg0.ts\n#EXTINF:6.0,\nseg1.ts\n",
            u64::MAX
        );
        let base = Url::parse("https://cdn.example/live.m3u8").unwrap();
        let lines: Vec<&str> = body.lines().collect();
        let parsed = parse_media(&lines, &base).unwrap();
        assert_eq!(parsed.segments.len(), 2);
        assert_eq!(parsed.segments[0].seq, u64::MAX);
        assert_eq!(parsed.segments[1].seq, u64::MAX);
    }
}
