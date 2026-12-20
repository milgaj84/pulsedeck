//! Track bookmarking and OSC 52 clipboard support.
//!
//! Saves liked track titles (Artist - Title, station name, URL, timestamp) to a
//! local JSON file (`saved_tracks.json`) and copies track titles or station URLs
//! to the terminal clipboard via OSC 52 (including tmux passthrough).

use std::io;
#[cfg(not(test))]
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const SAVED_TRACKS_FILE: &str = "saved_tracks.json";
const MAX_SAVED_TRACKS: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTrack {
    pub title: String,
    pub station: String,
    pub station_url: String,
    pub saved_at_unix: u64,
}

/// Default path for `saved_tracks.json` inside PulseDeck's config directory.
pub fn default_saved_tracks_path() -> Option<PathBuf> {
    crate::config::config_path(SAVED_TRACKS_FILE)
}

/// Load saved tracks from disk. Returns an empty list if the file does not exist.
pub fn load_saved_tracks(path: &Path) -> io::Result<Vec<SavedTrack>> {
    match std::fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

/// Append a track bookmark atomically. Returns `Ok(true)` if added, or `Ok(false)`
/// if the exact same `(title, station)` pair is already bookmarked.
pub fn append_saved_track(path: &Path, track: SavedTrack) -> io::Result<bool> {
    let title_trimmed = track.title.trim();
    if title_trimmed.is_empty() {
        return Ok(false);
    }

    let mut tracks = match load_saved_tracks(path) {
        Ok(existing) => existing,
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(err) => {
            let _ = crate::persistence::preserve_corrupt_copy(path);
            return Err(io::Error::new(
                err.kind(),
                format!("refusing to overwrite unreadable saved_tracks.json: {err}"),
            ));
        }
    };
    if tracks.iter().any(|existing| {
        existing.title.eq_ignore_ascii_case(title_trimmed)
            && existing.station.eq_ignore_ascii_case(track.station.trim())
    }) {
        return Ok(false);
    }

    tracks.push(SavedTrack {
        title: title_trimmed.to_string(),
        station: track.station.trim().to_string(),
        station_url: track.station_url.trim().to_string(),
        saved_at_unix: track.saved_at_unix,
    });

    if tracks.len() > MAX_SAVED_TRACKS {
        let excess = tracks.len() - MAX_SAVED_TRACKS;
        tracks.drain(0..excess);
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let json =
        serde_json::to_string_pretty(&tracks).map_err(|err| io::Error::other(err.to_string()))?;
    crate::persistence::atomic_write(path, json.as_bytes())?;
    Ok(true)
}

/// Encode bytes using standard RFC 4648 base64 (zero external dependencies).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Build an OSC 52 escape sequence for copying `text` to the system clipboard.
/// When `in_tmux` is true, wraps the sequence in tmux DCS passthrough.
/// Maximum raw UTF-8 byte length encoded into a single OSC 52 clipboard sequence.
pub const MAX_OSC52_RAW_BYTES: usize = 32 * 1024;

pub fn osc52_sequence(text: &str, in_tmux: bool) -> String {
    let capped = if text.len() > MAX_OSC52_RAW_BYTES {
        let mut end = MAX_OSC52_RAW_BYTES;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        &text[..end]
    } else {
        text
    };
    let encoded = base64_encode(capped.as_bytes());
    if in_tmux {
        format!("\x1bPtmux;\x1b\x1b]52;c;{encoded}\x07\x1b\\")
    } else {
        format!("\x1b]52;c;{encoded}\x07")
    }
}

/// Copy `text` to the terminal clipboard via OSC 52.
#[cfg(not(test))]
pub fn copy_to_clipboard_osc52(text: &str) -> io::Result<()> {
    let in_tmux = std::env::var_os("TMUX").is_some();
    let seq = osc52_sequence(text, in_tmux);
    let mut stdout = io::stdout().lock();
    stdout.write_all(seq.as_bytes())?;
    stdout.flush()
}

#[cfg(test)]
pub fn copy_to_clipboard_osc52(_text: &str) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(
            base64_encode("Daft Punk - Voyager".as_bytes()),
            "RGFmdCBQdW5rIC0gVm95YWdlcg=="
        );
    }

    #[test]
    fn osc52_sequence_formats_plain_and_tmux_variants() {
        assert_eq!(osc52_sequence("foo", false), "\x1b]52;c;Zm9v\x07");
        assert_eq!(
            osc52_sequence("foo", true),
            "\x1bPtmux;\x1b\x1b]52;c;Zm9v\x07\x1b\\"
        );
    }

    #[test]
    fn append_saved_track_persists_and_deduplicates_case_insensitively() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pulsedeck_saved_tracks_{nanos}"));
        let path = dir.join("saved_tracks.json");

        let t1 = SavedTrack {
            title: "Artist - Song".to_string(),
            station: "SomaFM".to_string(),
            station_url: "https://somafm.com/stream".to_string(),
            saved_at_unix: 1000,
        };
        assert!(append_saved_track(&path, t1.clone()).unwrap());
        assert!(!append_saved_track(
            &path,
            SavedTrack {
                title: "artist - song".to_string(),
                station: "SOMAFM".to_string(),
                ..t1
            }
        )
        .unwrap());

        let loaded = load_saved_tracks(&path).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Artist - Song");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn append_saved_track_refuses_to_overwrite_corrupt_file() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pulsedeck_corrupt_saved_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("saved_tracks.json");
        std::fs::write(&path, "{not valid json").unwrap();

        let err = append_saved_track(
            &path,
            SavedTrack {
                title: "New Track".to_string(),
                station: "FM".to_string(),
                station_url: "https://fm.example/live".to_string(),
                saved_at_unix: 1,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("refusing to overwrite"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not valid json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn osc52_sequence_caps_oversized_payload_at_char_boundary() {
        let huge = "č".repeat(MAX_OSC52_RAW_BYTES); // 2x MAX_OSC52_RAW_BYTES bytes
        let seq = osc52_sequence(&huge, false);
        assert!(seq.starts_with("\x1b]52;c;"));
        assert!(seq.ends_with('\x07'));
        // Base64 of <= 32 KiB is <= 44 KiB + wrapper
        assert!(seq.len() <= (MAX_OSC52_RAW_BYTES.div_ceil(3) * 4) + 16);
    }
}
