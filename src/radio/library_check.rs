//! Concurrent station library health scanner (dead-link & latency check).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::Station;

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const SLOW_THRESHOLD_MS: u64 = 2_000;
const DEFAULT_CONCURRENCY: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum StationCheckStatus {
    Healthy { latency_ms: u64 },
    Slow { latency_ms: u64 },
    Dead { reason: String },
}

impl StationCheckStatus {
    pub fn is_ok(&self) -> bool {
        !matches!(self, Self::Dead { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StationCheckResult {
    pub name: String,
    pub url: String,
    pub status: StationCheckStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LibraryCheckSummary {
    pub total: usize,
    pub healthy: usize,
    pub slow: usize,
    pub dead: usize,
    pub results: Vec<StationCheckResult>,
}

impl LibraryCheckSummary {
    pub fn from_results(results: Vec<StationCheckResult>) -> Self {
        let mut healthy = 0;
        let mut slow = 0;
        let mut dead = 0;
        for r in &results {
            match r.status {
                StationCheckStatus::Healthy { .. } => healthy += 1,
                StationCheckStatus::Slow { .. } => slow += 1,
                StationCheckStatus::Dead { .. } => dead += 1,
            }
        }
        Self {
            total: results.len(),
            healthy,
            slow,
            dead,
            results,
        }
    }

    pub fn short_notice(&self) -> String {
        format!(
            "Library check: {} healthy, {} slow, {} dead (of {})",
            self.healthy, self.slow, self.dead, self.total
        )
    }
}

/// Probe a single stream URL using a short-timeout HTTP GET (headers only,
/// never draining an infinite radio stream).
pub(crate) fn is_blocked_check_host(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return true;
    };
    let clean = host.trim_matches(|c| c == '[' || c == ']');
    if clean.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Ok(ip) = clean.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            std::net::IpAddr::V6(v6) => {
                let first = v6.segments()[0];
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80
            }
        };
    }
    false
}

pub fn check_station_url(client: &reqwest::blocking::Client, url: &str) -> StationCheckStatus {
    let trimmed = url.trim();
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return StationCheckStatus::Dead {
            reason: "invalid URL".to_string(),
        };
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return StationCheckStatus::Dead {
            reason: "invalid URL".to_string(),
        };
    }
    #[cfg(not(test))]
    if is_blocked_check_host(&parsed) {
        return StationCheckStatus::Dead {
            reason: "blocked local/private address".to_string(),
        };
    }

    let started = Instant::now();
    let mut resp = match client
        .get(trimmed)
        .header("Icy-MetaData", "0")
        .header(
            "User-Agent",
            concat!("PulseDeck/", env!("CARGO_PKG_VERSION")),
        )
        .send()
    {
        Ok(r) => r,
        Err(err) => {
            let reason = if err.is_timeout() {
                "timed out".to_string()
            } else if err.is_connect() {
                "connection refused".to_string()
            } else {
                format!("network error: {err}")
            };
            return StationCheckStatus::Dead { reason };
        }
    };

    let status = resp.status();
    if !status.is_success() {
        return StationCheckStatus::Dead {
            reason: format!("HTTP {}", status.as_u16()),
        };
    }

    if let Some(ct) = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("text/html") {
            return StationCheckStatus::Dead {
                reason: "returned HTML page instead of audio stream".to_string(),
            };
        }
    }

    let mut sniff = [0u8; 512];
    if let Ok(n) = std::io::Read::read(&mut resp, &mut sniff) {
        if n > 0 && crate::audio::decode::body_looks_like_html(&sniff[..n]) {
            return StationCheckStatus::Dead {
                reason: "returned HTML page instead of audio stream".to_string(),
            };
        }
    }

    let latency_ms = started.elapsed().as_millis() as u64;
    if latency_ms >= SLOW_THRESHOLD_MS {
        StationCheckStatus::Slow { latency_ms }
    } else {
        StationCheckStatus::Healthy { latency_ms }
    }
}

/// Concurrently check all stations in `stations` while preserving original order.
pub fn check_library_stations(stations: &[Station], concurrency: usize) -> LibraryCheckSummary {
    if stations.is_empty() {
        return LibraryCheckSummary::default();
    }

    let worker_count = concurrency
        .clamp(1, DEFAULT_CONCURRENCY.max(1))
        .min(stations.len());
    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<StationCheckResult>>> = Mutex::new(vec![None; stations.len()]);

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(CHECK_TIMEOUT)
        .timeout(CHECK_TIMEOUT)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if matches!(attempt.url().scheme(), "http" | "https") {
                attempt.follow()
            } else {
                attempt.error("blocked non-HTTP redirect")
            }
        }))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let client_ref = &client;
            let next_ref = &next_idx;
            let results_ref = &results;
            scope.spawn(move || loop {
                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                if idx >= stations.len() {
                    break;
                }
                let station = &stations[idx];
                let status = check_station_url(client_ref, &station.url);
                let item = StationCheckResult {
                    name: station.name.clone(),
                    url: station.url.clone(),
                    status,
                };
                if let Ok(mut guard) = results_ref.lock() {
                    guard[idx] = Some(item);
                }
            });
        }
    });

    let ordered = results
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    LibraryCheckSummary::from_results(ordered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn spawn_mock_http(response: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}/stream")
    }

    #[test]
    fn check_library_stations_classifies_healthy_html_and_404() {
        let ok_url = spawn_mock_http(
            "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 4\r\n\r\n1234",
        );
        let html_url = spawn_mock_http(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 13\r\n\r\n<html></html>",
        );
        let dead_url = spawn_mock_http("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");

        let stations = vec![
            Station::basic("Good FM", ok_url, "Jazz", "US", 128),
            Station::basic("Captive Portal", html_url, "Pop", "US", 128),
            Station::basic("Gone FM", dead_url, "Rock", "US", 128),
        ];

        let summary = check_library_stations(&stations, 3);
        assert_eq!(summary.total, 3);
        assert_eq!(summary.healthy, 1);
        assert_eq!(summary.dead, 2);
        assert!(summary.results[0].status.is_ok());
        assert!(!summary.results[1].status.is_ok());
        assert!(!summary.results[2].status.is_ok());
        assert!(summary.short_notice().contains("1 healthy"));
    }

    #[test]
    fn check_library_stations_catches_html_captive_portal_with_plain_content_type() {
        let portal_url = spawn_mock_http(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 45\r\n\r\n<!DOCTYPE html><html><body>Login</body></html>",
        );
        let stations = vec![Station::basic("Wifi Portal", portal_url, "Pop", "US", 128)];
        let summary = check_library_stations(&stations, 1);
        assert_eq!(summary.healthy, 0);
        assert_eq!(summary.dead, 1);
        assert!(matches!(
            &summary.results[0].status,
            StationCheckStatus::Dead { reason } if reason.contains("HTML")
        ));
    }

    #[test]
    fn is_blocked_check_host_blocks_private_and_loopback_targets() {
        for blocked in [
            "http://127.0.0.1:8080/stream",
            "http://localhost/stream",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/internal",
            "http://192.168.1.1/admin",
            "http://[::1]/stream",
        ] {
            let url = reqwest::Url::parse(blocked).unwrap();
            assert!(is_blocked_check_host(&url), "expected blocked: {blocked}");
        }
        let public = reqwest::Url::parse("https://stream.nightride.fm/nightride.m4a").unwrap();
        assert!(!is_blocked_check_host(&public));
    }
}
