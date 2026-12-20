pub(super) const SEARCH_MIN_CHARS: usize = 2;

pub use crate::input_mode::InputMode;

/// Explicit search state for UI messages and stale-response handling.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchStatus {
    WaitingForInput,
    Debouncing {
        query: String,
    },
    Searching {
        query: String,
    },
    Ready {
        query: String,
    },
    Empty {
        query: String,
    },
    Error {
        query: String,
        message: String,
    },
    StaleResponseDiscarded {
        query: String,
        received_stale: String,
    },
}

/// Playback state visible to the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackState {
    Stopped,
    Connecting,
    Playing,
    FadingOut { current_volume: f32 },
    Paused,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaybackDiagnostics {
    pub output_device: String,
    /// Codec, sample rate and channels of the connected stream.
    pub stream_info: Option<String>,
    /// Usable output device names (without "Default"), cached so the Playback
    /// Doctor can decide on fixes without enumerating hardware per frame.
    pub output_devices: Vec<String>,
    pub metadata_enabled: bool,
    pub reconnect_attempts: u8,
    pub reconnect_limit: u8,
    pub auto_recoveries: u32,
    pub buffer_percent: u8,
    pub buffer_seconds: u32,
    pub last_event: Option<String>,
    pub last_error: Option<String>,
    pub last_recovery: Option<String>,
    pub decoder_state: DecoderState,
    /// Result of the startup audio device self-check.
    pub startup_audio_check: Option<super::audio_check::AudioCheckResult>,
    /// Most recent Playback Doctor fix the user ran, with its progress.
    pub recovery: Option<(
        super::recovery_actions::RecoveryActionKind,
        super::recovery_actions::ActionStatus,
    )>,
}

impl PlaybackDiagnostics {
    /// Create diagnostics with the initial output device and metadata config.
    pub fn new(output_device: String, metadata_enabled: bool, reconnect_limit: u8) -> Self {
        Self {
            output_device,
            metadata_enabled,
            reconnect_limit,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DecoderState {
    #[default]
    Idle,
    Connecting,
    Probing,
    Playing,
    Failed,
}

/// Display mode: Normal (full TUI) or Mini (compact 1-2 line output).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DisplayMode {
    Normal,
    Mini,
}

/// TUI Dashboard layout configurations.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LayoutMode {
    Split,     // Mode 0: Station list on left (55%), Signal Deck on right (45%)
    LeftOnly,  // Mode 1: Closed Bento, Station list full width (100%)
    RightOnly, // Mode 2: Signal Deck full width (100%)
}

/// Rows shown in the settings overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingRow {
    Notifications,
    AutoplayLast,
    OutputDevice,
    PauseOnDeviceDisconnect,
    Theme,
    StreamMetadata,
    SaveHistory,
    LoudnessNormalization,
    LoudnessTarget,
    EqMode,
    EqAutoPreamp,
}

impl SettingRow {
    pub const ALL: [Self; 11] = [
        Self::Notifications,
        Self::AutoplayLast,
        Self::OutputDevice,
        Self::PauseOnDeviceDisconnect,
        Self::Theme,
        Self::StreamMetadata,
        Self::SaveHistory,
        Self::LoudnessNormalization,
        Self::LoudnessTarget,
        Self::EqMode,
        Self::EqAutoPreamp,
    ];

    pub const COUNT: usize = Self::ALL.len();

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        match self {
            Self::Notifications => 0,
            Self::AutoplayLast => 1,
            Self::OutputDevice => 2,
            Self::PauseOnDeviceDisconnect => 3,
            Self::Theme => 4,
            Self::StreamMetadata => 5,
            Self::SaveHistory => 6,
            Self::LoudnessNormalization => 7,
            Self::LoudnessTarget => 8,
            Self::EqMode => 9,
            Self::EqAutoPreamp => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppNotice {
    Info(String),
    Error(String),
}
