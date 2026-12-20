//! Lightweight runtime playback status file for Waybar, Polybar, and tmux.
//!
//! Writes an atomic JSON snapshot whenever playback state, station, track, or
//! volume changes, and removes it cleanly on exit. `pulsedeck status` reads
//! this file without needing a D-Bus or socket connection.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const STATUS_FILE_NAME: &str = "pulsedeck-status.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub state: String,
    pub station: Option<String>,
    pub station_url: Option<String>,
    pub title: Option<String>,
    pub volume: u8,
    pub muted: bool,
    pub pid: u32,
}

impl Default for RuntimeStatus {
    fn default() -> Self {
        Self {
            state: "stopped".to_string(),
            station: None,
            station_url: None,
            title: None,
            volume: 0,
            muted: false,
            pid: 0,
        }
    }
}

/// Resolve the runtime status file path (`$XDG_RUNTIME_DIR/pulsedeck-status.json`
/// on Linux, falling back to temp dir / config dir).
pub fn default_status_path() -> PathBuf {
    #[cfg(not(test))]
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(runtime_dir);
        if p.is_absolute() {
            return p.join(STATUS_FILE_NAME);
        }
    }
    if let Some(path) = crate::config::config_path(STATUS_FILE_NAME) {
        return path;
    }
    #[cfg(unix)]
    {
        // SAFETY: `geteuid()` is a thread-safe POSIX syscall with no preconditions.
        let uid = unsafe { libc::geteuid() };
        std::env::temp_dir()
            .join(format!("pulsedeck-{uid}"))
            .join(STATUS_FILE_NAME)
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir().join(STATUS_FILE_NAME)
    }
}

/// Atomically write the current runtime status JSON to `path`.
pub fn write_status_file(path: &Path, status: &RuntimeStatus) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string(status).map_err(|err| io::Error::other(err.to_string()))?;
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    if let Err(err) = std::fs::write(&tmp, json) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Read the runtime status JSON from `path`. Returns `None` if missing or invalid.
pub fn read_status_file(path: &Path) -> Option<RuntimeStatus> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

/// Check whether a process ID is currently alive on Unix systems.
#[cfg(unix)]
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(raw_pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: `kill(pid, 0)` sends no signal; it only checks process existence.
    let rc = unsafe { libc::kill(raw_pid, 0) };
    if rc == 0 {
        true
    } else {
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

#[cfg(not(unix))]
pub fn is_pid_alive(pid: u32) -> bool {
    pid != 0
}

/// Read the runtime status JSON only if the owning PulseDeck process is still alive.
/// Stale files left behind after a crash or `SIGKILL` are cleaned up automatically.
pub fn read_live_status_file(path: &Path) -> Option<RuntimeStatus> {
    let status = read_status_file(path)?;
    if status.pid == 0 || !is_pid_alive(status.pid) {
        remove_status_file(path);
        return None;
    }
    Some(status)
}

/// Best-effort cleanup of the runtime status file on graceful exit.
pub fn remove_status_file(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Format a [`RuntimeStatus`] using placeholders `%status%`, `%station%`,
/// `%title%`, and `%volume%`.
pub fn format_status_template(status: &RuntimeStatus, template: &str) -> String {
    let vol = if status.muted {
        "muted".to_string()
    } else {
        format!("{}%", status.volume)
    };
    template
        .replace("%status%", &status.state)
        .replace("%station%", status.station.as_deref().unwrap_or(""))
        .replace("%title%", status.title.as_deref().unwrap_or(""))
        .replace("%volume%", &vol)
        .trim()
        .to_string()
}

/// Default human-readable one-line output when no `--format` is given.
pub fn format_default_status(status: &RuntimeStatus) -> String {
    match (&status.station, &status.title) {
        (Some(station), Some(title)) if !title.is_empty() => {
            format!("[{}] {} - {}", status.state, station, title)
        }
        (Some(station), _) => format!("[{}] {}", status.state, station),
        _ => format!("[{}]", status.state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_file_roundtrips_and_formats_templates() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pulsedeck_status_file_{nanos}"));
        let path = dir.join("pulsedeck-status.json");

        let status = RuntimeStatus {
            state: "playing".to_string(),
            station: Some("Nightride FM".to_string()),
            station_url: Some("https://stream.nightride.fm/nightride.m4a".to_string()),
            title: Some("Kavinsky - Nightcall".to_string()),
            volume: 75,
            muted: false,
            pid: 1234,
        };

        write_status_file(&path, &status).unwrap();
        let loaded = read_status_file(&path).unwrap();
        assert_eq!(loaded, status);

        assert_eq!(
            format_status_template(&loaded, "%station%: %title% (%volume%)"),
            "Nightride FM: Kavinsky - Nightcall (75%)"
        );
        assert_eq!(
            format_default_status(&loaded),
            "[playing] Nightride FM - Kavinsky - Nightcall"
        );

        remove_status_file(&path);
        assert!(read_status_file(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn read_live_status_file_removes_stale_dead_pid_file() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pulsedeck_stale_pid_{nanos}"));
        let path = dir.join("pulsedeck-status.json");

        let stale = RuntimeStatus {
            state: "playing".to_string(),
            station: Some("Ghost FM".to_string()),
            station_url: None,
            title: None,
            volume: 80,
            muted: false,
            pid: u32::MAX / 2,
        };
        write_status_file(&path, &stale).unwrap();
        assert!(path.exists());

        assert!(read_live_status_file(&path).is_none());
        assert!(!path.exists(), "stale status file must be auto-removed");

        let live = RuntimeStatus {
            pid: std::process::id(),
            ..stale
        };
        write_status_file(&path, &live).unwrap();
        assert_eq!(read_live_status_file(&path), Some(live));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_live_status_file_removes_zero_pid_file() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pulsedeck_zero_pid_{nanos}"));
        let path = dir.join("pulsedeck-status.json");
        let status = RuntimeStatus {
            state: "playing".to_string(),
            station: None,
            station_url: None,
            title: None,
            volume: 50,
            muted: false,
            pid: 0,
        };
        write_status_file(&path, &status).unwrap();
        assert!(read_live_status_file(&path).is_none());
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
