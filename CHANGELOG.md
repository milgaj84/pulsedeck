# Changelog

All notable changes to the PulseDeck project will be documented in this file.

---

## [1.7.2] - 2026-12-20

### Fixed
- **Crash-proofing playlist & HLS parsers (`src/audio/decode.rs`, `src/audio/hls.rs`, `src/audio/hls/playlist.rs`, `src/audio/hls/fetcher.rs`).** Replaced raw UTF-8 byte slicing (`trimmed[..7]`/`trimmed[..8]`) with char-boundary-safe prefix checks, switched HLS `idle_timeout` and `#EXT-X-MEDIA-SEQUENCE` arithmetic to saturating operations to prevent panics on hostile playlists, and capped consecutive stale HLS refreshes while abandoning workers on terminal `EngineLoop` transitions.
- **Audio device recovery & decoder guards (`src/audio/engine_loop_v2.rs`, `src/audio/output_manager.rs`, `src/audio/pcm_source.rs`, `src/audio/stream_source.rs`).** Cleared `needs_reconnect_on_resume` on device switch, gated `EngineEvent::Connected` to `Connecting`/`Buffering`, deferred `recovery_retries` reset until playback heartbeat advances to prevent infinite flapping loops, rejected `0`-channel/`0`-Hz PCM frames, and poisoned `StreamSource` after partial ICY metadata read failures.
- **Persistence & security hardening (`src/persistence.rs`, `src/saved_tracks.rs`, `src/status_file.rs`, `src/config_toml/io.rs`, `src/config_toml/parse.rs`, `src/config_toml/hot_reload.rs`, `src/app/persist.rs`, `src/favorites/library_impl.rs`).** Eliminated the missing-file window in `atomic_write`, stopped `saved_tracks.json` from silently wiping bookmarks on corrupt JSON (preserving `.corrupt-*` copies), added `.bak` recovery for `pulsedeck.toml`, suppressed self-triggered config hot-reloads, capped OSC 52 clipboard payloads to 32 KiB, isolated fallback status files per-UID while treating `pid: 0` as stale, warned on non-integer `reconnect_backoff_seconds` entries, and detected broken `library.json` symlinks.
- **Network, playlist, CLI & MPRIS hardening (`src/radio/client.rs`, `src/radio/library_check.rs`, `src/playlist.rs`, `src/cli.rs`, `src/cli/doctor.rs`, `src/mpris.rs`).** Capped Radio Browser JSON responses at 4 MiB and blocked HTTPS downgrade redirects, blocked loopback/private/link-local hosts in `library_check`, sanitized newlines on M3U export and required `http(s)://` on M3U import, switched `pulsedeck check` to `Library::load_existing()` and `pulsedeck export` to atomic writes, wired `[keybindings].path` and `pause_on_device_disconnect` into CLI/`doctor`, and deferred MPRIS track serial updates until D-Bus metadata calls succeed.
- **TUI state machine & Unicode width fixes (`src/app/library_filter.rs`, `src/ui/mini.rs`, `src/app/discover.rs`, `src/app/search.rs`, `src/ui/controls.rs`, `src/app/update.rs`).** Scoped `LibraryFilter` counts/bounds to the active genre and re-selected the playing station on confirm, switched mini-player truncation from UTF-8 byte lengths to character counts for Serbian/Cyrillic/emoji titles, fixed the unreachable `Discover fetch failed` error notice, triggered search refresh on history cycling (`↑`/`↓`), clamped `volume_bar_empty` against underflow, and stopped Discover from intercepting keys while modal overlays are open.
- **Dependency security updates (`Cargo.lock`, `SECURITY.md`).** Upgraded `rustls-webpki`, `serde_json`, `url`, `rustix`, `tokio`, `async-executor`, and `pin-project-lite` to resolve RustSec advisories and yanked crate warnings while keeping MSRV 1.89.0 compatibility.

---

## [1.7.1] - 2026-12-20

### Fixed
- **Audio device unplug resume & startup sync (`src/audio/engine_loop_v2.rs`, `src/app/startup.rs`, `src/app/settings.rs`).** Resuming playback after `DeviceDisconnected` now reopens the audio output device and reconnects the stream instead of issuing a no-op `resume()` on a stopped sink; `audio.pause_on_device_disconnect` is now synced to the audio engine at startup and exposed in the Settings overlay with full undo support.
- **Backup stream mirror metadata & reconnect handling (`src/app/audio_status.rs`, `src/app/playback.rs`).** ICY `TrackChanged` events arriving from a station's `backup_urls` mirror are now accepted instead of discarded as stale, reconnects target the active stream mirror while keeping failure tracking keyed to the primary URL, and `retry_stream` / `stop_playback` reset the backup index and sleep fade factor cleanly.
- **Non-blocking library health check & captive portal sniffing (`src/runtime.rs`, `src/app/playback.rs`, `src/radio/library_check.rs`).** Moved TUI library health checks off the UI thread onto a background worker so the interface stays responsive while scanning, added body sniffing for HTML captive portals served with non-HTML `Content-Type`, and blocked non-`http`/`https` redirect schemes.
- **Stale status file PID cleanup & atomic temp isolation (`src/status_file.rs`, `src/saved_tracks.rs`, `src/cli.rs`).** `pulsedeck status` now verifies whether the recorded PID is still alive and auto-cleans stale status files left by crashed processes; atomic writes now use PID-scoped temp filenames.
- **Reliable listening-time persistence (`src/app/playback.rs`, `src/app/update.rs`).** Replaced fragile `% 30 == 0` modulo checks with a dedicated `unsaved_listen_seconds` accumulator and flushed pending listening time on station switch, stop, quit, and shutdown.
- **Command Palette scrolling, Quick-Switcher filter clearing & UI hardening (`src/ui/command_palette.rs`, `src/app/command_palette.rs`, `src/ui/station_editor.rs`, `src/ui/sleep_timer.rs`, `src/ui/deck/meta.rs`).** Added a sliding viewport to the Command Palette so selections past 7 items scroll cleanly, auto-cleared active library filters when jumping to a hidden station via Quick-Switcher, expanded Station Editor popup height for 7 fields, added a fading-out indicator to the Sleep Timer overlay, and clamped `buffer_percent` in Signal Deck meta rendering to prevent subtraction overflow.

### Added
- **CLI `--dead-only` filter & keybinding registry parity (`src/cli.rs`, `src/keybindings/registry.rs`, `src/ui/help.rs`).** Added `pulsedeck check --dead-only`, registered `bookmark_current_track`, `copy_current_track`, `copy_station_url`, and `check_library_health` in `keybindings.json`, and documented `Ctrl+k` and `@group` in the Help overlay.
- **Expanded unit & regression tests (+26 tests).** Added targeted tests covering device-disconnect resume, startup sync, backup mirror ICY metadata, non-blocking library health checks, stale PID status cleanup, HTML captive portal sniffing, Command Palette scrolling and Quick-Switcher filter clearing, Station Editor validation, `enrich_matching_station` preservation, MPRIS `Quit` over D-Bus, and previously untested UI modules (`header.rs`, `deck/meta.rs`, `visualizer/braille.rs`, `stations/truncation.rs`).

---

## [1.7.0] - 2026-12-20

### Added
- **Sleep Timer Smooth Fade-Out**: Smoothly ramps volume down over the final 30 seconds before stopping playback and restores the user's target volume on stop or timer clear.
- **Per-Station Backup Stream Failover**: Added `backup_urls` to `Station` and Station Editor; when fast reconnect attempts exhaust on the primary URL, PulseDeck automatically fails over to configured backup mirrors.
- **Audio Device Disconnect Protection**: Added hot-reloadable `audio.pause_on_device_disconnect` (default `true`) so losing an active output device (such as unplugged headphones) pauses playback instead of blasting audio through fallback speakers.
- **Library Health Scanner (`pulsedeck check`)**: Concurrent dead-link and latency scanner available from both CLI (`pulsedeck check [--json]`) and the TUI Command Palette.
- **Custom Station Groups & `@group` Filtering**: Added `custom_tags` (`Groups` field in Station Editor) with dedicated `@group` library filtering and full display in Station Details.
- **Track Bookmarks & OSC 52 Clipboard**: Save liked tracks to `saved_tracks.json` and copy the current track title or station URL to the clipboard via OSC 52 (with tmux passthrough) from the Command Palette.
- **Waybar / Polybar / tmux Status Integration**: Atomic runtime status JSON file (`pulsedeck-status.json`) and `pulsedeck status [--json|--format <tpl>]` CLI subcommand.
- **MPRIS Quit Support**: Exposed `CanQuit` and `Quit` over D-Bus on Linux/BSD desktop media controllers.
- **Fuzzy Quick-Switcher & Listening Statistics**: Command Palette (`:` or `Ctrl+k`) now fuzzy-matches and launches library stations directly; local `play_count` and `listen_seconds` now drive `Most Played` sorting and appear in Station Details and Playback Doctor.

## [1.6.2] - 2026-12-20

