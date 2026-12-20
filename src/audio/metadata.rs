/// Decode raw ICY metadata bytes into a Rust `String`.
///
/// Strips trailing NUL padding, prefers valid UTF-8, and falls back to
/// Windows-1252 / ISO-8859-1 so European and regional Shoutcast/Icecast
/// streams with legacy encodings still display track titles instead of
/// dropping the metadata block.
pub(super) fn decode_icy_metadata(raw: &[u8]) -> String {
    let trimmed = match raw.iter().position(|&b| b == 0) {
        Some(pos) => &raw[..pos],
        None => raw,
    };
    if let Ok(utf8) = std::str::from_utf8(trimmed) {
        return utf8.to_string();
    }
    trimmed
        .iter()
        .map(|&b| decode_windows_1252_byte(b))
        .collect()
}

/// Official Windows-1252 mapping for `0x80..=0x9F`; all other bytes map 1:1 to Unicode.
fn decode_windows_1252_byte(b: u8) -> char {
    const CP1252_80_9F: [char; 32] = [
        '€', '\u{0081}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{008D}', 'Ž',
        '\u{008F}', '\u{0090}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ',
        '\u{009D}', 'ž', 'Ÿ',
    ];
    if (0x80..=0x9F).contains(&b) {
        CP1252_80_9F[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// Unescape common HTML entities emitted by some radio automation servers.
fn unescape_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "nbsp" => Some(' '),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded.filter(|c| !c.is_control() || *c == ' ') {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Strip ANSI CSI escape sequences and C0/C1 control characters, then collapse
/// repeated whitespace into single spaces and trim edges.
fn collapse_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek() {
                // Drop ANSI CSI sequences (`ESC [ ... final_byte`).
                Some(&'[') => {
                    chars.next();
                    for seq_ch in chars.by_ref() {
                        if ('@'..='~').contains(&seq_ch) {
                            break;
                        }
                    }
                }
                // Drop ANSI OSC sequences (`ESC ] ... BEL` or `ESC ] ... ESC \`).
                Some(&']') => {
                    chars.next();
                    while let Some(seq_ch) = chars.next() {
                        if seq_ch == '\x07' {
                            break;
                        }
                        if seq_ch == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else if !ch.is_control() {
            out.push(ch);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Parse the `StreamTitle` field from an ICY metadata string.
pub(super) fn parse_stream_title(meta: &str) -> Option<String> {
    let key = "StreamTitle='";
    if let Some(start_idx) = meta.find(key) {
        let value_start = start_idx + key.len();
        if let Some(end_idx) = meta[value_start..].find("';") {
            let title = &meta[value_start..value_start + end_idx];
            return Some(clean_title(title));
        }
    }
    None
}

/// Tidy a "now playing" title from a stream.
///
/// Some stations send their own bookkeeping instead of a track: iHeart wraps the
/// artist in `text="..."` with a `song_spot` flag (and sends station promos the
/// same way), and others send placeholders such as `_` or `9999999 - 9999999`.
/// Those would show up as songs, in the history and in desktop notifications,
/// so they become an empty title, which means "no track".
pub(super) fn clean_title(raw: &str) -> String {
    let unescaped = unescape_html_entities(raw.trim());
    let title = collapse_whitespace(&unescaped);
    let title = match iheart_title(&title) {
        Some(Some(cleaned)) => collapse_whitespace(&cleaned),
        Some(None) => return String::new(),
        None => title,
    };
    if is_placeholder(&title) {
        String::new()
    } else {
        title
    }
}

/// An iHeart-style title. Two shapes are in use:
///
/// - `Artist - text="Song" song_spot="M" MediaBaseId=...`, where `song_spot` is
///   `M` for music and `T` for station promos and podcast ads; a blank artist
///   (`- text="Spot Block End" ...`) is an ad-block marker;
/// - `title="Song",artist="Artist",url="song_spot="F" ...`.
///
/// `None` if it is neither; `Some(None)` if it is not a track.
fn iheart_title(title: &str) -> Option<Option<String>> {
    if title.starts_with("title=\"") {
        let song = attribute(title, "title")?.trim();
        let artist = attribute(title, "artist").unwrap_or("").trim();
        return Some(match (artist.is_empty(), song.is_empty()) {
            (_, true) => None,
            (true, false) => Some(song.to_string()),
            (false, false) => Some(format!("{artist} - {song}")),
        });
    }

    const MARKER: &str = "- text=\"";
    let at = title.find(MARKER)?;
    let (artist, rest) = (&title[..at], &title[at + MARKER.len()..]);
    // The dash must stand on its own: the start of the title, or after a space.
    if !(artist.is_empty() || artist.ends_with(' ')) {
        return None;
    }
    let (song, after) = rest.split_once('"')?;
    if attribute(after, "song_spot") == Some("T") {
        return Some(None);
    }
    let (artist, song) = (artist.trim(), song.trim());
    if artist.is_empty() {
        return Some(None); // a marker, not a song: a song has an artist
    }
    Some(Some(if song.is_empty() {
        artist.to_string()
    } else {
        format!("{artist} - {song}")
    }))
}

/// The value of `name="..."` in `text`.
fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.find(&format!("{name}=\""))? + name.len() + 2;
    let len = text[start..].find('"')?;
    Some(&text[start..start + len])
}

/// Not a track name: only punctuation (`_`, `-`), or nothing but numbers
/// separated by dashes (`9999999 - 9999999`, ids some stations send). A lone
/// number is kept, since it could be a song title.
fn is_placeholder(title: &str) -> bool {
    if title.chars().any(char::is_alphabetic) {
        return false;
    }
    if !title.chars().any(char::is_numeric) {
        return true;
    }
    let parts: Vec<&str> = title.split(" - ").map(str::trim).collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iheart_music_titles_read_artist_dash_song() {
        // As sent by real iHeart streams.
        let cases = [
            ("Olivia Rodrigo - text=\"Stupid Song\" song_spot=\"M\" MediaBaseId=\"3233895\" itunesTrackId=\"0\" amgTrackId=\"-1\"", "Olivia Rodrigo - Stupid Song"),
            ("Kendrick Lamar - text=\"Swimming Pools\" song_spot=\"M\" spotInstanceId=\"-1\" length=\"00:04:06\"", "Kendrick Lamar - Swimming Pools"),
            ("Men At Work - text=\"Down Under\" song_spot=\"M\"", "Men At Work - Down Under"),
            // The other shape; its song_spot is F for real songs too.
            ("title=\"Folded\",artist=\"KEHLANI\",url=\"song_spot=\"F\" MediaBaseId=\"0\" itunesTrackId=\"0\"", "KEHLANI - Folded"),
            // No flag at all still counts as music.
            ("Adele - text=\"Hello\"", "Adele - Hello"),
        ];
        for (raw, expected) in cases {
            assert_eq!(clean_title(raw), expected, "{raw}");
        }
        assert_eq!(
            clean_title("Only Artist - text=\"\" song_spot=\"M\""),
            "Only Artist"
        );
        assert_eq!(
            clean_title("title=\"Just A Song\",artist=\"\",url=\"x\""),
            "Just A Song"
        );
    }

    #[test]
    fn iheart_promos_and_ad_markers_are_not_tracks() {
        let not_tracks = [
            "LA's #1 Hit Music Station - text=\"102.7 KIIS FM\" song_spot=\"T\" MediaBaseId=\"0\" itunesTrackId=\"0\"",
            "Pro Tools - text=\"iHeart Podcast Promo 2026 - Suite 305 - 30 BC FINAL\" song_spot=\"T\" spotInstanceId=\"-1\" length=\"00:00:30\"",
            " - text=\"Spot Block End\" amgTrackId=\"9876543\" length=\"00:00:00\"",
            "- text=\"Spot Block End\"",
            " - text=\"\"",
            "title=\"\",artist=\"Someone\",url=\"x\"",
        ];
        for raw in not_tracks {
            assert_eq!(clean_title(raw), "", "{raw}");
        }
    }

    #[test]
    fn placeholders_become_no_track() {
        for junk in [
            "",
            "   ",
            "_",
            "-",
            "...",
            "- _ -",
            "9999999 - 9999999",
            "286855 - 403318",
            "2089 - 2089",
            "12 - 34 - 56",
        ] {
            assert_eq!(clean_title(junk), "", "{junk:?}");
        }
    }

    #[test]
    fn real_titles_are_left_alone() {
        for title in [
            "Prince - 1999",
            "1999",
            "21",
            "99 Luftballons",
            "Track 1",
            "Daft Punk - Around the World",
            "Sigur Rós - Hoppípolla",
            "日本語テスト",
            "Ünder - Ö",
            "Artist - 12 - Live Version",
            "text=\"not iheart\"",
        ] {
            assert_eq!(clean_title(title), title, "{title:?}");
        }
        assert_eq!(clean_title("  spaced - out  "), "spaced - out");
    }

    #[test]
    fn icy_blocks_are_cleaned_when_parsed() {
        assert_eq!(
            parse_stream_title("StreamTitle='_';StreamUrl='';"),
            Some(String::new())
        );
        assert_eq!(
            parse_stream_title("StreamTitle='9999999 - 9999999';"),
            Some(String::new())
        );
        assert_eq!(
            parse_stream_title("StreamTitle='Adele - text=\"Hello\" song_spot=\"M\"';"),
            Some("Adele - Hello".to_string())
        );
    }

    #[test]
    fn test_parse_stream_title() {
        assert_eq!(
            parse_stream_title("StreamTitle='Lazerhawk - King of The Streets';StreamUrl='';"),
            Some("Lazerhawk - King of The Streets".to_string())
        );

        assert_eq!(
            parse_stream_title("StreamTitle='  Kavinsky - Nightcall  ';StreamUrl='';"),
            Some("Kavinsky - Nightcall".to_string())
        );

        assert_eq!(parse_stream_title("StreamUrl='';"), None);
        assert_eq!(parse_stream_title("StreamTitle='';"), Some("".to_string()));
    }

    #[test]
    fn test_parse_stream_title_multiple_pairs_extracts_first() {
        let meta = "StreamTitle='First Title';StreamTitle='Second Title';";
        assert_eq!(parse_stream_title(meta), Some("First Title".to_string()));
    }

    #[test]
    fn test_parse_stream_title_missing_closing_delimiter_returns_none() {
        assert_eq!(parse_stream_title("StreamTitle='some text"), None);
        assert_eq!(parse_stream_title("StreamTitle='no closing quote"), None);
    }

    #[test]
    fn test_parse_stream_title_unicode_preserved() {
        let meta = "StreamTitle='日本語テスト 🎵🎶 café';";
        assert_eq!(
            parse_stream_title(meta),
            Some("日本語テスト 🎵🎶 café".to_string())
        );
    }

    #[test]
    fn test_parse_stream_title_embedded_single_quote() {
        // StreamTitle='Rock n' Roll'; — the '; after "Roll" is the first '; sequence,
        // so the extracted value includes the embedded single quote.
        let meta = "StreamTitle='Rock n' Roll';";
        assert_eq!(parse_stream_title(meta), Some("Rock n' Roll".to_string()));

        // When the embedded quote IS followed by ';', that terminates the value early.
        let meta2 = "StreamTitle='Rock n';Roll';";
        assert_eq!(parse_stream_title(meta2), Some("Rock n".to_string()));
    }

    #[test]
    fn decode_icy_metadata_handles_utf8_nul_padding_and_windows_1252() {
        let utf8 = b"StreamTitle='Caf\xC3\xA9 Del Mar';\0\0\0";
        assert_eq!(decode_icy_metadata(utf8), "StreamTitle='Café Del Mar';");

        // Windows-1252: 0xE9 = 'é', 0x92 = '’', 0xFC = 'ü'
        let cp1252 = b"StreamTitle='Ren\xE9\x92s M\xFCller';\0\0";
        let decoded = decode_icy_metadata(cp1252);
        assert_eq!(
            parse_stream_title(&decoded).as_deref(),
            Some("René’s Müller")
        );
    }

    #[test]
    fn clean_title_unescapes_html_entities_and_collapses_whitespace() {
        assert_eq!(
            clean_title("  Simon &amp; Garfunkel  -   Don&#39;t   Stop &quot;Now&quot;  "),
            "Simon & Garfunkel - Don't Stop \"Now\""
        );
        assert_eq!(clean_title("Rock &#x26; Roll"), "Rock & Roll");
    }

    #[test]
    fn clean_title_strips_ansi_escapes_and_control_char_html_entities() {
        assert_eq!(
            clean_title("Artist - \x1b[31mRed Song\x1b[0m\x07"),
            "Artist - Red Song"
        );
        assert_eq!(
            clean_title("Safe &#x1b;Title&#0; &#7;Here"),
            "Safe &#x1b;Title&#0; &#7;Here"
        );
        assert!(!clean_title("Track &#x1b;[2J Name").contains('\x1b'));
        assert!(!clean_title("Track &#0; Name").contains('\0'));
    }

    #[test]
    fn clean_title_strips_osc_terminal_title_injection_sequences() {
        assert_eq!(
            clean_title("Band - \x1b]0;PWNED TITLE\x07Real Song"),
            "Band - Real Song"
        );
        assert_eq!(
            clean_title("Band - \x1b]2;Fake\x1b\\Clean Track"),
            "Band - Clean Track"
        );
    }

    #[test]
    fn parse_stream_title_handles_apostrophes_and_unclosed_metadata() {
        assert_eq!(
            parse_stream_title("StreamTitle='Guns N' Roses - Sweet Child O' Mine';").as_deref(),
            Some("Guns N' Roses - Sweet Child O' Mine")
        );
        assert_eq!(parse_stream_title("StreamTitle='Unclosed Title"), None);
    }

    #[test]
    fn decode_icy_metadata_combined_cp1252_and_html_entities() {
        let raw = b"StreamTitle='Caf\xE9 &amp; Croissant &#39;99';\0\0";
        let decoded = decode_icy_metadata(raw);
        assert_eq!(
            parse_stream_title(&decoded).as_deref(),
            Some("Café & Croissant '99")
        );
    }
}
