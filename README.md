<div align="center">

# ✦ PulseDeck ✦

**Internet radio in your terminal. Search, tune in, listen.**

[![Crates.io](https://img.shields.io/crates/v/pulsedeck.svg)](https://crates.io/crates/pulsedeck)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Platform: Windows | Linux | macOS](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue.svg)](#installation)
[![CI](https://github.com/milgaj84/pulsedeck/actions/workflows/ci.yml/badge.svg)](https://github.com/milgaj84/pulsedeck/actions/workflows/ci.yml)

</div>

![PulseDeck - Cyber-Deck TUI Interface](assets/screenshot.png)

---

## You want to listen to radio. You open a terminal.

You don't want to open a browser tab that eats 300MB of RAM. You don't want an Electron app. You don't want to wrestle with `ffplay` and stream URLs. You just want music playing while you work — something you can launch, tune, and forget about.

**PulseDeck is that.**

One command to install. One keypress to search 30,000+ stations worldwide. One more to start listening. It remembers what you like, switches stations with smooth fades, and reconnects automatically when streams drop. When you close it tomorrow, it picks up where you left off.

```bash
cargo install pulsedeck
```

That's it. No config files. No API keys. Launch it and you're listening in seconds.

---

## Your first 30 seconds

```
$ pulsedeck
```

PulseDeck starts with handpicked stations ready to go. But you want something specific:

1. Press `/` — search opens
2. Type `tag:ambient` — results appear as you type
3. Press `Tab` on one to preview it (no commitment)
4. Like it? Press `Enter` — saved to your library forever
5. Press `Esc` to close search. You're listening.

That's the loop. **Search → Preview → Save → Listen.** Everything else is optional.

---

## What you get

<table>
<tr><td>

**🎵 Listening**
- 30,000+ stations via radio-browser.info
- Perceptual volume curve with click-free resume fade-in and smooth fade transitions
- Two-stage auto-reconnect, playback heartbeat watchdog, and per-station backup URL failover
- HLS (`.m3u8`) radio streams in MPEG-TS, packed audio or fragmented MP4 (CMAF), AAC, MP3, Opus, AC-3 and E-AC-3, with track titles and AES-128 or SAMPLE-AES encryption (DRM-protected and video streams are not supported)
- Opus, Vorbis, FLAC, AAC (including HE-AAC at full quality), MP3, AC-3 and E-AC-3 stations
- Loudness normalisation: stations that are mastered 10 LU louder or quieter than the rest are brought to one level, gently and with a limiter against clipping (on by default; switch it off in settings)
- Smart 5-band graphic equalizer (`E`): live click-free 60 Hz–12 kHz biquad EQ with `Global`, `Per-Station`, and genre-aware `Smart Auto` modes, Auto-Preamp clipping protection, 10 built-in presets, and custom saved presets
- Live audio output device switching and automatic pause on device disconnect
- Media keys and desktop player widgets on Linux and the BSDs (MPRIS): play/pause, next/previous station, stop, quit and volume from your keyboard, GNOME/KDE panel or `playerctl`, with station artwork, artist, and song shown
- Sleep timer with 30-second smooth fade-out
- Desktop notifications for track changes

</td><td>

**📚 Your Library**
- Stations persist between sessions
- Favorites float to the top (★)
- Genre tabs, fuzzy filter, `@group` custom station groups, listening stats (`Most Played` sort)
- Add custom streams (`n`) and edit saved stations (`Ctrl+e`) right in the TUI with groups, tags, backup mirror URLs, clipboard paste, cursor editing, and live `Ctrl+t` URL testing
- Track bookmarks (`saved_tracks.json`) and OSC 52 clipboard copy (track title / station URL)
- Concurrent library health scanner (`pulsedeck check` and in-TUI)
- Station presets (like TV channel buttons) and M3U/JSON import/export

</td></tr>
<tr><td>

**🎨 The Vibe**
- 6 themes (Retrowave, Catppuccin ×4, Terminal)
- 3 visualizers (Spectrum, Oscilloscope ×2)
- 3 dashboard layouts
- Mini mode for tmux panes
- Station health dots (green/yellow/red)

</td><td>

**⚙️ Your Way**
- Customizable keybindings (JSON)
- Unified TOML config with hot-reload
- Crash-resistant atomic file persistence
- Command palette & fuzzy quick-switcher (`:`, `Ctrl+p`, or `Ctrl+k`)
- Waybar / Polybar / tmux live status integration (`pulsedeck status`)
- CLI mode for import/export/check/status/doctor
- Works on Windows, Linux, macOS, WSL

</td></tr>
</table>

---

## Installation

**Prebuilt binaries:** download the archive for your platform from the [latest release](https://github.com/milgaj84/pulsedeck/releases/latest) (Linux x86_64, macOS Intel and Apple Silicon, Windows x86_64), unpack it and run `pulsedeck`. Each archive has a `.sha256` file to verify the download. On Linux the ALSA runtime library (`libasound2`) must be installed.

**From source — you need:** [Rust & Cargo](https://rustup.rs/) (1.89+), plus [CMake](https://cmake.org/) (3.16+) and a C compiler, because the Opus decoder (libopus) is compiled in.

```bash
cargo install --locked pulsedeck
```

> **Linux users** — install ALSA headers first:
> ```bash
> sudo apt-get install libasound2-dev   # Debian/Ubuntu
> sudo dnf install alsa-lib-devel       # Fedora
> sudo apt-get install build-essential cmake   # Debian/Ubuntu: C compiler and CMake
> sudo dnf install gcc gcc-c++ cmake           # Fedora
> ```
>
> **macOS** — `xcode-select --install` and `brew install cmake`. **Windows** — the Visual Studio Build Tools (C++ workload) and CMake (`winget install Kitware.CMake`).

Or build from source:
```bash
git clone https://github.com/milgaj84/pulsedeck.git
cd pulsedeck
cargo run --release
```

---

## Controls

PulseDeck is keyboard-driven. Press `h` anytime for the full reference.

**The essentials:**

| Key | What happens |
| :--- | :--- |
| `/` | Open search |
| `Enter` | Play (or save + play from search) |
| `Space` | Pause/resume (types a space while searching) |
| `Tab` | Preview the highlighted result (in search) |
| `j`/`k` or `↑`/`↓` | Navigate |
| `+`/`-` | Volume |
| `m` | Mute |
| `S` | Cycle library sort mode |
| `b` | Cycle layout |
| `v` | Cycle visualizer |
| `q` | Quit |

**Search prefixes** for focused queries:

| Type | Example |
| :--- | :--- |
| `tag:ambient` | Search by genre/tag |
| `country:JP` | Search by country |
| `lang:english` | Search by language |
| `codec:mp3` | Search by stream format |

**Power user shortcuts:**

| Key | What |
| :--- | :--- |
| `:` / `Ctrl+p` / `Ctrl+k` | Command palette & fuzzy station quick-switcher |
| `*` | Toggle favorite |
| `Ctrl+l` | Filter library |
| `Ctrl+1`–`5` | Assign preset slot |
| `Alt+1`–`5` | Play from preset |
| `E` | 5-band equalizer |
| `n` / `Ctrl+e` | Add / edit station |
| `t` | Sleep timer |
| `F6` | Mini mode |
| `i` | Station details |
| `d` | Playback doctor |

---

## Media keys and desktop controls

On Linux and the BSDs PulseDeck registers with the desktop as a media player (MPRIS, as `org.mpris.MediaPlayer2.pulsedeck`), so the keyboard's play/pause, next and previous keys, the GNOME and KDE media widgets, lock-screen controls and command-line tools work with it. Next and previous move to the next or previous station in the list on screen, and tracks formatted as `"Artist - Song"` are split into artist, title, and station album for desktop widgets. For example:

```bash
playerctl -p pulsedeck play-pause
playerctl -p pulsedeck next
playerctl -p pulsedeck metadata
```

It needs a D-Bus session bus (every desktop session has one); without one, or with `media_controls = false` (which hot-reloads without restarting), PulseDeck simply runs without it. macOS and Windows media keys are not supported yet. To build without it: `cargo install --locked pulsedeck --no-default-features`.

---

## Making it yours

Press `,` to open settings, or edit `~/.config/pulsedeck/pulsedeck.toml`:

```toml
[audio]
output_device = "Built-in Speakers"
default_volume = 80
loudness_normalization = true   # even out the volume of different stations
loudness_target_lufs = -16      # -30 to -10; settings offer -14, -16, -18, -23
pause_on_device_disconnect = true  # pause instead of blasting fallback speakers on unplug
eq_enabled = false              # 5-band graphic equalizer (press E in TUI)
eq_mode = "global"              # global | per_station | smart_auto
eq_auto_preamp = true           # automatic headroom attenuation when boosting bands
eq_preset = "flat"              # built-in or custom preset name
eq_bands = [0, 0, 0, 0, 0]      # dB (-12 to +12) for 60Hz, 250Hz, 1kHz, 4kHz, 12kHz

# [audio.eq_presets]
# "My Radio" = [2, 1, 0, 1, 2]

[ui]
theme = "Retrowave"        # Retrowave | Catppuccin Mocha | Macchiato | Frappé | Latte | Terminal
notifications_enabled = true
media_controls = true      # media keys and desktop player widgets (Linux and BSD)

[playback]
autoplay_last = true       # pick up where you left off
save_history = true        # remember every song title
reconnect_max_attempts = 3
reconnect_backoff_seconds = [3, 6, 12]

[discover]
genre_weight = 3
exclude_tags = ["news", "talk"]
```

Config hot-reloads — edit the file and PulseDeck picks up changes without restart.

Drop a `keybindings.json` next to it to remap anything:

```json
[
  {"key": "char(k)", "modifiers": ["ctrl"], "action": "prev_station", "mode": "Normal"},
  {"key": "f5", "modifiers": [], "action": "toggle_mute"}
]
```

---

## CLI

PulseDeck also works headless for library management:

```bash
pulsedeck export ~/backup.m3u        # export library
pulsedeck import ~/stations.m3u      # merge new stations
pulsedeck import file.json --preview # dry run, show what would change
pulsedeck import file.m3u --enrich-only  # refresh existing stations, add nothing
pulsedeck config init                # generate default pulsedeck.toml
pulsedeck config show                # print the effective configuration
pulsedeck keybindings validate       # check your keybindings file
pulsedeck keybindings list           # list every effective keybinding
pulsedeck check                      # concurrent dead-link & latency scan across your library
pulsedeck check --dead-only          # list only unreachable stations (also supports --json)
pulsedeck status                     # live playback status for Waybar / Polybar / tmux (--json / --format)
pulsedeck doctor                     # diagnostics: paths, config, audio, loudness, equalizer, media controls, library
pulsedeck doctor --network           # also check the Radio Browser servers
```

`pulsedeck doctor` is read-only and exits non-zero when a check fails, so paste its output into bug reports.

---

## Coming back tomorrow

PulseDeck remembers everything: your library, volume, theme, layout, visualizer mode, mute state. Enable **Auto-resume** in settings and it starts playing your last station on launch. No setup, no ceremony. Open terminal → music plays.

---

## Platform support

| Platform | Status |
| :--- | :--- |
| Linux | ✅ ALSA / PulseAudio / PipeWire |
| macOS | ✅ CoreAudio |
| Windows | ✅ WASAPI |
| WSL | ✅ with native Windows toast notifications |

---

## How it works (for the curious)

<details>
<summary>Audio engine architecture</summary>

PulseDeck treats internet radio as a live stream, not a seekable file. The audio engine runs on a dedicated OS thread with a single-owner state machine. Generation-guarded worker threads ensure rapid station switching discards stale connections instantly. A bounded prebuffer with timeout guarantees the engine never hangs in `Connecting`.

Codec support: MP3, AAC-LC, OGG/Vorbis, FLAC, WAV via Symphonia probing, HE-AAC and HE-AAC v2 (SBR and parametric stereo) via the pure-Rust `rusty_aac` decoder, Opus (mono and stereo) via libopus, and AC-3/E-AC-3 via the pure-Rust `oxideav-ac3` decoder (surround is mixed down to stereo), with reliable stream classification. HLS playlists are followed by a small fetcher thread (decrypting AES-128 segments and SAMPLE-AES audio samples with the RustCrypto `aes`/`cbc` crates) and in-house MPEG-TS and fragmented-MP4 demuxers (including byte-range segments) that turn the segments into one continuous AAC, MP3, Opus, AC-3 or E-AC-3 stream, with ID3 timed metadata read for track titles, so the decoder treats them like any other station. Windows Media (WMA/ASF) streams cannot be decoded and are reported as unsupported. ICY metadata is stripped by a dedicated reader that provably never leaks metadata bytes into the decoder. The visualizer is a passive tap that never blocks audio. Live output device switching is transactional and preserves active playback on failure.

If something goes wrong, press `d` for the Playback Doctor — it shows diagnostics, context-aware recovery hints, and numbered one-click fixes you can execute directly.

</details>

<details>
<summary>Code quality</summary>

- Zero clippy warnings (`cargo clippy -- -D warnings`)
- 2100+ tests: unit, integration, state-transition, and property-based (proptest)
- Strict architecture: business logic has zero UI dependencies
- Trait-abstracted I/O (audio, network, notifications) for testability
- CI: fmt, clippy, test, release build, dependency audit

</details>

<details>
<summary>Built with</summary>

All native Rust — no ffmpeg, no Python, no Electron. A single self-contained binary.

- [Ratatui](https://ratatui.rs/) — Terminal UI
- [Rodio](https://github.com/RustAudio/rodio) + [CPAL](https://github.com/RustAudio/cpal) + [Symphonia](https://github.com/pdeljanov/Symphonia) — Audio
- [Tokio](https://tokio.rs/) — Async runtime
- [reqwest](https://docs.rs/reqwest) — HTTP + ICY streaming

</details>

---

<div align="center">

*A neon radio console for the terminal. Quick to launch, easy to tune, built for listening.*

MIT License — [see LICENSE](LICENSE)

</div>
