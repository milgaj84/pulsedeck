mod aac_decoder;
mod ac3;
mod adts_stream;
mod capability;
mod codec;
mod codecs;
pub(super) mod decode;
pub(super) mod engine_loop_v2;
pub mod equalizer;
mod hls;
mod loudness;
mod metadata;
mod output;
mod output_manager;
mod panic_guard;
mod pcm_source;
pub(super) mod stream_source;
mod supervisor;
mod symphonia_backend;
#[cfg(test)]
mod test_http;
pub(super) mod types;
mod visualizer;
pub(super) mod volume;

pub use capability::{codec_capability, PlaybackCapability};
pub use panic_guard::quiet_panics_on_this_thread;
#[allow(unused_imports)]
pub use panic_guard::run_quiet;

use std::collections::VecDeque;

pub use output::{
    list_output_device_names, output_device_display_name, DEFAULT_OUTPUT_DEVICE_LABEL,
};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

pub(super) const HARDWARE_OUTPUT_ERROR_PREFIX: &str = "Hardware output error:";

pub use equalizer::{EqControl, EqMode, EqPreset, EQ_BAND_COUNT};
pub use loudness::LevelControl;
pub use types::DeviceRecoveryConfig;

/// Commands sent from the UI thread to the audio thread.
#[derive(Debug, Clone)]
pub enum AudioCommand {
    Play(String),
    Pause,
    Resume,
    Stop,
    SetVolume(f32),
    SetOutputDevice(Option<String>),
    SetStreamMetadata(bool),
    /// Switch loudness normalisation on or off and set its target (LUFS).
    SetLoudness {
        enabled: bool,
        target_lufs: f32,
    },
    /// Switch the 5-band equalizer on or off and update band gains (dB).
    SetEqualizer {
        enabled: bool,
        gains_db: [i8; EQ_BAND_COUNT],
        auto_preamp: bool,
    },
    /// Pause playback instead of auto-reopening fallback speakers when the output device disappears.
    SetPauseOnDeviceDisconnect(bool),
}

/// Status updates sent from the audio thread back to the UI.
#[derive(Debug, Clone)]
pub enum AudioStatus {
    Playing,
    Paused,
    Stopped,
    Error(String),
    Connecting,
    /// What the connected stream turned out to be, e.g. `"AAC · 48 kHz · stereo"`.
    StreamInfo {
        description: String,
    },
    Buffering {
        percent: u8,
    },
    #[cfg_attr(test, allow(dead_code))]
    FadingOut {
        current_volume: f32,
    },
    TrackChanged {
        url: String,
        title: String,
    },
    OutputDeviceChanged {
        active: Option<String>,
    },
    OutputDeviceChangeFailed {
        requested: Option<String>,
        active: Option<String>,
        error: String,
    },
    /// Active output device disappeared and playback was paused per `pause_on_device_disconnect`.
    DeviceDisconnected,
}

/// Abstraction for sending commands to and receiving status from an audio backend.
pub trait AudioSink: Send {
    fn send(&self, command: AudioCommand) -> bool;
    fn try_recv_status(&self) -> Option<AudioStatus>;
    /// The gain loudness normalisation is applying now, in dB; `None` when it
    /// is off or not available.
    fn loudness_gain_db(&self) -> Option<f32> {
        None
    }
}

/// Handle to communicate with the audio engine running on a background thread.
#[cfg_attr(test, allow(dead_code))]
pub struct AudioEngine {
    cmd_tx: mpsc::Sender<AudioCommand>,
    pub status_rx: mpsc::Receiver<AudioStatus>,
    level: Arc<LevelControl>,
    _eq: Arc<EqControl>,
}

#[cfg_attr(test, allow(dead_code))]
impl AudioEngine {
    pub fn spawn(
        sample_buffer: Arc<Mutex<VecDeque<f32>>>,
        recovery_config: DeviceRecoveryConfig,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioCommand>();
        let (status_tx, status_rx) = mpsc::channel::<AudioStatus>();

        let level = Arc::new(LevelControl::default());
        let eq = Arc::new(EqControl::default());
        let sample_buffer_clone = sample_buffer.clone();
        let engine_level = Arc::clone(&level);
        let engine_eq = Arc::clone(&eq);
        std::thread::spawn(move || {
            engine_loop_v2::EngineLoop::run(
                cmd_rx,
                status_tx,
                sample_buffer_clone,
                recovery_config,
                engine_level,
                engine_eq,
            );
        });

        Self {
            cmd_tx,
            status_rx,
            level,
            _eq: eq,
        }
    }
}

impl AudioSink for AudioEngine {
    fn send(&self, command: AudioCommand) -> bool {
        self.cmd_tx.send(command).is_ok()
    }

    fn try_recv_status(&self) -> Option<AudioStatus> {
        self.status_rx.try_recv().ok()
    }

    fn loudness_gain_db(&self) -> Option<f32> {
        self.level.enabled().then(|| self.level.gain_db())
    }
}

#[cfg(test)]
pub(crate) struct MockAudioSink {
    pub commands: std::cell::RefCell<Vec<AudioCommand>>,
    pub statuses: std::cell::RefCell<VecDeque<AudioStatus>>,
    pub send_succeeds: bool,
}

#[cfg(test)]
impl MockAudioSink {
    pub fn new() -> Self {
        Self {
            commands: std::cell::RefCell::new(Vec::new()),
            statuses: std::cell::RefCell::new(VecDeque::new()),
            send_succeeds: true,
        }
    }

    pub fn disconnected() -> Self {
        Self {
            commands: std::cell::RefCell::new(Vec::new()),
            statuses: std::cell::RefCell::new(VecDeque::new()),
            send_succeeds: false,
        }
    }
}

#[cfg(test)]
impl AudioSink for MockAudioSink {
    fn send(&self, command: AudioCommand) -> bool {
        self.commands.borrow_mut().push(command);
        self.send_succeeds
    }

    fn try_recv_status(&self) -> Option<AudioStatus> {
        self.statuses.borrow_mut().pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_audio_sink_disconnected_returns_false_on_send() {
        let mock = MockAudioSink::disconnected();
        assert!(!mock.send(AudioCommand::Stop));
        assert_eq!(mock.commands.borrow().len(), 1);
    }

    #[test]
    fn mock_audio_sink_new_returns_true_on_send() {
        let mock = MockAudioSink::new();
        assert!(mock.send(AudioCommand::Pause));
        assert_eq!(mock.commands.borrow().len(), 1);
    }

    #[test]
    fn mock_audio_sink_returns_queued_statuses() {
        let mock = MockAudioSink::new();
        mock.statuses.borrow_mut().push_back(AudioStatus::Playing);
        mock.statuses.borrow_mut().push_back(AudioStatus::Stopped);

        assert!(matches!(mock.try_recv_status(), Some(AudioStatus::Playing)));
        assert!(matches!(mock.try_recv_status(), Some(AudioStatus::Stopped)));
        assert!(mock.try_recv_status().is_none());
    }

    #[test]
    fn output_switch_failure_status_keeps_requested_and_active_values() {
        let status = AudioStatus::OutputDeviceChangeFailed {
            requested: Some("USB DAC".to_string()),
            active: None,
            error: "not found".to_string(),
        };

        assert!(matches!(
            status,
            AudioStatus::OutputDeviceChangeFailed {
                requested: Some(_),
                active: None,
                ..
            }
        ));
    }
}
