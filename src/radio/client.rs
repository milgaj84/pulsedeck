use super::map::{map_api_station, ApiBrowseStation};
use super::query::StationSearchQuery;
use super::Station;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MIRROR_FAILURE_COOLDOWN: Duration = Duration::from_secs(45);
const SEARCH_CACHE_TTL: Duration = Duration::from_secs(90);
const SEARCH_CACHE_MAX_ENTRIES: usize = 64;

#[derive(Default)]
struct MirrorState {
    preferred: Option<String>,
    failed_until: HashMap<String, Instant>,
}

impl MirrorState {
    fn ordered<'a>(&mut self, servers: &[&'a str], now: Instant) -> Vec<&'a str> {
        self.failed_until.retain(|_, until| *until > now);

        let mut healthy = Vec::with_capacity(servers.len());
        let mut cooling = Vec::new();

        for &server in servers {
            if self.failed_until.contains_key(server) {
                cooling.push(server);
            } else {
                healthy.push(server);
            }
        }

        if let Some(pref) = self.preferred.as_deref() {
            if let Some(pos) = healthy.iter().position(|&s| s == pref) {
                let s = healthy.remove(pos);
                healthy.insert(0, s);
            }
        }

        // Cooling mirrors are still kept at the back as a last-resort fallback.
        healthy.extend(cooling);
        healthy
    }

    fn record_success(&mut self, server: &str) {
        self.preferred = Some(server.to_string());
        self.failed_until.remove(server);
    }

    fn record_failure(&mut self, server: &str, now: Instant) {
        if self.preferred.as_deref() == Some(server) {
            self.preferred = None;
        }
        self.failed_until
            .insert(server.to_string(), now + MIRROR_FAILURE_COOLDOWN);
    }
}

struct CachedSearch {
    inserted_at: Instant,
    stations: Vec<Station>,
}

#[derive(Default)]
struct SearchCache {
    entries: HashMap<String, CachedSearch>,
}

impl SearchCache {
    fn get(&mut self, key: &str, now: Instant) -> Option<Vec<Station>> {
        self.entries
            .retain(|_, entry| now.saturating_duration_since(entry.inserted_at) < SEARCH_CACHE_TTL);
        self.entries.get(key).map(|entry| entry.stations.clone())
    }

    fn insert(&mut self, key: String, stations: Vec<Station>, now: Instant) {
        if stations.is_empty() {
            return;
        }
        self.entries
            .retain(|_, entry| now.saturating_duration_since(entry.inserted_at) < SEARCH_CACHE_TTL);
        if self.entries.len() >= SEARCH_CACHE_MAX_ENTRIES && !self.entries.contains_key(&key) {
            if let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.inserted_at)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&oldest_key);
            }
        }
        self.entries.insert(
            key,
            CachedSearch {
                inserted_at: now,
                stations,
            },
        );
    }
}

fn mirror_state() -> &'static Mutex<MirrorState> {
    static STATE: OnceLock<Mutex<MirrorState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(MirrorState::default()))
}

fn search_cache() -> &'static Mutex<SearchCache> {
    static CACHE: OnceLock<Mutex<SearchCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(SearchCache::default()))
}

fn cache_key(servers: &[&str], query: &StationSearchQuery) -> String {
    let mut key = String::new();
    for s in servers {
        key.push_str(s);
        key.push(',');
    }
    key.push('|');
    for (k, v) in query.api_params() {
        key.push_str(k);
        key.push('=');
        key.push_str(&v);
        key.push('&');
    }
    key
}

const MAX_API_JSON_BYTES: usize = 4 * 1024 * 1024;

pub(super) fn radio_browser_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(format!("PulseDeck/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(3))
        .timeout(std::time::Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if attempt.url().scheme() == "https"
                || (attempt
                    .previous()
                    .first()
                    .is_some_and(|orig| orig.scheme() == "http")
                    && attempt.url().scheme() == "http")
            {
                attempt.follow()
            } else {
                attempt.error("blocked non-HTTPS redirect from Radio Browser mirror")
            }
        }))
        .build()?)
}

pub(super) async fn search_stations_with_servers(
    client: &reqwest::Client,
    servers: &[&str],
    query: &StationSearchQuery,
) -> anyhow::Result<Vec<Station>> {
    let now = Instant::now();
    let key = cache_key(servers, query);

    if let Ok(mut cache) = search_cache().lock() {
        if let Some(cached) = cache.get(&key, now) {
            return Ok(cached);
        }
    }

    let ordered_servers = mirror_state()
        .lock()
        .map(|mut state| state.ordered(servers, now))
        .unwrap_or_else(|_| servers.to_vec());

    let mut errors = Vec::new();

    for server in ordered_servers {
        let url = radio_browser_search_url(server);
        match search_stations_on_server(client, &url, query).await {
            Ok(stations) => {
                if let Ok(mut state) = mirror_state().lock() {
                    state.record_success(server);
                }
                if !stations.is_empty() {
                    if let Ok(mut cache) = search_cache().lock() {
                        cache.insert(key, stations.clone(), Instant::now());
                    }
                }
                return Ok(stations);
            }
            Err(err) => {
                if let Ok(mut state) = mirror_state().lock() {
                    state.record_failure(server, Instant::now());
                }
                errors.push(format!("{server}: {err}"));
            }
        }
    }

    anyhow::bail!("{}", format_search_errors(&errors))
}