### Fixed
- **Preserved tokenized and query-string URLs in `.m3u` playlists (`src/audio/decode.rs`).** Fixed playlist line parsing so stream URLs containing `=` query parameters (such as `?token=...&bitrate=192` or relative `mirror.mp3?key=1`) are no longer mistaken for `.pls` `Key=Value` metadata entries and dropped.
- **Blocked ANSI OSC terminal-title injection in ICY metadata (`src/audio/metadata.rs`).** Extended escape-sequence stripping in `clean_title` to remove both CSI (`ESC [ ...`) and OSC (`ESC ] ... BEL` / `ESC \`) sequences from untrusted stream titles.

### Added
- **Expanded regression test suite across decode, metadata, volume, audio status, spectrum UI, and integration flows.** Added tests covering tokenized/relative `.m3u` resolution, empty `.pls` handling, BOM HTML detection, OSC title-injection stripping, apostrophes in `StreamTitle`, perceptual volume monotonicity, `auto_recoveries` tracking, floating peak-hold spectrum rendering at normal and degenerate terminal sizes, and visualizer AGC/peak-hold reset on station switch.

---

## [1.6.1] - 2026-12-20

### Fixed
- **True click-free resume fade-in (`src/audio/volume.rs`, `src/audio/engine_loop_v2.rs`).** Added `VolumeRamp::begin_fade_in_from_zero` and applied the initial muted ramp step before unpausing the sink so `AudioCommand::Resume` genuinely glides up from silence instead of resuming instantaneously at full steady-state volume.
- **Control-character and ANSI-escape sanitization in ICY metadata (`src/audio/metadata.rs`).** Blocked C0/C1 control characters during numeric HTML entity decoding (`&#x1b;`, `&#0;`, `&#7;`) and stripped ANSI CSI escape sequences and stray control bytes in `clean_title` to protect the terminal UI, song history, and notifications from malformed stream metadata.
- **Prevented empty search cache poisoning and tightened mirror connect timeout (`src/radio/client.rs`).** Stopped caching empty `[]` Radio Browser responses so degraded mirrors cannot mask valid searches for 90 seconds, and added a 3-second `connect_timeout` for faster failover off dead mirrors.
- **Visualizer non-finite sample firewall and clean station-switch reset (`src/app/visualizer/mod.rs`, `src/app/playback.rs`).** Clamped and sanitized `NaN`/`Inf` samples before Hanning windowing/FFT so spectrum peaks and AGC can never be poisoned, and reset `visualizer_peak_holds` and `visualizer_agc_gain` whenever a new station starts playing.
- **Expanded human-readable status bar error mapping (`src/ui/controls.rs`).** Added plain-language status messages for TLS/certificate failures, redirect loops/blocked redirects, connection resets/broken pipes, and HTTP `401`/`410`/`429`.

---

## [1.6.0] - 2026-12-20

### Changed
- **Perceptual (hi-fi) volume curve and click-free transitions (`src/audio/volume.rs`).** Mapped logical `0..100%` volume through a quadratic perceptual taper (`v^2`) for fine low-level listening control (10% = -40 dB, 50% = -12 dB, 100% = 0 dB) and smoothly glided steady-state volume changes so adjustments never click.
- **Resilient ICY metadata decoding and cleanup (`src/audio/metadata.rs`, `src/audio/stream_source.rs`).** Replaced strict UTF-8 rejection with NUL trimming plus Windows-1252/ISO-8859-1 fallback so European and regional Shoutcast/Icecast stations display track titles reliably, and added HTML entity unescaping (`&amp;`, `&#39;`, `&quot;`, numeric entities) and whitespace normalization.
- **Smart Radio Browser mirror selection and TTL search cache (`src/radio/client.rs`).** Remembers the last healthy mirror (sticky preference), places failed mirrors on a 45-second cooldown while keeping them as last-resort fallbacks, and caches recent search results in memory (90 s TTL, 64-entry cap) for instant repeat queries.
- **Adaptive TUI render cadence (`src/main.rs`, `src/app/startup.rs`).** Maintains full frame rate during active playback, visualizer decay, and async lookups, while automatically relaxing to a 200 ms power-saving poll cadence when paused or stopped (waking immediately on any key, paste, or resize event).
- **Studio visualizer polish and exact EQ auto-preamp readout (`src/app/visualizer/mod.rs`, `src/ui/deck/visualizer/spectrum.rs`, `src/ui/equalizer.rs`).** Added smooth adaptive auto-gain (AGC) and slowly drifting peak-hold caps (`▔`) to the spectrum analyzer, and displayed the exact auto-preamp headroom attenuation in dB (e.g. `On (-6 dB)`) in both the Equalizer overlay and Playback Doctor.
- **Jittered auto-reconnect and richer Playback Doctor recovery telemetry (`src/app/reconnect.rs`, `src/app/audio_status.rs`, `src/app/types.rs`, `src/ui/playback_doctor.rs`).** Added bounded ±20% jitter to reconnect backoff and slow-poll intervals to avoid thundering-herd retries, tracked session `auto_recoveries`, and surfaced live recovery mode and recovery counts in Playback Doctor (`D`).

---

## [1.5.6] - 2026-12-20

### Added
- **Playback progress heartbeat watchdog (`src/audio/pcm_source.rs`, `src/audio/engine_loop_v2.rs`, `src/audio/decode.rs`, `src/audio/hls.rs`).** `HeartbeatProcessor` advances an atomic frame counter on every decoded audio frame; if playback is `Playing` (unpaused) and makes zero forward progress for 15 seconds (e.g. half-open TCP socket or silently dead stream), the engine automatically triggers output recovery instead of sitting silently forever.
- **Two-stage auto-reconnect with silent background slow-poll and live countdown (`src/app/reconnect.rs`, `src/ui/model.rs`, `src/ui/controls.rs`).** After fast backoff attempts (`3s, 6s, 12s`) are exhausted, PulseDeck transitions into a quiet 30-second background recovery poll that automatically resumes playback once the network or station comes back, while displaying the live retry countdown in the status bar.
- **Automatic `.pls` and non-HLS `.m3u` stream resolution with mirror fallback (`src/audio/decode.rs`).** Direct playlist URLs returned by Radio Browser or saved stations are parsed on the fly and tried across up to 5 HTTP/HTTPS mirror entries when the primary server is unreachable.
- **Consistent `Ctrl+u` input clearing (`Action::ClearInput`) across all text inputs (`src/action.rs`, `src/event.rs`, `src/keybindings/`, `src/app/`).** Pressing `Ctrl+u` now clears the active query or field in Search (`/`), Library Filter (`Ctrl+l`), Command Palette (`:`), EQ Save Preset (`s`), and Station Editor.

### Changed
- **Resilient stream HTTP client (`src/audio/decode.rs`).** Added a single silent 350 ms retry on transient HTTP `502`/`503`/`504` and connection reset errors, enforced a strict 5-hop HTTP/HTTPS-only redirect policy, and rejected `text/html` / captive-portal responses with a clear error before feeding them to the decoder.
- **Human-readable playback errors in the status bar (`src/ui/controls.rs`).** Raw Rust/TCP/HTTP error strings (DNS lookup failures, connection refused, TLS errors, 404/403/503, timeouts, captive portals) are translated into concise plain-language status messages while preserving full technical details in Playback Doctor (`D`).

---

## [1.5.5] - 2026-12-20

### Fixed
- **Fixed premature `"Reconnect failed"` on the final reconnect attempt (`src/app/reconnect.rs`).** Tracked `in_flight` state so `drive_reconnect` no longer aborts the final reconnect attempt 16 ms after launching it while it is still connecting. Also eliminated a potential integer-underflow panic if `backoff_seconds` is empty, synced the equalizer on reconnect, and recorded accurate attempt counts in Playback Doctor diagnostics.
- **Prevented stale `intentional_stop` from blocking auto-reconnect (`src/app/playback.rs`, `src/app/audio_status.rs`).** Starting playback from any entry point (library, search, discover, recent, reconnect, startup, or station editor) now immediately clears `intentional_stop`, and `AudioStatus::Playing` resets `reconnect_attempts` to `0`.
- **Panic-isolated audio output backend (`src/audio/output_manager.rs`).** Wrapped `cpal`/`rodio` device open, strict switch, reopen, and sink creation inside `panic_guard::run_quiet` so a backend panic on hot-unplugged or flaky audio hardware turns into a recoverable `EngineError::Output` instead of killing the audio engine thread.
- **`EINTR` resilience across live stream reads and packet demuxing (`src/audio/stream_source.rs`, `src/audio/symphonia_backend.rs`).** Transparently retries `ErrorKind::Interrupted` (e.g. from terminal resize `SIGWINCH`) while still honoring generation cancellation immediately.
- **Higher mid-stream glitch tolerance and finite sample guard (`src/audio/symphonia_backend.rs`, `src/audio/pcm_source.rs`).** Raised consecutive corrupt-packet tolerance from 3 to 16 frames to survive Icecast/Shoutcast ad splices, sanitized non-finite decoded samples to `0.0`, and capped consecutive empty decoder frames at 64 to prevent audio-thread spin loops.

---

## [1.5.4] - 2026-12-20

### Fixed
- **Self-healing DSP biquad guard against NaN/Inf frames.** `BiquadState::process` now sanitizes non-finite input samples to `0.0` and resets its delay registers (`z1`/`z2`) if the filter output ever becomes non-finite, preventing a single corrupt decoded frame from permanently poisoning EQ audio output.
- **Closed IPv4-mapped IPv6 and CGNAT SSRF gaps in `mpris:artUrl`.** `validated_https_art_url` now unwraps IPv4-mapped IPv6 addresses (`::ffff:127.0.0.1`, `::ffff:169.254.169.254`, etc.) and blocks RFC 6598 CGNAT (`100.64.0.0/10`) in addition to loopback, RFC 1918 private, link-local, multicast, and IPv6 ULA ranges.
- **UTF-8 BOM stripping in M3U playlist imports.** `from_m3u` now strips leading UTF-8 byte order marks (`\u{feff}`) so playlists exported by Windows tools parse cleanly.
- **Consistent Unicode character bounds across all text inputs.** Library Filter (`Ctrl+l`) now counts Unicode characters instead of UTF-8 bytes, and Search (`/`) and Command Palette (`:`) enforce a 128-character limit for both typed and pasted text.

### Improved
- **Comprehensive v1.5.4 hardening test suite (2000+ tests).** Added property-based DSP stability tests, audio engine EQ clamping tests, IPv6/CGNAT SSRF tests, MPRIS Unicode dash splitting tests, M3U proptest fuzzing, malformed TOML EQ preset recovery tests, Serbian/emoji cursor-editing tests, and end-to-end Smart Auto EQ, Edit/Remove/Undo, Command Palette, and 80x24 overlay rendering integration tests.

---

## [1.5.3] - 2026-12-20

### Fixed
- **Clean up dangling custom EQ preset references on delete.** Deleting a user-saved EQ preset (`d`) now sweeps all saved stations in `library.json` and the global config so any profile referencing the deleted preset name falls back to `"custom"` while keeping its 5-band curve intact.
- **Sync equalizer on station removal and undo (`f` / `u`).** Removing or restoring a playing station with a per-station EQ override now immediately updates the live audio engine.

### Improved
- **Updated in-app Help (`h`).** Added documentation for `EQ Mode`, `EQ Auto-Preamp`, EQ overlay shortcuts (`p`/`P`, `m`, `a`, `s`, `d`, `c`), and Station Editor `Ctrl+t` URL testing and paste support.
- **Property-based TOML round-trip fuzzing for Smart EQ.** Extended `config_validation_round_trip` proptests to fuzz `eq_enabled`, `eq_mode`, `eq_auto_preamp`, `eq_bands`, and `[audio.eq_presets]`.

---

## [1.5.2] - 2026-12-20

### Fixed
- **Complete equalizer hot-reload (`pulsedeck.toml`).** Live config reload now updates `eq_mode`, `eq_auto_preamp`, and `[audio.eq_presets]` in addition to `eq_enabled`, `eq_preset`, and `eq_bands`.
- **Full `keybindings.json` support for 1.5.1 actions.** Registered all Smart EQ and Station Editor actions (`eq_cycle_mode`, `eq_toggle_auto_preamp`, `eq_cycle_preset_prev`, `eq_clear_station_profile`, `eq_start_save_preset`, `eq_delete_preset`, `eq_save_input`, `station_editor_test_url`, `station_editor_clear_field`, `station_editor_delete_word`, and cursor movement actions) in the keybinding parser.
- **Accurate `Test URL` (`Ctrl+t`) stream probing.** Validates URL scheme/host before connecting and rejects non-audio responses (`text/html`, `application/json`, `image/*`, `video/*`) with a clear error instead of reporting a false-positive `HTTP 200`.
- **Removed duplicate `sync_equalizer()` calls** during playback start and search audition/confirm.
- **Sanitized per-station EQ values on library load.** Clamps `eq_bands` from `library.json` to `[-12, 12]` dB and trims `eq_preset` and `favicon`.

### Improved
- **Bracketed Paste across all text inputs.** Terminal clipboard pasting (`Event::Paste`) now works in Search (`/`), Library Filter (`Ctrl+l`), Command Palette (`:`), and EQ Save Preset (`s`), in addition to the Station Editor, with newline stripping and length bounds.
- **Equalizer visibility in Station Details (`i`), Playback Doctor (`d`), and Command Palette (`:`).** Station Details now displays the effective or per-station EQ profile, the TUI Playback Doctor reports live EQ mode and Auto-Preamp status, and Command Palette includes quick commands to toggle EQ, cycle EQ mode, toggle Auto-Preamp, and reset EQ to Flat.

---

## [1.5.1] - 2026-12-20

### Added
- **Smart Equalizer 2.0 (`E`).** Three EQ modes (`Global`, `Per-Station`, and `Smart Auto`) with clear precedence (`Per-Station override > Smart Auto by genre/tags > Global`), a live `Source:` indicator in the EQ overlay, and a compact `[EQ: ...]` chip in the main status bar.
- **10 built-in radio presets & custom user presets.** Expanded built-in presets to `Flat`, `Warm`, `Vocal`, `Bass Boost`, `Late Night`, `Rock`, `Jazz`, `Electronic`, `Acoustic`, and `Talk / News`. Save (`s`) and delete (`d`) up to 32 custom presets under `[audio.eq_presets]` in `pulsedeck.toml`, cycle presets with `p`/`P`, switch modes with `m`, toggle auto-preamp with `a`, and clear a station's override with `c`.
- **Click-free EQ DSP & Auto-Preamp headroom protection.** Switching presets, stations, or bypass now glides smoothly over ~20 ms with zero audible clicks or pops. Auto-Preamp (`eq_auto_preamp = true` by default) automatically attenuates headroom when bands are boosted so audio never clips even with loudness normalisation off.
- **Station Editor upgrades (`n` / `Ctrl+e`).** Added an optional `Tags` field (comma-separated, preserved alongside favicon and per-station EQ on edit), per-field cursor movement (`Left`/`Right`/`Home`/`End`/`Ctrl+a`/`Ctrl+e`), `Ctrl+u` clear field, `Ctrl+w` delete word, terminal Bracketed Paste support for pasting stream URLs cleanly, and async **Test URL** (`Ctrl+t`) to probe HTTP status, content type, and bitrate before saving.
- **Settings & diagnostics integration.** Added `EQ Mode` and `EQ Auto-Preamp` rows to Settings (`,`, still fits standard 80x24 terminals) and expanded `pulsedeck doctor` and `pulsedeck config init` to report EQ mode, auto-preamp, custom preset count, and per-station EQ profiles.

### Improved
- **Active-stream URL migration on edit.** Editing the stream URL of the currently playing station now updates the active playback URL and reconnects cleanly without stranding playback on the old URL.
- **Hardened MPRIS artwork validation (`mpris:artUrl`).** Strict `Url` + `IpAddr` validation rejects `localhost`, `.local`/`.internal` hosts, private/loopback/link-local/multicast IPs, embedded credentials (`user:pass@`), and oversized URLs (>512 chars).
- **Smarter MPRIS track splitting.** Supports en-dash (`–`) separators in addition to `" - "` and avoids splitting when the left side matches the station name.

---

## [1.5.0] - 2026-12-20

### Added
- **Pure-Rust 5-band graphic equalizer (`E`).** Shape live audio across 60 Hz (low shelf), 250 Hz, 1 kHz, 4 kHz (peaking), and 12 kHz (high shelf) from -12 to +12 dB with built-in presets (`Flat`, `Warm`, `Vocal`, `Bass Boost`, `Late Night`, and `Custom`). Runs in the PCM pipeline before loudness normalisation and volume control, applies live without restarting streams, persists to `pulsedeck.toml` (`eq_enabled`, `eq_preset`, `eq_bands`) with hot-reload, and adds zero new crate dependencies.
- **Manual Add & Edit Station modal (`n` / `Ctrl+e`).** Add custom internet radio streams directly inside the TUI (Name, Stream URL, Genre, Country) or edit any saved station in place, with URL validation, automatic migration of favorites/preset slots when a URL changes, immediate persistence to `library.json`, and matching Command Palette entries.
- **Station artwork in Linux/BSD desktop media widgets (`mpris:artUrl`).** Station favicons from Radio Browser are now stored on saved stations and published as `mpris:artUrl` (strictly validated `https://` URLs) so GNOME, KDE, lock screens, and `playerctl` display station logos alongside track metadata.

### Fixed
- **Smooth glide when switching loudness normalisation off mid-stream.** Turning loudness normalisation off while a station was playing used to jump straight back to 0 dB on the next frame, causing an audible click or level jump. The gain now glides linearly back to 0 dB at 120 dB/s (at most 100 ms) before resetting.
- **No stale loudness gain in the Playback Doctor.** Stopping playback, encountering an error, or switching to a new station now resets the reported gain, and the Playback Doctor only shows the live gain while playing or paused.
- **Multichannel AAC in MP4/fMP4 fails fast.** `HeAacDecoder::try_new` now inspects the `AudioSpecificConfig` channel configuration (not only ADTS headers) and rejects >2-channel streams up front as unsupported instead of failing repeatedly per packet.
- **MPRIS `Pause` works while connecting.** Desktop media widgets show `Connecting` as playing; clicking Pause during connection now cancels the pending stream instead of being ignored.

### Improved
- **`media_controls` hot-reloads without restart.** Toggling `media_controls` in `pulsedeck.toml` now starts or stops the MPRIS D-Bus service live.
- **Settings overlay fits standard 80×24 terminals.** The settings popup now expands up to the terminal margins on smaller windows and switches to compact single-line rows when height is tight, instead of showing "Settings Too Compact".
- **Cleaner MPRIS track metadata.** Tracks formatted as `"Artist - Song"` are now split into `xesam:artist` and `xesam:title`, with the station name in `xesam:album` (plain titles without a separator keep the station as artist).
- **`pulsedeck doctor` reports 1.5.x audio & media settings.** Adds loudness normalisation and 5-band equalizer status to the Audio section and MPRIS / D-Bus session bus detection to the Configuration section.

### Changed
- Moved `rodio`'s `symphonia-all` feature to `[dev-dependencies]` (only used by a decoder comparison test) and removed the redundant `package.homepage` field from `Cargo.toml`.

---

## [1.4.0] - 2026-10-15

### Added
- **Full-quality HE-AAC and HE-AAC v2.** About a quarter of popular AAC stations (Q-music, JOE, KIIS FM, NHK, RTL, Kisstory and many more) broadcast HE-AAC, whose upper half of the spectrum is carried as a compact "spectral band replication" layer (and, for v2, the second stereo channel as "parametric stereo"). Symphonia decodes only the core, so these stations played at half the sample rate (22.05 or 24 kHz) and sounded dull, and v2 stations came out mono. They are now decoded in full, at 44.1 or 48 kHz and in stereo, with the pure-Rust `rusty_aac` decoder (pinned to one exact version). If that decoder cannot start for a stream, PulseDeck falls back to Symphonia's AAC-LC decoder, as before. Checked against FFmpeg's decoding of three real station captures: same length, no offset, 133 dB signal-to-error ratio. This also covers HE-AAC in HLS (MPEG-TS and fragmented MP4), where HE-AAC variants are no longer ranked below AAC-LC ones.
- **Loudness normalisation across stations (on by default).** Stations differ a lot in how loud they are mastered: ten stations measured between -10 and -26 LUFS, a spread of more than 15 LU, so every station change meant reaching for the volume key. PulseDeck now measures the short-term loudness (EBU R128) of what is playing and moves the gain toward a target of -16 LUFS, slowly enough not to be noticed (cuts over a few seconds, boosts more slowly and never faster than 1 dB per second), by at most 12 dB down and 9 dB up, frozen while a stream is silent, with a peak limiter at -1 dBFS so a boosted signal cannot clip. The same ten stations now land within 2.2 LU of each other. It works on every kind of stream, applies before the visualizer and the volume control, and takes effect on the stream that is already playing. Turn it off or change the target (-14, -16, -18, -23) in Settings (`,`), with "Toggle loudness normalisation" in the command palette (`:`) or the `toggle_loudness` key binding action, or in `pulsedeck.toml` (`[audio] loudness_normalization`, `loudness_target_lufs`). The Playback Doctor shows the gain being applied.
- **Media keys and desktop controls on Linux and the BSDs (MPRIS).** PulseDeck now shows up to the desktop as a media player, so the keyboard's play/pause, next and previous keys, the GNOME and KDE media widgets, lock-screen controls and `playerctl` work with it, and the widget shows the station and song. Next and previous move to the next or previous station in the list on screen. Commands work whatever overlay is open. It runs on its own thread, needs only a D-Bus session bus, and is silent if there is none. Switch it off with `media_controls = false` under `[ui]`, or build without the default `mpris` cargo feature. macOS and Windows media keys are not part of this release.

### Changed
- **Loudness normalisation is on by default**, so stations will sound different after updating: loud ones quieter, quiet ones louder, within -12 to +9 dB. To keep the old behaviour, turn "Even Out Station Loudness" off in Settings (`,`) or set `loudness_normalization = false` under `[audio]`.
- The settings overlay has two more rows and uses more of the screen height; it still fits a 28-row terminal.
- New dependencies: `rusty_aac` (HE-AAC decoding, pinned to one exact version), `ebur128` (loudness measurement) and, on Linux and the BSDs, `mpris-server` with `async-io` and `futures-lite` (media controls).

### Improved
- The manual real-station test (`PULSEDECK_HLS_URL=<url> cargo test manual_real_hls -- --ignored --nocapture`) now also prints the loudness of what it decoded and the gain applied; `PULSEDECK_SECONDS=<n>` listens longer and `PULSEDECK_LOUDNESS=off` switches the leveller off.

---

## [1.3.2] - 2026-10-15

### Fixed
- **Streams PulseDeck cannot identify fail in seconds, not minutes.** The format probe may read up to 1 MiB, which on a live stream of 16-32 KB/s kept a station on "Connecting" for a minute or more before any error. Identification is now cut off after 512 KiB or 20 seconds, with the message "no recognisable audio format found in the stream". A large cover-art tag at the start of a stream is still fine.
- **Junk "now playing" titles no longer show up as songs.** Some stations send bookkeeping instead of a track. iHeart streams wrap the song as `Artist - text="Song" song_spot="M" MediaBaseId=...` (or `title="Song",artist="Artist",url="..."`), and also send station promos, podcast ads and `Spot Block End` markers the same way; others send placeholders such as `_` or `9999999 - 9999999`. These used to appear in the title line, the history and desktop notifications. iHeart titles now read `Artist - Song`, and promos, ad markers and placeholders become "no track". Applies to ICY metadata and HLS timed metadata. Titles that are real, including purely numeric ones like `1999`, are left alone.

---

## [1.3.1] - 2026-10-15

### Fixed
- **Many AAC radio stations that never played now do.** About a quarter of popular plain AAC streams (Europe 1, iHeart stations such as KIIS FM, talkSPORT, Times Radio, Q-music, Kisstory, SomaFM's AAC streams and many more) use the MPEG-2 form of the ADTS header, or frames with a CRC. The Symphonia decoder only reads the MPEG-4 form without a CRC, so the probe found nothing and, on a live stream, kept reading: the station sat on "Connecting" forever. This affected every earlier version. PulseDeck now recognises these streams from their first frames and rewrites the headers on the fly (HLS already did this); ordinary AAC streams are left alone. Verified on 12 real stations that did not play before, with track titles.

### Improved
- **A stream that fails while playing says why.** If a decoder crashes or gives up after playback has started (a damaged stream, an Ogg track change to a codec that cannot be played, a stream that turns to junk), the player now shows the reason, and stops retrying when it can never work, instead of just going quiet.
- **Fragmented MP4 stations show "MP4"** as their codec instead of "Auto-detected".
- The manual real-station test (`PULSEDECK_HLS_URL=<url> cargo test manual_real_hls -- --ignored --nocapture`, which works for any stream, not just HLS) now prints why a connection failed.

### Changed
- rodio's own built-in decoders (`claxon`, `lewton`, `hound` and the `ogg` crate) are no longer built; PulseDeck has decoded everything through Symphonia since 1.3.0. Seven fewer dependencies.

---

## [1.3.0] - 2026-10-15

### Added
- **Opus stations play.** Opus streams (Ogg Opus, mono and stereo) are decoded with libopus, including chained streams whose channel count changes between tracks, and the stream's output gain is applied. Opus stations are no longer marked unplayable. Opus with more than two channels still reports "not supported". libopus is compiled into PulseDeck, so building from source (`cargo install`) now needs CMake and a C compiler.
- **HLS fMP4/CMAF streams play.** Playlists with `#EXT-X-MAP` and fragmented MP4 segments (AAC, MP3 or Opus) are demuxed in-house and fed to the decoder as the same continuous stream the MPEG-TS path produces, so titles, AES-128 decryption and everything else work unchanged. The init segment is fetched once and cached; `#EXT-X-BYTERANGE` is supported, including the common layout where init section and fragments share one file (previously a byte-range playlist silently downloaded the whole file for every segment and played the wrong audio). Opus in fMP4 is converted to Ogg Opus. Other fMP4 codecs (such as AC-3) are still reported as "not supported".
- **HLS SAMPLE-AES streams play.** Playlists with `#EXT-X-KEY:METHOD=SAMPLE-AES` and a plain (`identity`) key are decrypted: AAC in MPEG-TS (stream type 0xCF or 0x0F), packed audio, and fMP4 audio protected with `cbcs` (per-sample or constant IVs, subsamples and block patterns). Only the audio samples are encrypted in this format, so decryption happens per frame after demuxing. Verified against real streams made by Shaka Packager (and decrypted identically by ffmpeg). A missing `IV` attribute uses the media sequence number, as for AES-128. MP3 with SAMPLE-AES is not covered by Apple's format and reports "not supported".
- **Clearer errors for protected streams.** DRM key formats (FairPlay, Widevine, PlayReady) now report "DRM-protected streams are not supported" and unknown methods name themselves (for example "SAMPLE-AES-CTR encryption is not supported"). When a playlist lists a plain key next to DRM ones (multi-DRM), the plain key is used.
- **AC-3 and E-AC-3 play** (Dolby Digital and Digital Plus), as plain radio streams and in HLS (MPEG-TS with ATSC or DVB signalling, packed audio and fragmented MP4, with or without SAMPLE-AES). They are decoded in-house by the pure-Rust `oxideav-ac3` crate (new dependency, MIT) and surround sound is mixed down to stereo. Streams are recognised by their frames, so a wrong content type does not matter, and a stream that is joined in the middle of a frame is found. Checked against real streams from ffmpeg and Shaka Packager; SAMPLE-AES AC-3/E-AC-3 decrypts to exactly the original frames. E-AC-3 streams with dependent substreams (7.1 and Atmos-style) are assembled and decrypted as the specifications describe, but could not be tested against a real stream, and only the main program of a multi-program stream is played.

### Fixed
- **Chained Ogg streams keep playing across track changes.** Icecast Ogg streams that start a new logical stream for each track (sometimes with a different sample rate) used to stop at the first track change. PulseDeck now drives Symphonia directly instead of through rodio's decoder, follows the change and switches format at the exact frame boundary.
- **Streamed fragmented MP4 no longer crashes the decoder.** rodio treated the live stream as seekable and asserted "unreachable"; the stream is now read in order and plays.
- **AltGr characters can be typed in search (Windows).** Windows reports AltGr as Ctrl+Alt, and search dropped any character typed with Ctrl or Alt, so `@`, `{`, `ł`, `đ` and similar could not be typed on German, Polish, Serbian and other layouts. Ctrl+Alt together now types the character; Ctrl or Alt alone still act as shortcuts (Alt+`-`/`+`/`m` for volume and mute).

### Dependencies
- Bumped `rustls` to 0.23.46 in `Cargo.lock` (RUSTSEC-2026-0346 to 0349). It is not compiled into PulseDeck (TLS comes from the platform via `native-tls`); the bump keeps the audit clean.

---

## [1.2.2] - 2026-10-14

### Fixed
- **Preset slot keys work.** Alt+1–5 (play slot) and Ctrl+1–5 (assign the playing station to a slot) were documented but had no default binding, so they did nothing.
- **Shifted keys work.** Terminals report Shift for uppercase and shifted characters, which stopped `G` (finish a number jump) and `S` (cycle sort mode) from matching, and on Windows also `?`, `:`, `*` and `+`. Bindings for a character now match with or without Shift; a custom binding that names `Shift` explicitly still works. `S` is now listed in the help overlay and the README.
- **`j` and `k` can be typed in the library filter.** They were bound to move the selection, so filtering for `jazz` searched for `azz`. Use ↑/↓ to move while filtering.
- **Library-filter footer.** While filtering, the footer no longer advertises Normal-mode keys that now type into the filter; it shows ↑↓ Move, Enter Play, Esc Back. The Space hint now says "Pause" (it never stopped playback).
- **No panic when saving a config with a malformed section.** If `pulsedeck.toml` had a non-table value for `audio`, `ui`, `playback`, `keybindings` or `discover` (for example `ui = "x"`), the app started but panicked on the next settings or volume save. The bad value is now replaced by a proper section.

---

## [1.2.1] - 2026-10-14

### Fixed
- **Multi-word search queries.** In worldwide search, Space was bound to "audition the highlighted result", so it was impossible to type a query such as `radio paradise`. Space now types a space, and audition moved to **Tab** (Ctrl+Enter still works where the terminal supports it). The help overlay, the footer hint, the search panel titles, the first-run onboarding card and the README all show the new key. If you use a custom `keybindings.json`, check that it does not bind Space in search mode.

---

## [1.2.0] - 2026-10-09

### Added
- **AES-128 encrypted HLS streams play.** Playlists with `#EXT-X-KEY:METHOD=AES-128` are decrypted per segment (the key is fetched once and cached, rotated keys are followed, the IV is the playlist's `IV` or the segment's media sequence number). Verified against segments encrypted by two independent implementations, ffmpeg and OpenSSL. SAMPLE-AES and DRM key formats (such as FairPlay) are still reported as "not supported". Adds the `aes` and `cbc` RustCrypto crates (and a few small dependencies of theirs).
- **Track titles for HLS stations.** Stations that publish "now playing" information as ID3 timed metadata (a metadata stream in MPEG-TS, or ID3 tags in front of packed-audio segments) now show their artist and title, exactly like ICY stations do, and respect the stream-metadata setting. Titles are announced once per change. RTL, for example, shows the current show and presenter; stations that publish no metadata (France Inter, BBC Radio 4) show none, as before.

### Improved
- **Clearer failures for encrypted or broken HLS streams.** A short stream whose segments all fail now reports the real reason (for example "encryption key unavailable" or "could not decrypt a segment") instead of ending with a vague "stream ended before sending audio data".

---

## [1.1.1] - 2026-10-09

### Fixed
- **Ogg Vorbis stations now play.** The build had no Ogg demuxer, so every Ogg stream failed with "probe failed: end of stream" even though Ogg/Vorbis was listed as supported. The Ogg demuxer is now enabled (one new small dependency, `symphonia-format-ogg`).
- **Opus is reported honestly.** Symphonia has no Opus decoder, so Opus stations are marked unplayable up front, and Opus streams inside Ogg fail with "Opus audio is not supported" instead of a confusing probe error. They are not retried.
- **A decoder panic can no longer hang a connection.** Some container formats make a third-party decoder panic (a streamed fragmented MP4 did). The panic is now caught, reported as a normal "not supported" error, and kept off the screen. Previously the engine would wait forever in "Connecting".
- **Retired Radio Browser mirrors**: `nl1` and `at1` no longer exist (they do not resolve in DNS). They are removed and the project's round-robin name, `all.api.radio-browser.info`, is added, so mirrors that come back are used without a new release.

### Improved
- **Stream description in the Playback Doctor**: a new "Stream" row shows what is actually playing, for example `HLS AAC · 48 kHz · stereo`, which makes HE-AAC (half sample rate) and other format surprises visible.

### Internal
- **Tests no longer touch your real configuration.** Test builds resolved the config directory exactly like the app, so running `cargo test` rewrote `ui-state.json` (volume, mute, layout, visualizer) and re-saved `library.json` in the developer's real `~/.config/pulsedeck`, and made tests flaky depending on those saved values. Test builds now use a per-process scratch directory, start from default UI state, history and keybindings, and clean up stale scratch folders. Installed copies of PulseDeck were never affected.

---

## [1.1.0] - 2026-10-09

### Added
- **HLS (`.m3u8`) streams**: stations that publish an HLS playlist now play. Master playlists are resolved to the lowest-bandwidth audio variant (AAC-LC and MP3 preferred over HE-AAC), live playlists start three segments from the live edge and refresh on the target duration, and segments can be MPEG-TS (AAC or MP3) or "packed" raw AAC/MP3. HLS is recognised from the playlist content type, a `.m3u8` URL, or the playlist body itself, so imported M3U entries work too. Encrypted, fMP4/CMAF, video-only and AC-3/E-AC-3 streams stop with a clear "not supported" message instead of retrying. No new dependencies: the MPEG-TS demuxer is built in. There are no track titles for HLS stations.
- **`pulsedeck doctor`**: headless diagnostics for bug reports. Reports the config paths in use (and any legacy `driftfm` data), `pulsedeck.toml` and keybindings validity, audio output devices and the configured device, and library size. `--network` also probes the Radio Browser servers (one dead mirror is only a warning while another answers). It is read-only (no migration, seeding or writes) and exits with status 1 when a check fails.

- **Prebuilt binaries** are attached to each GitHub Release for Linux x86_64, macOS (Intel and Apple Silicon) and Windows x86_64, with SHA-256 checksums.

### Improved
- **No pointless reconnects**: HLS streams that can never play (encrypted, fMP4, video-only) are not retried, and the Doctor says so.
- **WMA/ASF stations** are marked unplayable up front with a clear message instead of failing to decode (Symphonia has no WMA decoder).
- **Playback Doctor "switch output device" fix** is only offered when another device exists, and its label names the target (for example "Switch to USB DAC"). The device list is cached, so rendering never touches audio hardware.
- The Doctor footer and the help overlay mention the `1-9` fix keys.
- **Automatic GitHub Releases**: pushing a `v*` tag now creates the GitHub Release from the matching changelog section.
- **Clearer publish failure**: the crates.io publish job stops early with a message when `CARGO_REGISTRY_TOKEN` is not set.

### Security
- **Weekly dependency audit**: a scheduled workflow runs `cargo audit` and `cargo deny check` every Monday, so new advisories surface without a push.

### Removed
- Unused overlay and scroll animation state (it was advanced every frame but never rendered).

### Internal
- `RELEASING.md` documents the release automation, the required secret and the weekly audit.

---

## [1.0.1] - 2026-10-08

### Added
- **Playback Doctor fixes are runnable**: press the number next to a suggested fix to run it (retry the stream or switch to the next output device). Progress shows as ⏳, ✓ or ✗ next to the fix.
- **Startup audio check in the Playback Doctor**: a new "Audio check" row shows whether an output device was found at launch.
- **XDG config on macOS**: `$XDG_CONFIG_HOME` and `~/.config` are checked before `~/Library/Application Support`. Contributed by @ivansaul (#64).

### Improved
- "Stream may be unreachable" in the Playback Doctor now offers a retry fix.
- Config lookup picks the location that actually holds the file, so an empty `~/.config/pulsedeck` cannot hide an existing config.

### Security
- Update `ratatui` to 0.30.2 (`lru` 0.18.5, RUSTSEC-2026-0253), `rustls` to 0.23.45 (RUSTSEC-2026-0285) and `event-listener` to 5.4.2 (RUSTSEC-2026-0221).

### Internal
- Removed unused `History::load` and stale `#[allow(dead_code)]` markers; test-only helpers are now `#[cfg(test)]`.

---

## [1.0.0] - 2026-09-03

### Added
- **Crash-resistant atomic file persistence (`src/persistence.rs`)**:
  - Replaces direct truncated file writes with an atomic tempfile write, buffer flush, and destination swap strategy.
  - Automatic `.bak` sibling backups maintained across config, station library, UI state, and search history saves.
  - Corrupt copy preservation: invalid or unparseable files are preserved alongside the original as `.corrupt-<timestamp>-<seq>` rather than being silently overwritten.
  - Forward compatibility: prevents destructive downgrading of station libraries serialized with newer format versions.
- **Transactional live audio output switching**:
  - Live output device switching from settings without needing to restart the player.
  - Transactional rollback: opens candidate streams before tearing down active playback sinks; rolls back safely to the previous working output device if initialization fails.
- **Reliable codec classification and bounded stream probing (`src/audio/codec.rs`)**:
  - Multi-tier stream format classifier based on Content-Type headers, URL file extensions, and byte signature heuristics for MP3, AAC, OGG/Vorbis, Opus, FLAC, and WAV.
  - Conservative, read-bounded probing prevents decoder deadlocks on non-audio or malformed streams.
- **Playback Doctor suggested fixes**:
  - Playback Doctor (`d`) displays numbered, one-click recovery action suggestions (e.g., switch output device, retry connection). The actions are advisory for now; direct execution via number keys is a planned enhancement.

### Changed
- **Settings consolidated to `pulsedeck.toml` as single source of truth**:
  - User preferences (theme, notifications, autoplay, output device, save_history, stream_metadata) no longer live in the `Settings` struct inside `library.json`.
  - `Settings` now only stores library-persistent data: `last_played_url`, `station_slots`, and `favorites`.
  - Removed the dual-write path where every setting change wrote to BOTH `pulsedeck.toml` AND `library.json`.
  - This eliminates the class of dual-write bugs that caused the theme persistence issue fixed in 0.11.2.
  - The `migrate_from_library_json` function still migrates old settings into `pulsedeck.toml` for backward compatibility.

### Improved
- **persist_config_change error reporting**: Now logs `[persist] config_dir is None` to stderr instead of silently returning when config directory is unavailable.
- **Shared test helpers module**: Integration test utilities (`unique_temp_dir`, `app_with_config_dir`, `reload_config_from_dir`) extracted to `src/app/test_helpers.rs` for reuse across all test modules.
- **Exhaustive action smoke test**: Dispatches every `Action` variant once — catches panics from any action and will fail to compile if a new variant is added without being tested.

### Fixed
- **Stale `library.settings` references removed**: All app, UI, and test code now reads preferences from `self.config.*` / `app.config.*`.
- **Hardened discover fallback**: Replaced `pending_fallback_tag.take().unwrap()` with a safe `if let` pattern to prevent a potential panic.
- **Headless CI audio hardware isolation**: Ignored hardware-bound output device tests in headless environments to prevent WASAPI/COM access violations on Windows CI.
- **Audio worker lifecycle management**: Track and bound retired worker threads during rapid reconnects and device transitions to prevent thread leakage.
- **Security audit**: Patched `anyhow` (>= 1.0.103) lockfile vulnerability and established locked dependency checking in CI.

### Removed
- Dead `scanline()` theme function (replaced by `dim_row_even`/`dim_row_odd` in 0.11.0).
- All `#[allow(unused)]` annotations on module declarations in `app.rs` — replaced with proper `pub(crate)` visibility.

### Internal
- `Settings` struct in `src/favorites/mod.rs` trimmed to `last_played_url`, `station_slots`, `favorites`.
- `main.rs` now sets `ThemeName::Retrowave` as default before `App::new`; the active theme is applied from config during app construction.
- `apply_config_to_settings` no longer writes config values back into `library.settings`.
- Removed unused `default_true()` and `default_theme()` helper functions from `src/favorites/mod.rs`.
- 1441 tests across unit, state-transition, property-based, and scenario integration tests (1436 passed, 5 hardware-ignored, zero clippy warnings).
- New property tests: ThemeName key round-trip (validates validate_theme accepts key format), UiState JSON round-trip (volume/mute/layout/visualizer/display survive serialize→deserialize).
- New integration tests: volume/mute persistence, station slot assign+play, stream_metadata toggle persistence, live output switching fallback.
- Module-level doc comments added to: animation, breadcrumb, audio_check, radio_status, recovery_actions, visualizer/gradient, layout.
- Startup sequence documented on `App::from_parts` (initialization order + override precedence).
- `#[allow(dead_code)]` annotations localized to specific modules awaiting full integration (animation, audio_check, recovery_actions, layout) with explanatory comments.
- Shared `test_helpers.rs` module eliminates duplicate helper definitions.

---

### 0.11.2 (pre-release work, folded into 1.0.0)

### Fixed
- **Theme persistence bug**: The TOML parser now accepts both key format ("CatppuccinMocha") and label format ("Catppuccin Mocha") for theme validation. Previously, `save_config` would abort because the round-trip validation rejected the key format that `apply_theme_setting` was writing — silently failing to persist theme changes.

### Added
- **45 integration/scenario tests**: Multi-step user journey tests that catch wiring bugs, persistence failures, and lifecycle issues that unit tests miss. Covers:
  - Persistence round-trips: theme, sort mode, notifications, autoplay, favorites, search history — all verified via write → reload from disk.
  - Playback state machine: play/pause/stop/switch sequences with state assertions at each step.
  - Session timer lifecycle: accumulation, pause, reset on switch.
  - Search + library integration: confirm saves + plays, audition doesn't save, exit restores selection, Radio Browser failure/recovery.
  - Overlay state machine: mutual exclusivity, Esc closes overlay before quitting.
  - Favorites ordering: star moves to top, unstar drops, remove + undo restores.
  - Library filter: narrows correctly, exit restores full list.
  - Layout cycling and mini mode transitions.
  - Radio Browser graceful degradation: repeated failures suppressed, library still browsable.

### Internal
- Version bumped to 0.11.2.
- 1448 tests pass, zero clippy warnings.
- New test module: `src/app/integration_tests.rs` — dedicated to multi-step scenario tests.
- `validate_theme` in `config_toml/parse.rs` now accepts both `ThemeName::key()` and `ThemeName::label()`.
- Steering document updated: integration tests are now mandatory for every feature (three-level test pyramid).

---

### 0.11.1 (pre-release work, folded into 1.0.0)

### Fixed
- **Theme persistence fallback**: Theme changes now also mark the library dirty, so the theme persists to `library.json` as a fallback when `pulsedeck.toml` cannot be written (e.g., missing config directory).

### Added
- **Startup config directory warning**: If no config directory can be resolved on startup, PulseDeck now shows a clear notice: "Settings won't persist — config directory unavailable."
- **Search result count in breadcrumb**: When search results arrive, the breadcrumb shows the count: `Search > "ambient" (12 results)`.

### Internal
- Version bumped to 0.11.1.
- 1416 tests pass, zero clippy warnings.
- `compute_breadcrumb` now accepts a `search_result_count` parameter.
- `apply_theme_setting` calls `mark_library_dirty()` for dual-path persistence.
- `apply_config_dir_warning` added to startup sequence (production only).

---

### 0.11.0 (pre-release work, folded into 1.0.0)

### Added
- **Gradient multi-color visualizer**: Spectrum bars now display a per-bar color gradient based on amplitude — green (bottom) → cyan (middle) → magenta (top). Colors are sourced from the active theme palette. Oscilloscope modes remain single-color.
- **Now-playing hero section**: The Signal Deck now features a prominent station name (bold + accent) and track title (highlight color) with a horizontal divider separating metadata from the visualizer. Shows "No station selected" in dim when idle.
- **Breadcrumb location indicator**: A persistent navigation path in the header (e.g., "Library > Jazz", "Search > \"ambient\"", "Settings") so you always know where you are. Overlays take precedence; search queries are truncated at 30 characters.
- **Startup audio self-check**: PulseDeck now verifies audio output availability on launch. If no device is found, a clear notice is shown while allowing continued library browsing.
- **Graceful degradation when Radio Browser is down**: A single "Radio Browser is unavailable — showing saved library only" notice on first failure. Subsequent errors are suppressed until the service recovers. Library browsing, playback, and management continue uninterrupted.
- **Error recovery wizard**: The Playback Doctor now offers numbered one-click recovery actions (e.g., [1] Switch to next output device, [2] Retry connection). Press the corresponding number key to execute. Failed actions show the reason and remain retryable.

### Improved
- **Rounded borders everywhere**: All panels and overlays already use `BorderType::Rounded` consistently — verified across all 14 bordered UI elements.
- **Better spacing and padding**: Station list and Signal Deck panels now have 1-character horizontal inner margins. Content no longer hugs borders.
- **Subtle dim/highlight selection states**: Selected list items use bold + highlight foreground + bg_highlight background. Non-selected items are dimmed with `text_dim` color and alternating even/odd row backgrounds for visual rhythm.
- **Overlay animation state**: Overlay open/close animation is tracked via an `AnimationState` interpolator. The visual fade-in application is a pending enhancement — overlays currently open instantly.

### Internal
- Version bumped to 0.11.0.
- 1415 tests pass, zero clippy warnings.
- 6 new domain modules: `src/app/animation.rs`, `src/app/breadcrumb.rs`, `src/app/audio_check.rs`, `src/app/radio_status.rs`, `src/app/recovery_actions.rs`, `src/app/visualizer/gradient.rs`.
- 1 new UI layout helper: `src/ui/layout.rs` (`overlay_vertical_margin`).
- 10 new property-based tests: gradient bands, animation invariants (progress, interpolation, restart), breadcrumb truncation, notice suppression, recovery numbering, error truncation, overlay margins, name truncation.
- New types: `ColorBand`, `AnimationState`, `RadioBrowserStatus`, `RecoveryAction`, `RecoveryActionKind`, `ActionStatus`, `AudioCheckResult`.
- `UiRuntimeState` gains `overlay_animation` and `scroll_animation` fields.
- `App` gains `radio_browser_status` and `audio_check_result` fields.
- `UiModel` gains `breadcrumb` field computed via `compute_breadcrumb()`.
- Header layout split into 3 columns: logo | breadcrumb | now-playing status.
- Spectrum renderer uses per-bar `color_band_for_row()` instead of global row-position coloring.
- `theme::active_palette()` public accessor added for direct palette field access.
- `theme::dim_row_even()` and `theme::dim_row_odd()` added for list item alternation.
- RadioBrowserStatus wired into both search and discover response handlers.
- Playback Doctor renders recovery actions section with numbered selectable fixes.

---

## [0.10.4] - Unreleased

### Fixed
- All clippy warnings resolved: zero warnings across all targets with `-D warnings`.
- `ReloadResult::Reloaded` variant boxed to eliminate large enum variant size difference.
- Unnecessary parentheses, manual assign operations, and needless borrows cleaned up in tests.
- `vec!` replaced with fixed array where contents are compile-time known.
- Manual `RangeInclusive::contains` implementations replaced with idiomatic `(a..=b).contains(&x)`.

### Internal
- Version bumped to 0.10.4.
- `cargo clippy --all-targets --all-features -- -D warnings` passes clean.
- 1350 tests pass, zero failures.

---

## [0.10.3] - Unreleased

### Improved
- **Strict business/UI layer separation**: Removed crossterm dependency from `src/app/` — mini mode key mapping moved to the event layer where all other terminal input handling lives.
- **Unified InputMode enum**: Eliminated duplicate `InputMode` definitions in `app` and `keybindings` modules. A single canonical enum in `src/input_mode.rs` is now shared across the codebase, removing the error-prone bridge function.
- **DecoderState diagnostics wired**: `Buffering` status now correctly maps to `DecoderState::Probing` (was incorrectly mapped to `Connecting`), enabling the Playback Doctor "stream unreachable" hint to trigger properly.
- **lifecycle.rs decomposed by SRP**: Split into 5 focused modules (`startup.rs`, `audio_status.rs`, `hot_reload.rs`, `notice.rs`, `notification_cooldown.rs`) so each changes for exactly one reason.
- **RadioApi trait abstraction**: Network calls behind an injectable `RadioApi` trait. `AppDriver` is now generic, enabling offline unit testing of search/discover logic.
- **Notifier trait abstraction**: Desktop notification dispatch behind an injectable `Notifier` trait. Eliminates all `#[cfg(not(test))]` guards in favor of proper dependency injection.
- **AudioSink trait abstraction**: Audio command dispatch behind an injectable `AudioSink` trait. Tests can now verify which `AudioCommand` variants are sent without spawning real audio threads.

### Removed
- Dead code: `Action::NumberJumpCancel`, `render_overlay_chrome`, `HealthClassification`, `classify_health_with_confidence`, `DecoderState::Ended` variant.
- `AudioEngine::disconnected_for_test()` replaced by `MockAudioSink`.
- Test-only `StationSlots` methods gated with `#[cfg(test)]` instead of `#[allow(dead_code)]`.

### Internal
- 1350 tests pass, zero clippy warnings.
- New modules: `src/input_mode.rs`, `src/radio/api.rs`, `src/app/startup.rs`, `src/app/audio_status.rs`, `src/app/hot_reload.rs`, `src/app/notice.rs`, `src/app/notification_cooldown.rs`.
- New traits: `AudioSink`, `RadioApi`, `Notifier`.
- New test mocks: `MockAudioSink`, `MockRadioApi`, `CountingNotifier`.

---

## [0.10.2] - Unreleased

### Added
- **Playback Doctor auto-suggestions**: The Doctor overlay now shows context-aware recovery hints based on diagnostic state (output device errors, unreachable streams, exhausted retries, metadata failures). A pure `suggest_actions()` function inspects `PlaybackDiagnostics` and returns actionable hints like "Try a different output device" or "Station may be offline — check health dot".
- **Health classifier confidence levels**: Station health classifications now carry a confidence score (0.0–1.0) based on how many data points (successes + failures) back the classification. A station with 1 success is "Healthy (low confidence)" vs. one with 50 successes being "Healthy (high confidence)". Confidence is displayed in Station Details alongside the health level.
- **Success count tracking**: `StationHealth` now tracks `success_count` alongside `failure_count`, incremented on each successful connection. Backward-compatible with existing `library.json` files.

### Internal
- 1352 tests pass, zero clippy warnings.
- New module: `src/app/doctor_suggestions.rs`.
- New types: `HealthClassification`, `calculate_confidence()`, `confidence_label()`, `classify_health_with_confidence()`.
- `StationHealth` gains `success_count: Option<u32>` field (serde-defaulted for backward compat).
- Playback Doctor UI renders "Suggestions" section with 💡-prefixed hints when conditions are detected.
- Station Details "Health" section gains a "Confidence" row.

---

## [0.10.1] - Unreleased

### Added
- **Sort mode persistence**: Selected library sort mode now persists to `pulsedeck.toml` and restores on startup. No more reset to Favorites First every launch.
- **Sort mode footer chip**: A `[F]`/`[A]`/`[R]`/`[M]` indicator in the status bar shows the active sort mode when the library is visible.
- **Command palette "Cycle sort mode"**: The sort mode can now be cycled from the command palette in addition to the `S` key.
- **Settings undo visual marker**: A dim `↩` appears next to settings rows that have an undo entry available, so you know which rows can be reverted.
- **Stale notice suppression**: The "stations failing for 30+ days" startup notice is now suppressed for 7 days after being shown, preventing repeated alerts.
- **`config show` includes sort_mode**: The CLI `pulsedeck config show` command now emits the `sort_mode` field.

### Improved
- **Keybinding watcher startup cooldown**: A 500ms cooldown at startup prevents spurious "Keybindings reloaded" notices caused by editor save-rename patterns during launch.
- **Unified MtimeDebounce helper**: Both `ConfigWatcher` and `KeybindingWatcher` now delegate to a shared `MtimeDebounce` struct, reducing duplicated mtime+debounce logic.
- **Test isolation**: Tests no longer read from or write to the user's real config directory. All test builds use `AppConfig::default()`, eliminating cross-test pollution and environment-dependent failures.

### Removed
- **Dead `sort_with_favorites` function**: Removed unused function and its 5 associated tests from `src/app/favorites_actions.rs`.

### Fixed
- **Keybinding watcher test flakiness**: The filesystem-dependent `test_file_modification_after_initial_reload` is now marked `#[ignore]`; equivalent behavior is covered by deterministic `MtimeDebounce` unit tests with injected time values.

### Internal
- 1331 tests pass, zero clippy warnings.
- New module: `src/mtime_debounce.rs`.
- `UiConfig` gains `sort_mode: String` field with parse validation and serialize support.
- `UiState` gains `stale_dismissed_at: Option<u64>` for suppression tracking.
- `UiModel` gains `settings_undo_available` array and `sort_mode` field.

---

## [0.10.0] - Unreleased

### Added
- **Library sort modes**: Press `S` to cycle through Favorites First → Alphabetical → Recently Added → Most Played. Favorites stay pinned to the top in all modes. Pure domain function with no UI dependencies.
- **Stale station pruning hint**: On startup, a notice shows how many saved stations have been continuously failing for 30+ days. Awareness only — no auto-deletion.
- **Keybinding hot-reload**: Changes to `keybindings.json` are detected and applied live without restarting (500ms debounce). Shows "Keybindings reloaded" notice on success, keeps existing bindings on parse failure.
- **Config validation on save**: Before writing `pulsedeck.toml`, a round-trip validation (serialize → re-parse → compare) prevents corrupted config writes. Invalid saves are aborted with a notice.
- **Settings undo**: Press `u` in the settings overlay to undo the last setting change. Single-level per-row buffer, cleared when the overlay closes.

### Internal
- 1298 tests pass, zero clippy warnings.
- 9 new property-based tests covering sort permutation invariant, per-mode ordering, cycling round-trip, stale count correctness, config validation round-trip, and undo stack semantics.
- New modules: `src/library_sort.rs`, `src/radio/stale_query.rs`, `src/keybindings/watcher.rs`, `src/config_toml/validate.rs`, `src/app/settings_undo.rs`.
- New actions: `CycleSortMode`, `UndoSetting`.
- `build_line` clippy warning suppressed, `sort_by_key` used for library name sort.

---

## [0.9.1] - Unreleased

### Fixed
- **Search history persists on push**: Search queries now save to `search_history.json` immediately after each SearchConfirm action. A crash no longer loses the session's search history.
- **Unicode truncation in exclusion lists**: `normalize_entry` now truncates by character count instead of byte length, preventing panics or invalid strings with multi-byte characters like emoji or Greek text.

### Improved
- **Config hot-reload for discover and reconnect**: Changes to `[discover]` weights/exclusions and `[playback]` reconnect parameters now take effect live without restarting. The Reconnect module updates its limits via `update_params()` preserving in-flight state.
- **Search history "↑ history" hint**: A dim "↑ history" hint appears in the search bar when the input is empty and the history ring has entries, making the feature discoverable.
- **Mini mode buffer animation**: The connecting indicator now rotates (◐ ◓ ◑ ◒) on each tick while buffering, giving clear visual feedback that the app hasn't frozen.
- **Discover "why excluded" in Doctor**: When discover results are empty and exclusion lists are configured, the Playback Doctor now shows which tags and countries are active, helping debug overly aggressive filtering.
- **CLI `config show` includes new sections**: Verified that `[discover]` and all new `[playback]` fields are emitted with defaults.

### Internal
- 1248 tests pass, zero failures.
- Extracted `PlaybackOptions` struct to reduce `PlaybackRuntime::new()` from 7 to 4 arguments, resolving the Clippy `too_many_arguments` warning.
- Verified no dead references to removed `MAX_ATTEMPTS`/`BACKOFFS` constants remain.
- Cleaned up stale proptest regression files (all seeds passed — bugs previously fixed).
- 5 new property-based tests: hot-reload propagation, normalize_entry character-count truncation, normalize_entry boundary preservation, buffer animation determinism, buffer animation with percentage.
- Fixed environment-dependent test failures caused by loading real user config files during tests.

---

## [0.9.0] - Unreleased

### Added
- **Configurable reconnect strategy**: Expose `reconnect_max_attempts` (1–10, default 3) and `reconnect_backoff_seconds` (list of 1–60s durations, default [3, 6, 12]) in `[playback]` TOML section. Power users on flaky connections can bump attempts; those on reliable networks can tighten timing.
- **Smarter hardware recovery**: `device_recovery_attempts` (1–5, default 2) and `device_recovery_delay_ms` (100–5000, default 1000) in `[playback]`. The audio engine now retries output device reopens multiple times with a configurable delay — handles Bluetooth/headset disconnects gracefully.
- **Prebuffer progress in mini mode**: Mini mode now shows buffering percentage (e.g., `◌42%`) during stream connection instead of just the connecting indicator. Disappears once playback starts.
- **Search history ring**: Last 10 unique search queries are saved and recallable with Up/Down arrows when the search input is empty. Persists across sessions in `search_history.json`.
- **Discover scoring weight configurability**: `genre_weight` (0–10, default 3), `tag_weight` (0–10, default 1), and `country_weight` (0–10, default 1) in a new `[discover]` TOML section. Tune recommendation ranking to your preferences.
- **Discover exclusion list**: `exclude_tags` and `exclude_countries` in `[discover]` let you permanently filter unwanted stations from recommendations without UI changes.

### Internal
- 1215 tests pass, zero clippy warnings.
- 17 new property-based tests covering config clamping invariants, normalization, round-trips, scoring formula correctness, exclusion filtering, ring capacity/uniqueness, and cycling correctness.
- New types: `DiscoverConfig`, `ScoringWeights`, `SearchHistoryRing`, `DeviceRecoveryConfig`.
- New TOML sections: `[discover]` with weights and exclusion lists.
- Reconnect module refactored from hardcoded constants to configurable struct fields.
- Property tests caught and fixed a bug in search history Up-arrow cycling.

---

## [0.8.3] - Unreleased

### Added
- **Settings persist to TOML**: Changing theme, volume, notifications, autoplay, save_history, audio output, or stream metadata via the settings overlay now writes to `pulsedeck.toml` immediately. Settings no longer write to `library.json`.
- **Discover multi-query fallback**: If the primary tag fetch returns fewer than 5 results, a second query with the next-best genre/tag fires automatically. Results are deduplicated and combined before scoring.
- **Discover score display**: Each station in the discover overlay now shows its similarity score as `⚡{score}`.
- **Discover "why recommended" hint**: A one-line explanation below the station list shows which genres, tags, and countries matched for the highlighted station (e.g., `matches: jazz, smooth, DE`).
- **Discover empty results message**: "No matches found — try starring more stations" notice when all candidates score zero.
- **Show keybindings command**: "Show keybindings" in the command palette opens a scrollable overlay listing all effective bindings grouped by mode. Dismisses with Esc/q.
- **Keybinding shadow warning**: On startup, custom bindings that override defaults log informational warnings to stderr (e.g., `[keybindings] custom binding overrides default: 'q' in Normal mode`).
- **`pulsedeck config show` CLI**: Prints effective configuration (defaults merged with TOML file) to stdout in TOML format.
- **`pulsedeck keybindings list` CLI**: Prints all effective bindings in a human-readable table grouped by mode.

### Improved
- **Config watcher debounce**: Hot-reload now waits 500ms after detecting a file change before reloading. Rapid edits (editor save → rename pattern) no longer trigger redundant reloads.
- **Discover fetch timeout**: Each Radio Browser query is capped at 8 seconds. Timeout produces a clear notice instead of hanging indefinitely.

### Internal
- 1110 tests pass, zero clippy warnings.
- New domain functions: `select_fallback_tag`, `deduplicate_stations`, `explain_score`, `ScoreExplanation`, `ScoredStation`, `effective_bindings`, `detect_shadows`, `format_key_description`, `format_mode_name`.
- New overlay: `src/ui/keybindings_widget.rs`.
- `ConfigWatcher` now uses `pending_since: Option<Instant>` for debounce state machine with injectable time.
- `DiscoverFetchRequest` replaces plain `Option<String>` for multi-query state.
- `AppDriver` tracks `pending_primary_results` and `pending_fallback_tag` for two-stage discover.
- `discover_results` changed from `Vec<Station>` to `Vec<ScoredStation>`.

---

## [0.8.2] - Unreleased

### Added
- **Discover TUI widget**: Recommendations now render as a styled overlay with station name, genre, and country. Navigate with j/k, select with Enter to add+play, dismiss with Esc. Scrolls when the list exceeds the viewport.
- **Async Radio Browser fetch for Discover**: The Discover command now queries Radio Browser with your favorites' top genres and tags instead of only re-scoring library stations. Shows "Loading recommendations..." during fetch, handles network errors gracefully.
- **Config hot-reload**: Edits to `pulsedeck.toml` are detected and applied live without restarting. Theme, volume, notifications, and playback settings update immediately. Keybindings require a restart. Shows "Config reloaded" notice on success.
- **`pulsedeck config init` CLI command**: Generates a commented default `pulsedeck.toml` in your config directory. Skips if file already exists. No scrobble section.
- **`pulsedeck keybindings validate` CLI command**: Validates a keybindings file and prints all warnings. Exits 0 if valid, 1 if any warnings.
- **Default keybinding table in registry**: All hardcoded key tables (Normal, Search, CommandPalette, SleepTimer, LibraryFilter) are now data in `src/keybindings/defaults.rs`. Custom bindings from `keybindings.json` cleanly override these defaults via the single `resolve()` path.
- **Atomic config writes**: `save_config` now writes to a temp file then renames, preventing half-written configs on crash. Falls back to direct write if rename fails.

### Removed
- **Scrobble integration**: Removed all Last.fm and ListenBrainz scrobble code — `src/scrobble/` directory, `src/app/scrobble.rs`, `ScrobbleTracker`, `ScrobbleConfig`, `ScrobbleService`, `ScrobbleStatus`, the `md5` dependency, and all config/UI/help/README references. Users are not asked to set up API keys. Existing `[scrobble]` sections in user config files are silently preserved as unknown keys.

### Changed
- **Key resolution path**: Event dispatch now goes exclusively through `KeybindingRegistry::resolve()`. The fallthrough to hardcoded match tables is removed; only "any char" catch-alls (SearchInput, CommandPaletteInput, LibraryFilterInput, NumberJumpDigit) use a minimal fallback path.
- **Discover command**: Now spawns an async fetch via the runtime driver instead of synchronously scoring library stations.

### Internal
- 1037 tests pass, zero failures.
- `src/keybindings/defaults.rs` — 91 default bindings across 5 modes.
- `src/config_toml/hot_reload.rs` — `ConfigWatcher` with mtime polling.
- `src/ui/discover_widget.rs` — Ratatui overlay with scroll offset computation.
- `src/runtime.rs` — Discover fetch channel + spawn/drain wiring (mirrors search pattern).
- `src/app/discover.rs` — `discover_fetch_pending`, `take_discover_fetch_request()`, `apply_discover_response()`.
- Fixed pre-existing proptest failure in `prop_unknown_key_preservation` (duplicate key generation).

---

## [0.8.1] - Unreleased

### Added
- **Discover results navigation**: Recommendations are now browsable in a scrollable view with j/k navigation, Enter to add+play, and Esc to dismiss. Cursor bounds are always clamped.
- **Help overlay entries**: Library tab shows the Discover command; Settings tab documents keybinding customization via `keybindings.json`.
- **`keybindings.example.json`**: Commented example file at repo root demonstrating 6 remapping patterns (single-key, modifier combo, parameterized action, mode-specific, default override).
### Improved
- **Recommend performance for large lists**: When candidate lists exceed 1000 stations, a pre-filter selects the top 5 genres and 10 tags (with tie inclusion) from the favorites profile before scoring, avoiding O(n log n) sort on the full list.
- **Keybinding error messages**: Warnings now include the entry index and field name: `"keybindings.json entry 3: invalid action 'foo'"` instead of generic messages.
- **Config TOML error messages**: Warnings now use dotted field paths with the problematic value: `"audio.default_volume: '150' is invalid, clamped to 100"` instead of opaque messages.

### Internal
- 4 new Action variants: `DiscoverNext`, `DiscoverPrev`, `DiscoverSelect`, `DiscoverDismiss`.

---

## [0.8.0] - Unreleased

### Added
- **Station recommendations ("Discover")**: A new "Discover stations" command in the command palette builds a favorites profile from your starred stations' genres, tags, and country, then scores candidate stations with a weighted similarity formula. Results are ranked by relevance with tie-breaking by votes and popularity.
- **Keybinding customization**: Place a `keybindings.json` file in your config directory to remap any key combination to any action. Supports all input modes (Normal, Search, CommandPalette, SleepTimer, LibraryFilter), parameterized actions, and mode-specific bindings. Invalid entries are skipped with warnings; malformed files fall back to defaults.
- **Unified configuration file (`pulsedeck.toml`)**: Centralizes settings previously scattered across `library.json` and `ui-state.json`. Sections: `[audio]` (output_device, default_volume), `[ui]` (theme, notifications, stream_metadata), `[playback]` (autoplay_last, save_history), `[keybindings]` (path). Backward-compatible migration from `library.json` on first load. Unknown keys/sections are preserved across saves.

### Changed
- **Config loading at startup**: App now loads `pulsedeck.toml` first (with `library.json` fallback for migration), applying volume, theme, notifications, and audio output from the unified config.
- **Event dispatch**: Key events are now resolved through the keybinding registry first, falling through to hardcoded tables only when no custom match exists.

### Internal
- 979 tests pass, zero failures.
- 4 new domain modules: `src/recommend.rs`, `src/keybindings/` (mod, registry), `src/config_toml/` (mod, parse, serialize, io).
- 16 property-based tests (proptest, 100 cases each) covering: scoring formula, recommendation output invariants, profile aggregation, keybinding serialization round-trip, custom binding precedence, mode isolation, TOML round-trip, unknown key preservation, volume clamping, theme validation, missing-field defaults.
- Strict domain/UI separation maintained: all new modules compile and test without UI dependencies.
- `toml = "0.8"` added as a runtime dependency for TOML parsing/serialization.

---

## [0.7.1] - Unreleased

### Fixed
- **Health classification decay**: Stations are no longer permanently penalized by old failures. Failures older than 7 days now decay (Failed→Flaky, Flaky→cleared). Recent failures remain visible.
- **Elapsed timer resets on auto-reconnect**: The listening timer now resets to zero when PulseDeck auto-reconnects after a stream dropout, so it accurately reflects the current session.
- **Mini mode Ctrl+C during Connecting**: Pressing Ctrl+C while connecting in mini mode now quits cleanly with proper timer reset and audio teardown.
- **F6 works from library filter mode**: Pressing F6 while filtering now exits the filter and toggles into mini mode in one step.
- **Health dot contrast on light themes**: Health dots on Catppuccin Latte now use darker green/amber/red values (WCAG AA compliant) instead of the generic theme colors that were washed out on light backgrounds.

### Improved
- **Volume flash in mini mode**: Volume changes now briefly highlight the percentage text (1.5s cyan flash) so you get visual feedback in the compact display.
- **Elapsed time visible earlier**: Mini mode shows elapsed time at 40+ columns (previously 60+).
- **Health dot in station details**: The station details overlay (`i` key) now shows a colored health dot inline with the "Health" section header.

### Internal
- 807 tests pass, zero clippy warnings.
- Health classifier accepts a `now` timestamp parameter for time-aware decay (pure function, no I/O).
- `ThemePalette` has dedicated `health_healthy`/`health_flaky`/`health_failed` color fields per theme.
- Mini mode renderer uses `Cow<'a, str>` to avoid unnecessary string allocations.
- Module visibility tightened (`pub(crate)` for `elapsed_timer`, `elapsed_format`).
- `src/ui/stations/` and `src/favorites/` extracted as directory modules; all other files keep inline tests.

---

## [0.7.0] - Unreleased

### Added
- **Mini mode**: Press `F6` to toggle a compact 1-2 line display showing station name, track title, volume, and play state. Designed for small tmux panes and tiling window manager corners. Persists across restarts. Automatically adapts between single-line (height < 3) and two-line layout on resize.
- **Color-coded station health**: Library stations now show a colored dot (● green = reliable, ● yellow = flaky, ● red = recently failed) based on local connection history. No-data stations show no dot. Health is derived from existing `StationHealth` fields — no new persistence needed.
- **Elapsed listening time**: The footer (normal mode) and mini mode display how long you've been tuned to the current station. Pauses when playback pauses, resets on station change or stop. Format: `MM:SS` or `H:MM:SS`, capped at `99:59:59`.

### Internal
- 784 tests pass, zero clippy warnings.
- New domain modules: `elapsed_timer`, `elapsed_format`, `radio::health_classifier`.
- `DisplayMode` enum (Normal/Mini) persisted in `ui-state.json`.
- Mini mode key handler (`src/app/mini_mode.rs`) restricts input to playback controls only.
- Property-testable pure functions for elapsed formatting (round-trip verified) and health classification.

---

## [0.6.1]

### Fixed
- **Unicode library filter matching**: Library filter now uses proper Unicode case folding (`to_lowercase()`) instead of ASCII-only. International station names with accented characters, Cyrillic, etc. now match correctly.
- **Number jump validates digit input**: `push_digit` now rejects non-digit characters at the domain layer, preventing silent logic errors if invalid input reaches the accumulator.
- **Number jump cleared on mode switch**: Entering library filter mode while digits are accumulated now clears the number jump state, preventing stale digits from causing unexpected jumps.
- **Integer-only digit_count**: Replaced floating-point `log10` with an integer loop in the row number width calculation, avoiding potential precision issues.

### Internal
- 693 tests pass, zero clippy warnings.
- Added property-based tests for `StationSlots` assign/get roundtrip and out-of-range rejection.
- Added `NotificationCooldown` multi-record test verifying window reset behavior.
- Added library filter edge-case tests for regex-special characters (`(`, `[`, `+`, `.*`).
- Added Unicode case-insensitivity test for library filter.

---

## [0.6.0]

### Added
- **Fuzzy library search**: Press `Ctrl+l` to activate an in-library substring filter. Type to instantly narrow your saved stations by name, genre, or tag — no network calls, purely in-memory. Navigate filtered results with j/k and press Enter to play. Press Esc to restore the previous view.
- **Station preset slots**: Press `Ctrl+1`–`Ctrl+5` to assign the currently playing station to a slot. Press `Alt+1`–`Alt+5` to instantly switch to that slot. Slots are fixed — they never shift until you explicitly reassign them. Slots persist across restarts.
- **Favorites / pinned stations**: Press `*` to star any station. Favorited stations display a ★ indicator and float to the top of their genre category (stable sort preserving insertion order within groups). Favorites persist in your library file.
- **Station quick-jump by number**: Row numbers now display next to stations in the library. Type digits followed by `G` or `Enter` to jump directly to that row (vim-style). A transient indicator shows your pending count. 1500ms timeout auto-cancels.
- **Tabbed help overlay**: The help screen (`h` / `?`) is now organized into 6 tabs — Playback, Library, Search, Visuals, Settings, App. Use `Tab` / `Shift+Tab` to cycle between tabs.

### Fixed
- **Notification swarm on WSL**: Desktop notifications no longer flood when multiple track titles arrive in quick succession (stream reconnection, station switch, chatty ICY metadata). A 5-second cooldown between notifications ensures at most one fires per burst while internal track state and song history continue to update for every event.

### Changed
- **Help overlay reorganized**: Controls are now grouped into logical tabs instead of one long scrollable list. Each tab focuses on a specific area (playback, library management, search, visuals, settings, app lifecycle).

### Internal
- 686 tests pass, zero clippy warnings.
- 4 new domain modules: `library_filter`, `recent_ring`, `favorites_set`, `number_jump`.
- `NotificationCooldown` struct enforces rate-limiting for desktop notifications.
- New `InputMode::LibraryFilter` variant with fully isolated key mapping.
- 11 new Action variants for the four library UX features.
- Property-based tests for `NotificationCooldown` boundary conditions.
- Persistence backward-compatible via `#[serde(default)]` — existing `library.json` files load cleanly.

---

## [0.5.1]

### Added
- **Comprehensive test coverage**: Added 60+ new tests across 11 modules covering previously untested public functions, error paths, state transitions, and data transformations.
  - Unit tests for `ThemeName` module (from_key, key round-trip, label, ALL)
  - Unit tests for `Station::enrich_from` covering all 9 field-path scenarios
  - Unit tests for `StationHealth::is_empty` covering each field trigger
  - Unit tests for FFT functions (`fft_rec`, `average_log_band_energy`) including pure-sine peak verification
  - Unit tests for `Library::mark_station_success` / `mark_station_failure` health tracking
  - Unit tests for `MetadataRefreshSummary::notice` format verification
  - State transition tests for `SleepTimer` pause/resume/clear behavior
  - Boundary tests for `Reconnect` backoff timing (exact deadline, 1ns before, exhaustion persistence)
  - Edge-case tests for `clean_tag_values` case-insensitive deduplication
  - Edge-case tests for command palette filtering (empty, no-match, multi-token, whitespace trimming)
  - Edge-case tests for ICY metadata parsing (multiple keys, missing delimiter, unicode, embedded quotes)
  - Property-based tests for station normalization functions (country code, codec, bitrate, URL, reflexivity)
  - Property-based tests for playlist serialization round-trips (JSON and M3U)
  - Property-based test for volume output fraction bounds and mute invariant
  - Property-based tests for genre filtering count/length consistency and "All"/None identity

### Changed
- **ThemeName extracted to cross-cutting module**: `ThemeName` now lives in `src/theme_name.rs`, removing the `app-state → ui-rendering` boundary violation (F-06).
- **UiModel sample buffer snapshot**: `UiModel` now holds a pre-copied `Vec<f32>` instead of `&Arc<Mutex<VecDeque<f32>>>`, eliminating interior-mutable shared state in the render path (F-07).
- **VisualizerMode enum**: Replaced `usize` with a proper `VisualizerMode` enum with exhaustive matching — adding a new mode now produces a compiler error (F-04).
- **Audio output manager error handling**: Replaced `expect()` calls with proper `Result`-returning error handling in `OutputManager` (F-01).
- **Stream source graceful fallback**: Replaced `expect()` calls in ICY demux with `let ... else` fallbacks that return IO errors instead of panicking (F-02).
- **Audio module visibility tightened**: `pub(crate) mod types` and `pub(crate) mod volume` narrowed to `pub(super)` (F-24).
- **Genre filtering consolidated**: Extracted `filter_stations_by_genre()` and `count_stations_by_genre()` shared helpers; `UiModel` now delegates to `app.visible_stations()` (F-12, F-23).
- **Station URL lookup helpers**: Added `find_station_by_url()` and `find_station_index_by_url()` to `src/radio/station.rs`, used across 4 files (F-17).
- **PlaybackView::reset_transient_status()**: Extracted repeated buffer/track reset triple into a single method (F-14).
- **PlaybackDiagnostics constructor**: Added `PlaybackDiagnostics::new()` for validated initial state (F-22).
- **Overlay chrome helper**: Added `render_overlay_chrome()` shared helper for overlay rendering boilerplate (F-13).
- **set_operation_error_notice()**: Added convenience method for context+error notice formatting (F-25).
- **step_choice monomorphized**: `step_choice<T>` replaced with `step_choice(ThemeName)` (F-33).
- **apply_directional_setting inlined**: Removed trivial forwarding wrapper (F-32).

### Fixed
- **WSL notifications delayed or missing**: On WSL, `notify_rust` (D-Bus) would silently accept notifications but never display them. Now skips D-Bus entirely on WSL and uses Windows toast notifications directly via PowerShell, with a registered AppUserModelID so Windows actually shows them.
- **Notification sounds during music**: Notifications are now silent on all platforms (no chime over your music). Uses `<audio silent="true"/>` on WSL/Windows and `SuppressSound` hint on Linux/macOS.
- **never_loop in decode.rs**: Fixed unconditional-break loop in prebuffer timeout test to properly loop until timeout fires (F-30).
- **Theme color unwrap safety**: Replaced 3 `unwrap()` calls on theme foreground colors with `unwrap_or_default()` (F-27).

### Removed
- **tiny_http dev-dependency**: Removed unused `tiny_http` from `[dev-dependencies]` (F-31).

### Internal
- Added 11 tests to `src/app/update.rs` covering mode-gating, action routing, and overlay isolation (F-03).
- Gated 6 dead-code functions with `#[cfg(test)]` instead of `#[allow(dead_code)]`: `load_json`, `is_codec_playback_supported`, `active_generation_arc`, `set_volume`, `reopen_needed`/`clear_reopen_needed`, `begin_fade_out`, `is_done` (F-28).
- 528 tests pass, zero warnings, `cargo build --release` clean.

---

## [0.5.0]

### Added
- **Multi-codec playback**: AAC, OGG/Vorbis, Opus, FLAC, and WAV streams are now playable alongside MP3 via Symphonia probe-based decoding.
- **Real-time prebuffer progress**: `AudioStatus::Buffering { percent }` provides visible buffering progress in the Playback Doctor and deck status.
- **Property-based test suite**: Added `proptest` coverage for ICY safety, volume clamping, generation monotonicity, prebuffer bounds, visualizer passivity, error classifiability, stale-generation isolation, and stop-is-clean guarantees.

### Changed
- **Audio engine rewrite**: Replaced the fragile `AudioLoopState` (12+ ad-hoc mutable flags) with a single-owner `EngineState` state machine, a `ConnectionSupervisor` with generation IDs for instant station switching, an `OutputManager` for lazy device open and bounded hardware recovery, a `VolumeRamp` for decoupled fade control, a `StreamSource` with hardened ICY demux, and a `DecodePipeline` with Symphonia probe + MP3 fast-path.
- **No more retry storms**: Generation IDs ensure rapid station switching discards stale workers deterministically. The engine performs zero automatic network reconnects — the app's existing 3/6/12s backoff is the sole reconnect mechanism.
- **Bounded connecting**: A prebuffer fill timeout (8s) makes it structurally impossible for the engine to sit in `Connecting`/`Buffering` indefinitely.
- **Total command/event handling**: Every `(state, command)` and `(state, event)` pair has a defined outcome — no panics, no corrupted flags.
- **Codec capability policy updated**: AAC, OGG/Vorbis, Opus, FLAC, and WAV flipped from `Unsupported` to `Supported`; HLS/M3U8 remains `Unsupported` (needs a segment fetcher).
- **Codec UI hints updated**: Previously-blocked codecs (AAC, OGG, Opus, FLAC, WAV) no longer show the `!` warning badge in search results or Station Details.

### Removed
- **Legacy audio internals**: Removed `src/audio/engine_loop.rs` (`AudioLoopState` and all ad-hoc flags), `src/audio/session.rs` (replaced by `decode.rs` + `supervisor.rs`), and `src/audio/stream_reader.rs` (replaced by `stream_source.rs`).

### Fixed
- **Stuck Connecting state**: The bounded prebuffer timeout guarantees the engine exits Connecting/Buffering within 8 seconds even for unreachable or hanging URLs.
- **Stale worker interference**: Generation-guarded events ensure a cancelled station's worker can never change visible state or trigger error notices after a new Play command.
- **Hardware recovery storms**: Output device recovery is capped at `MAX_HARDWARE_RECOVERY_RETRIES` per generation — no infinite reopen loops.
- **Metadata/audio byte mixing**: ICY metadata bytes are provably never delivered to the decoder (property-tested with arbitrary metaint and payload combinations).

### Internal
- Added `proptest` and `tiny_http` as dev-dependencies for property-based and integration testing.
- 445+ regression tests covering the state machine, ICY demux, volume clamping, generation monotonicity, error classification, and decoder pipeline.
- Architecturally separated concerns: `types.rs`, `volume.rs`, `output_manager.rs`, `supervisor.rs`, `stream_source.rs`, `decode.rs`, `engine_loop_v2.rs`.

---

## [0.4.7]

### Added
- Added a shared audio codec capability policy in `src/audio/capability.rs`.
- Added playback guardrails for known unsupported codecs before sending play commands to the audio engine.
- Added UI hints for playable, unknown, and unsupported codec metadata: `MP3` (supported), `AAC !` (unsupported), `codec ?` (unknown/empty).
- Added capability annotations in Station Details: `· playable`, `· playback will try`, `· not playable yet`.

### Changed
- Clarified that `codec:` search filters station metadata and does not guarantee playback support.
- Startup autoplay now skips known unsupported codecs instead of repeatedly trying them.
- Search empty-result hint for `codec:` now says "codec: filters metadata, playback is MP3-first" instead of suggesting AAC or OGG as equally playable options.
- Help overlay now includes a `Codec` row noting MP3 is the supported playback path.

### Fixed
- Prevented known unsupported codecs such as AAC, OGG/Vorbis, Opus, FLAC, WAV, and HLS from entering reconnect/retry loops as if they were MP3 streams.
- Blocked stations no longer persist as `last_played_url`, preventing autoplay from repeatedly trying an unsupported codec on next launch.

---

## [0.4.6]

### Changed
*   **App state split**: Added `src/app/ui_runtime.rs::UiRuntimeState` for navigation, overlays, notices, input mode, layout, tick count, and visualizer display state.
*   **Playback runtime split**: Added `src/app/playback_runtime.rs::PlaybackRuntime` for playback view state, volume/mute state, reconnect state, diagnostics, sleep timer, audio engine access, and the shared visualizer sample buffer.
*   **Main-loop boundary**: Updated `src/main.rs` to use `App::input_mode()` and `App::should_quit()` so the terminal loop no longer depends on the internal app field layout.

### Internal
*   Updated `App::from_parts` to construct grouped UI and playback runtime state while preserving startup warning, autoplay, diagnostics, and audio sync behavior.
*   Updated `UiModel` to snapshot grouped runtime state while keeping render modules on the existing read-model boundary.
*   Updated app, runtime, and UI tests from flat `App` fields to grouped state paths.
*   Added regression coverage for `UiRuntimeState` and `PlaybackRuntime` construction.

---

## [0.4.5]

### Fixed
*   **Persistence retry storms**: Failed UI state, history, or library saves now keep their dirty flags but retry after a cooldown instead of hammering the filesystem every UI tick.
*   **Repeated save-error notices**: Identical persistence failures no longer refresh the visible error notice on every retry window unless the notice cooldown has elapsed.

### Changed
*   **Scheduled vs forced saves**: Normal frame ticks use scheduled persistence flushes with backoff, while quit now uses a forced flush so PulseDeck still attempts one final save before stopping audio.
*   **Persistence save flow**: Extracted one-shot save attempts and retry bookkeeping inside `src/app/persist.rs`, preserving the existing UI state, history, and library file formats.

### Internal
*   Added regression coverage for dirty-flag preservation, retry scheduling, scheduled-skip behavior, forced flush behavior, retry reset after success, and duplicate notice throttling.

---

## [0.4.4]

### Changed
*   **UI read model**: Added `src/ui/model.rs::UiModel` as the read-only rendering snapshot derived from `App`, so TUI modules render from display-facing state instead of depending directly on the full app controller.
*   **Renderer boundaries**: Kept `ui::draw(frame, &app)` as the public adapter while routing header, controls, search, stations, deck, overlays, command palette, and diagnostics through `UiModel`.
*   **Visible station snapshots**: Moved visible-station and now-playing snapshots into the UI model so renderers do not recompute app selectors or reach into mutable runtime/audio/persistence internals.

### Removed
*   **UI text facade**: Removed the `src/ui/text.rs` compatibility facade after updating UI modules to use root-level `crate::text` helpers directly.

### Internal
*   Retired production use of several `App` overlay/selection helpers after the equivalent read-only behavior moved behind `UiModel`.
*   Updated UI helper tests to build `UiModel` snapshots where renderer helpers now expect the read model.
*   Added regression coverage for `UiModel` selector wiring, overlay helpers, command palette visibility, and borrowed station data.

---

## [0.4.3]

### Changed
*   **App construction**: Split production runtime loading from pure app state assembly with internal `AppParts` and `App::from_parts`, keeping `App::new(library)` as the public convenience constructor.
*   **Startup lifecycle wiring**: Extracted startup audio sync, warning aggregation, and autoplay setup into focused helpers so config/history loading, warning display, and auto-resume behavior are easier to test without changing playback semantics.
*   **Runtime orchestration**: Moved search debounce, Radio Browser search worker spawning, library metadata refresh worker spawning, and response draining out of `src/main.rs` into `src/runtime.rs::AppDriver`.
*   **Main loop clarity**: Reduced `src/main.rs` to CLI short-circuit, library/theme startup, terminal initialization, event polling, app updates, runtime ticking, and quit handling.

### Internal
*   Added regression coverage for injected app construction, startup warning behavior, autoplay failure visibility with a dead audio engine, runtime debounce state, and metadata refresh response draining.
*   Named the frame tick duration as `TICK_RATE` and moved search debounce timing into the runtime driver.

---

## [0.4.2]

### Changed
*   **Station persistence model**: Removed the duplicate `SavedStation` mirror type and now serialize `Station` directly while preserving load-time normalization for bitrate, UUID, country code, tags, language, codec, and homepage.
*   **Library loading flow**: Unified `Library::load` and `Library::load_existing` behind one internal missing-library policy so starter seeding and read-only empty-library behavior share the same parse/read path without changing their public behavior.
*   **Search prefix handling**: Search prefix help, aliases, API parameters, and display labels now come from one metadata table instead of repeated match chains.
*   **Playlist export boundary**: Moved M3U export filesystem work into `src/playlist_export.rs`, leaving `src/app/playback.rs::export_library` as UI-facing notice glue.
*   **Text helper boundary**: Moved unicode-aware text truncation helpers into root-level `src/text.rs`; `src/ui/text.rs` is now only a UI compatibility facade.

### Removed
*   **Unused dependency noise**: Removed the unused `crossterm` `event-stream` feature and stale commented tracing dependency placeholders from `Cargo.toml`.

### Internal
*   Added regression coverage for direct station persistence normalization, compact station serialization, missing-library fallback policies, playlist export paths/content, generated prefix examples, and alias-driven prefix lookup.

---

## [0.4.1]

### Fixed
*   **Silent audio-engine command failures**: Audio commands now report when the engine command channel is closed, and user-triggered playback actions surface a visible error instead of pretending playback changed.
*   **Station identity mismatches**: Library remove, contains, health updates, now-playing lookup, selection restoration, last-played selection, and track metadata matching now share normalized stream-URL matching instead of mixing raw URL equality with normalized identity logic.
*   **UUID whitespace edge cases**: Radio Browser UUID identity comparison now trims both sides before comparing, while still refusing to merge stations with conflicting non-empty UUIDs.

### Changed
*   **Audio engine loop structure**: Extracted `AudioLoopState` from `src/audio/engine_loop.rs::audio_loop` so command handling, fade ticks, connection completion, sink-end detection, and connection spawning are isolated without changing decoder or buffering behavior.
*   **Passive audio sync reporting**: Volume, output-device, and stream-metadata sync commands now return send status, allowing important call sites to detect failure without spamming notices from passive sync paths.

### Removed
*   **Dead audio prototypes**: Removed stale, uncompiled audio experiment files from `src/audio/`: `buffer.rs`, `buffer_meter.rs`, `decoded_source.rs`, `pcm_buffer.rs`, `pcm_buffer2.rs`, and `probe_reader.rs`.

### Internal
*   Added regression coverage for normalized station URL matching, UUID whitespace and conflict handling, normalized remove/contains/health/now-playing/select-playing behavior, track metadata URL matching, audio command-channel failure, and dead-engine app-state recovery.

---

## [0.4.0]

### Added
*   **Command palette**: Added `:` / `Ctrl+p` command search for common actions including station search, retry, stop, settings, theme changes, song-info metadata toggle, Playback Doctor, library metadata refresh, export, and help.
*   **Playback Doctor**: Added a diagnostics overlay for playback state, output device, song-info metadata mode, reconnect attempts, decoder state, recent events, and error hints.
*   **Stream Song Info Metadata setting**: Added a settings row for ICY now-playing metadata. It remains default-on and can be disabled per user preference.
*   **Library metadata refresh**: Added a command-palette-triggered refresh that enriches older saved stations with missing Radio Browser metadata while preserving saved-facing names, stream URLs, and genres.
*   **Import preview and enrich-only modes**: Added CLI import preview and enrich-only flows so users can inspect new stations, duplicates, enrichments, and skipped entries before saving.
*   **Station health memory**: Added local success/failure memory for saved stations, compact health badges in the library, and local health details in Station Details.

### Changed
*   **Direct MP3 live-stream playback path**: Playback now reads the HTTP response directly through the ICY-aware `StreamReader`, uses a small `BufReader`, and calls Rodio's MP3 decoder directly instead of the generic format-probing decoder.
*   **No internal playback queue in the active path**: The active module graph no longer includes the previous stream byte queue, buffer meter, prebuffer, downloader thread, or probe replay shim.
*   **Codec support is honest**: Search can still show codec metadata, but the active playback path is currently optimized for MP3 streams until explicit non-MP3 decoder selection is added.

### Improved
*   **Search explainability**: Highlighted search results now explain the strongest matching signals, such as exact tag, country code, codec, saved status, check health, HTTPS, votes, or clicks.
*   **Station Details organization**: Station Details now groups fields into Identity, Playback, Catalog, and Health sections with safer fallbacks for missing metadata.
*   **Playback diagnostics and recovery copy**: Playback errors now include more actionable retry, stop, output, metadata, decoder, and search guidance.
*   **CLI import reporting**: Import summaries now report added, enriched, and skipped counts separately.

### Fixed
*   **Slow or stuck stream startup on MP3 stations**: Bypassed Rodio's generic decoder probing path for the active stream path, avoiding the long-load/stutter behavior seen when live streams were treated too much like probeable files.
*   **Live-stream seek semantics**: The active stream reader still refuses real seeks instead of consuming or discarding live audio bytes.
*   **Health timestamp ordering**: Local station health compares numeric timestamps correctly, so newer failures and successes are classified accurately.
*   **Import duplicate handling**: Incoming import files are deduplicated against themselves as well as against the existing library.
*   **Metadata refresh safety**: Refresh matching rejects name-only candidates to avoid enriching a saved station from a similarly named Radio Browser neighbor.

### Internal
*   Added regression coverage for command palette routing, import preview, metadata refresh summaries, Playback Doctor rendering, station health, stream-reader metadata stripping, live-stream seek refusal, and grouped Station Details.
*   Stale audio experiment files still exist in the repository but are not wired into `src/audio.rs`; they should not be described as active playback behavior.

---

## [0.3.1] - 2026-06-18

### Added
*   **Structured Radio Browser search**: Search now supports focused prefixes for station names, tags/genres, country names or country codes, languages, and codecs: `name:`, `station:`, `tag:`, `genre:`, `country:`, `cc:`, `lang:`, `language:`, `codec:`, and `format:`. Plain text still searches station names.
*   **Richer station metadata**: Search results and saved stations can now carry Radio Browser UUIDs, country codes, tags, language, codec, homepage, last-check status, votes, and click counts.
*   **Expanded Station Details**: The `i` overlay now shows the richer station metadata when available, including trust/popularity fields and the station UUID.

### Fixed
*   **Structured search guidance**: Empty-result hints now explain what to try next based on the prefix being used, and unknown prefixes are clearly treated as plain station-name searches.
*   **Radio Browser metadata hardening**: Tags, codecs, country codes, bitrates, UUIDs, and last-check flags are normalized defensively before display or persistence.
*   **Search outage messages**: Radio Browser mirror failures now show a friendly user-facing summary while preserving server details internally.
*   **Playback startup and stutter**: Live radio streams no longer simulate forward seeks by reading and discarding real stream bytes during decoder probing, fixing long tuning delays and broken buffering on affected stations.
*   **Decoder read buffering**: Stream prebuffering now targets about two seconds of audio with a smaller 32 KiB floor and a shorter 2-second wait cap, while decoder reads go through a 64 KiB buffer to avoid tiny queue reads during stream probing.
*   **Visualizer audio path**: The visualizer is now a passive, non-blocking tap that copies small sample batches when the UI buffer is available instead of maintaining a separate decoded-PCM playback queue.
*   **Clean stream bytes**: Playback no longer requests ICY metadata by default, avoiding server-injected metadata bytes on streams where chunk timing can confuse decoders.
*   **Startup autoplay**: Last-played autoplay now starts the stored stream URL even when the saved-library URL no longer matches byte-for-byte after Radio Browser URL resolution.

### Improved
*   **Saved-station identity**: Saved search results are detected by Radio Browser UUID when available, falling back to normalized stream URL matching.
*   **Saved-station refresh**: Selecting an already-saved matching search result can refresh missing station metadata without duplicating the library entry or replacing the saved name/URL.
*   **Search ranking and dedupe**: Results are deduplicated and ranked locally so exact tag, country-code, language, and codec matches outrank loose popularity signals.
*   **In-app docs**: Help and README now surface structured-search examples and aliases.

### Internal
*   Split Radio Browser search into query, client, mapping, ranking, and station modules.
*   Expanded regression coverage for prefix parsing, metadata mapping, ranking, station identity, enrichment, legacy playlist compatibility, stream prebuffer targets, exact ICY metadata reads, and live-stream seek refusal.

---

## [0.2.4] - 2026-06-18

### Fixed
*   **CLI command handling**: Unknown CLI commands now report a clear error instead of silently launching the TUI.
*   **Release checklist**: Updated stale release commands and version references so future patch releases do not inherit 0.1.x examples.
*   **History wording**: Clarified Recent Tracks and persistent Listening History wording in user-facing docs and panel copy.

### Improved
*   **CLI export paths**: Export now creates missing parent directories for nested output paths.
*   **Config load warnings**: Malformed or unreadable persisted config now surfaces a startup warning while PulseDeck keeps running with safe defaults.
*   **Runtime hardening**: Buffer telemetry and theme palette access now avoid panics on poisoned locks.

### Internal
*   Added regression coverage for CLI unknown-command handling, nested export paths, config warning parsing, and history panel titling.

---

## [0.2.3] - 2026-06-16

### Changed
*   **Sleep timer timing**: Sleep timers now wait for active playback instead of silently counting down while no station is playing.

### Internal
*   Split shared UI text helpers, deck rendering, theme palettes, and visualizer DSP into smaller modules.
*   Replaced independent overlay booleans with a single `ActiveOverlay` state.
*   Grouped `App` navigation, search, playback, overlay, notice, and persistence state into focused structs.
*   Unified config-path handling for library, history, and UI-state persistence, with debounced writes flushed from the app tick.
*   Flattened audio status handling and split the audio engine loop into `src/audio/engine_loop.rs`.
*   Removed a dead audio-engine buffer field, hardened audio buffer lock errors, and named lifecycle timing constants.

---

## [0.2.2] - 2026-06-15

### Added
*   **Auto-reconnect**: Added resilient auto-reconnect backoff on unintended dropouts or errors.
*   **Persistent history**: Added opt-in history persistence for track history overlay.
*   **Sleep timer panel**: Added a sleep timer overlay (`t`) with 5-minute fine adjustments (`↑`/`+`, `↓`/`-`), one-key presets for 15/30/45/60/90/120 minutes, and an off toggle (`0`/`c`), all on an isolated input mode that cannot collide with other shortcuts.
*   **Import / export**: Added TUI (`e` key) and CLI import/export features for stations library.

---

## [0.2.1] - 2026-06-13

### Added
*   **Station Details Overlay**: Added an `i` shortcut in normal mode for inspecting the highlighted station's name, genre, country, bitrate, saved status, current track context, and stream URL.
*   **Recent Tracks Overlay**: Added a `g` shortcut for a session-only list of stream-provided track titles heard during the current run.
*   **Manual Stream Retry**: Added a plain `r` shortcut for retrying the current stream after playback errors without mapping legacy `Ctrl+r` behavior.
*   **Empty Library Onboarding**: Added an in-panel first-run guide that points new users toward search, auditioning, saving, settings, and help.
*   **Terminal Theme**: Added a terminal-native theme that uses ANSI colors and reset backgrounds for users who prefer their emulator palette.

### Changed
*   **Post-0.2 UX Language**: Reworded visible layout and visualizer labels around Split View, Library Focus, Signal Focus, RTA, Real Osc, and Sim Osc.
*   **Settings Overlay Copy**: Renamed the settings surface away from config-console language and added per-row descriptions plus saved-automatically guidance.

### Improved
*   **Adaptive Footer Hints**: The footer now emphasizes the most relevant actions for empty libraries, search, playback, errors, and open overlays instead of showing every shortcut at once.
*   **Search Action Clarity**: Search list titles and footer hints now make the `Space` preview versus `Enter` save-and-play distinction harder to miss.
*   **Overlay Behavior**: Help, settings, station details, and recent tracks now close or replace each other predictably, and `q` / `Esc` closes overlays before quitting.
*   **Playback Error Recovery**: Error-state hints now surface retry, stop, audio-output settings, and search as recovery actions.

### Removed
*   _Nothing yet._

---

## [0.2.0] - 2026-06-03

### Changed
*   **Focused 0.2 product reset**: PulseDeck now focuses on terminal radio playback, station discovery, saved library management, themes, visualizers, and audio reliability.

### Removed
*   Removed recording, local tape archive management, local tape playback, recording recovery, and tape file-management workflows.

### Added
*   _Nothing yet._

### Improved
*   **Stream Playback Prebuffer**: Added a short startup prebuffer and larger stream queue to smooth regular internet radio playback.

---

## [0.1.8] - 2026-06-02

### Added
*   **Recording Session Dashboard**: Added a live Tape Deck recording dashboard with station, elapsed time, capture path, file size, minimum duration, and snippet policy.
*   **Recording Recovery Journal**: Added a hidden session journal so pending or active recording sessions can be surfaced after an unexpected exit.
*   **Recording Recovery Actions**: Added keep, trash, and dismiss controls for abandoned recording recovery journals.
*   **Recording Duplicate Protection**: Added duplicate recording detection so existing artist/title captures are not overwritten.
*   **Richer Recording Metadata**: Added genre/category and source-stream context to completed MP3 ID3 tags when available.
*   **Local Tape Playback Modes**: Added Stop, Folder, All Recordings, Repeat, and Shuffle continuation modes for local tape playback.
*   **Local Tape Details Inspector**: Added an `i` shortcut for selected tape metadata and path details.
*   **Local Tape Rename and Move**: Added `Shift+R` rename and `Shift+M` move workflows for local recordings.
*   **Local Tape Progress Display**: Added elapsed / duration progress indicators for the currently playing local tape.
*   **Local Tape Library Browser**: Replaced the passive Tape History page with a disk-backed Local Tape Library for browsing captured recordings by folder.
*   **Local Tape Playback**: Added audio-engine support for playing recorded files directly through PulseDeck.
*   **Tape Archive Refresh and Delete Flow**: Added archive rescanning plus guarded `y`/`n` delete confirmation for selected local tape files.
*   **All Recordings Flat View**: Added a newest-first flat mode for browsing every local recording across folders.
*   **Local Tape Filtering**: Added tape-page filtering by title, folder, artist, extension, and filename.
*   **Local Tape Duration Labels**: Added best-effort `MM:SS` duration metadata for local recordings when decoders expose it.
*   **Local Tape Folder Opener**: Added an `o` shortcut for opening a selected recording's containing folder.
*   **Local Tape Playback Handoff**: Added automatic handoff to the next local recording in the same folder when a tape finishes.
*   **Compact Terminal Boundary Guard**: Added a root 80x24 terminal-size safety gate with a centered diagnostic screen before complex deck, station, help, or settings rendering runs.
*   **Search-Aware Name Truncation**: Added adaptive station-name truncation that pivots around the active search term when long result names would otherwise hide the match.
*   **Audio Output Recovery Retry**: Added a guarded one-shot recovery path for hardware-style sink failures by dropping stale output handles and retrying the current stream.

### Improved
*   **Recording Visibility**: Improved tape capture feedback so recording state is visible in the deck instead of only as transient footer notices.
*   **Recording Recovery Safety**: Failed recovery trash moves now keep the journal available for retry or a non-destructive keep/dismiss action.
*   **Recording Archive Safety**: Duplicate captures now produce a visible skip notice instead of silently replacing existing files.
*   **Local Tape Continuation Control**: Replaced hard-wired folder handoff with user-selectable local playback behavior.
*   **Local Tape File Management Safety**: Rename and move operations sanitize target names, prevent overwrite, stop active local playback first, and refresh the archive.
*   **Local Tape Playback Feedback**: Playing tape rows now surface progress without requiring a separate inspector.
*   **Recording Workflow Continuity**: Captured tracks are now visible and playable from inside the TUI after restart instead of only existing as external files.
*   **Local Tape Metadata Rows**: Improved local recording rows with format, duration when available, size, and folder context in All Recordings mode.
*   **Local Tape Help and Footer Hints**: Updated help and footer controls for local filtering, All Recordings mode, folder opening, refresh, and trash confirmation.
*   **Trash-Backed Tape Removal**: Local tape removal now moves files to the OS trash instead of permanently deleting them.
*   **Theme-Safe Clear Styling**: Routed root and overlay clear blocks through the semantic theme palette so light and dark themes keep consistent contrast.
*   **Buffer Status Backpressure**: Suppressed duplicate buffer-level status packets before they cross into the UI status queue.
*   **Selection Context Preservation**: Preserved library selection across search mode and remembered cursor position per genre category.
*   **Overlay Boundary Fallbacks**: Added compact fallback diagnostics for cramped help and settings overlays.

---

## [0.1.7] - 2026-06-01

### Fixed
*   **Documentation Parity**: Updated README, help overlay, and testing strategy docs for Audio Output settings, 15s–600s Min Song Duration controls, search-mode audio shortcuts, and audio-output smoke coverage.
*   **Quiet Audio Device Probing**: Suppressed native ALSA/JACK stderr diagnostics while enumerating or opening output devices so backend probe noise does not overwrite the terminal UI.

### Added
*   **Search Audio Escape Rails**: Added Ctrl/Alt volume and mute shortcuts inside search mode so core playback controls remain reachable without abandoning the active query.
*   **Selectable Audio Output Device**: Added a persisted settings row for choosing Default or a detected output device, allowing PipeWire/PulseAudio Bluetooth headphones to be targeted instead of always using Rodio's default sink.
*   **Search Audition Shortcut**: Added `Space` / `Ctrl+Enter` in search mode to stream the highlighted global result without saving it to the Library.

### Improved
*   **Fine Min Duration Settings**: Split Min Song Duration controls so Space cycles common presets including 45s and 300s, while directional controls nudge by 5 seconds within a 15s to 600s range.
*   **Overlay Critical Engine Alerts**: Mirrored playback engine errors inside help and settings overlays so stream failures remain visible even when modal screens cover the dashboard.
*   **Search Stale Response Telemetry**: Added a visible stale-response discard state so late async search payloads identify the ignored query instead of silently disappearing from the search bar.
*   **Adaptive Buffer Timing**: Replaced static bitrate-only buffer seconds with an EWMA consumption meter driven by real bytes popped from the playback queue, reducing VBR and burst-network status jitter.
*   **Treble Texture Spectrum Response**: Replaced the hard high-frequency gain shelf with a soft-knee curve and variance-aware treble expansion so crisp hats and synth arpeggios keep visual texture without reviving noisy final-band spikes.
*   **Audio Fade Visual Continuity**: Added an explicit fading-out status from the audio engine so deck status, reels, and visualizers remain active while the sink volume ramps down.
*   **Bounded Library Undo History**: Expanded station removal undo from a single volatile slot to a 10-entry history stack, letting repeated `u` restores roll back multiple recent deletions.
*   **Search Debounce Indicator**: Replaced the static `Searching soon` debounce message with a fast animated initializing indicator so search feels responsive immediately while debounce still protects API calls.
*   **Genre Cursor Preservation**: Kept the cursor anchored to the currently playing station when switching library genres, falling back to the first row only when the live station is absent.
*   **Disabled Settings Focus State**: Softened the selected state for disabled config rows so inactive settings no longer look fully adjustable when focused.
*   **Bidirectional Settings Cycling**: Added Left/Right and h/l/a/d directional shortcuts in the settings popup so cyclic values can step backward as well as forward.
*   **Progressive Volume Steps**: Changed `+` / `-` volume control to use finer 2% steps at low volume, 5% midrange steps, and faster 10% steps at high volume.
*   **Spectrum Tuning Feedback**: Kept the RTA Spectrum alive during `TUNING...` / connecting states with a subtle ambient pulse, matching the oscilloscope's existing interstitial feedback.

---

## [0.1.6] - 2026-05-26

### Improved
*   **Visual Enchantments Phase 1 - Cassette Geometry**: Stabilized the cassette deck illustration with fixed-width rows, fixed reel cells, cassette row-width tests, and theme-routed reel/status styling so animation no longer changes the cassette shape.
*   **Visual Enchantments Phase 2 - Deck Composition**: Reused the stable cassette design across split and full Bento layouts, framed the visualizer as a hardware signal screen, added visualizer mode titles, and upgraded the deck metadata into a bordered signal/status strip.
*   **Visual Enchantments Phase 3 - Spectrum Calibration**: Retuned the spectrum analyzer's visual response with a gentler gain curve, noise-floor gating, band smoothing, softer compression, and faster final-treble release so high-frequency bars look more natural without changing audio playback.
*   **Visual Enchantments Phase 4 - Footer and Help Polish**: Refined the footer into clearer status chips with layout/scope/recording labels, made shortcut hints more deck-aware, and refreshed the help overlay wording around Tape Deck, Tape History, and scope controls.
*   **Visual Enchantments Phase 5 - Library and Search Polish**: Refined station rows with clearer selected/playing markers, saved-result stars, compact country/bitrate metadata, safer name truncation, and calmer library/search titles.
*   **Tape History Naming**: Renamed the deck history page title from the sediment metaphor to `Tape History` so the visual language stays cassette-first.

---

## [0.1.5] - 2026-05-26

### Changed
*   **Project Rebrand**: Renamed DriftFM to PulseDeck to avoid name confusion with existing and historical radio-related uses of the old name. The crate, binary, app UI, notifications, README, and config paths now use PulseDeck naming.
*   **Config Migration**: Existing DriftFM config files are copied into the new PulseDeck config directory on first launch, preserving libraries and UI preferences while leaving the old files as a backup.

### Improved
*   **Recording Feedback Notices**: Pressing `r` now gives clear footer feedback when recording cannot start without playback, when tape capture is armed for the next track boundary, and when recording stops.
*   **Undoable Station Removal**: Removing a station with `f` now stores the most recent removal and shows a footer prompt so users can restore it with `u`.
*   **Settings Row Model**: Replaced hardcoded settings row indices with a typed `SettingRow` list shared by the reducer and settings overlay, making future settings safer to add.
*   **Settings Disabled-State Consistency**: The minimum song duration row now stays inert when partial snippets are kept, matching its dimmed disabled UI state.
*   **WSL Notification Fallback**: Desktop notifications now fall back to a Windows PowerShell notification balloon when PulseDeck is running under WSL and the normal Linux notification path is unavailable.
*   **Playback Pause Responsiveness**: Starting playback now marks the app as connecting immediately, and pause now acts directly on the audio sink to avoid delayed Space handling and visualizer/audio desync.
*   **Persisted UI State**: PulseDeck now remembers volume, mute state, layout mode, and visualizer mode across launches using a dedicated `ui-state.json` file.

### Added
*   **Recording Feedback Tests**: Added app-level tests covering recording notices for stopped, pending, and stopped-again states.
*   **Undo Removal Tests**: Added shortcut and app-state tests covering undo restore behavior, empty undo feedback, replacement of older undo slots, and filtered genre restores.
*   **Settings Row Tests**: Added settings tests for row mapping, navigation wrapping, and disabled minimum-duration behavior.
*   **WSL Notification Tests**: Added notifier tests for WSL kernel detection and PowerShell string escaping.
*   **Playback State Tests**: Added app-level tests covering immediate connecting state, stop state sync, and Space while connecting.
*   **UI State Tests**: Added tests for UI-state defaults, layout key round-tripping, visualizer clamping, and corrupted-value sanitizing.