fn radio_browser_search_url(server: &str) -> String {
    format!("{server}/json/stations/search")
}

fn format_search_errors(errors: &[String]) -> String {
    errors.join(" | ")
}

async fn search_stations_on_server(
    client: &reqwest::Client,
    url: &str,
    query: &StationSearchQuery,
) -> anyhow::Result<Vec<Station>> {
    let params = query.api_params();
    let resp = client
        .get(url)
        .query(&params)
        .send()
        .await?
        .error_for_status()?;

    let mut resp = resp;
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if body.len().saturating_add(chunk.len()) > MAX_API_JSON_BYTES {
            anyhow::bail!(
                "Radio Browser response exceeded {} byte limit",
                MAX_API_JSON_BYTES
            );
        }
        body.extend_from_slice(&chunk);
    }
    let api_stations: Vec<ApiBrowseStation> = serde_json::from_slice(&body)?;

    Ok(api_stations
        .into_iter()
        .filter_map(map_api_station)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::{RADIO_BROWSER_HTTPS_SERVERS, RADIO_BROWSER_HTTP_SERVERS};

    #[test]
    fn radio_browser_search_url_appends_expected_path() {
        assert_eq!(
            radio_browser_search_url("https://de1.api.radio-browser.info"),
            "https://de1.api.radio-browser.info/json/stations/search"
        );
    }

    #[test]
    fn https_servers_are_tried_before_http_fallback_servers() {
        assert!(RADIO_BROWSER_HTTPS_SERVERS
            .iter()
            .all(|server| server.starts_with("https://")));
        assert!(RADIO_BROWSER_HTTP_SERVERS
            .iter()
            .all(|server| server.starts_with("http://")));
        assert_eq!(
            RADIO_BROWSER_HTTPS_SERVERS.len(),
            RADIO_BROWSER_HTTP_SERVERS.len()
        );
    }

    #[test]
    fn retired_mirrors_are_not_listed_and_the_round_robin_name_is() {
        for server in RADIO_BROWSER_HTTPS_SERVERS
            .iter()
            .chain(RADIO_BROWSER_HTTP_SERVERS)
        {
            assert!(!server.contains("//nl1."), "{server}");
            assert!(!server.contains("//at1."), "{server}");
        }
        assert!(RADIO_BROWSER_HTTPS_SERVERS.contains(&"https://all.api.radio-browser.info"));
        assert!(RADIO_BROWSER_HTTP_SERVERS.contains(&"http://all.api.radio-browser.info"));
    }

    #[test]
    fn format_search_errors_keeps_server_context() {
        let errors = vec![
            "https://de1.api.radio-browser.info: timeout".to_string(),
            "https://de2.api.radio-browser.info: tls".to_string(),
        ];

        assert_eq!(
            format_search_errors(&errors),
            "https://de1.api.radio-browser.info: timeout | https://de2.api.radio-browser.info: tls"
        );
    }

    #[test]
    fn mirror_state_promotes_healthy_server_and_demotes_failed_server() {
        let servers = ["https://m1.test", "https://m2.test", "https://m3.test"];
        let now = Instant::now();
        let mut state = MirrorState::default();

        state.record_failure("https://m1.test", now);
        state.record_success("https://m3.test");

        let order = state.ordered(&servers, now + Duration::from_secs(5));
        assert_eq!(
            order,
            vec!["https://m3.test", "https://m2.test", "https://m1.test"]
        );

        // After cooldown expires, m1 returns to healthy pool (after sticky m3).
        let after = state.ordered(
            &servers,
            now + MIRROR_FAILURE_COOLDOWN + Duration::from_secs(1),
        );
        assert_eq!(
            after,
            vec!["https://m3.test", "https://m1.test", "https://m2.test"]
        );
    }

    #[test]
    fn search_cache_returns_fresh_entries_expires_stale_and_bounds_capacity() {
        let now = Instant::now();
        let mut cache = SearchCache::default();
        let sample = vec![Station::basic(
            "Jazz FM",
            "https://jazz.example/live.mp3",
            "Jazz",
            "US",
            128,
        )];

        cache.insert("k1".to_string(), sample.clone(), now);
        assert_eq!(
            cache
                .get("k1", now + Duration::from_secs(10))
                .map(|v| v.len()),
            Some(1)
        );
        assert!(cache
            .get("k1", now + SEARCH_CACHE_TTL + Duration::from_secs(1))
            .is_none());

        for i in 0..(SEARCH_CACHE_MAX_ENTRIES + 5) {
            cache.insert(
                format!("k{i}"),
                sample.clone(),
                now + Duration::from_millis(i as u64),
            );
        }
        assert!(cache.entries.len() <= SEARCH_CACHE_MAX_ENTRIES);
    }

    #[test]
    fn search_cache_ignores_empty_results_to_prevent_poisoning() {
        let now = Instant::now();
        let mut cache = SearchCache::default();
        cache.insert("empty_key".to_string(), Vec::new(), now);
        assert!(cache.get("empty_key", now).is_none());
    }
}
