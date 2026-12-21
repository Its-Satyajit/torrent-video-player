/// Low-level events received from libmpv's event queue.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    StartFile,
    FileLoaded,
    PlaybackRestart,
    EndFile {
        reason: EndFileReason,
        error: Option<String>,
    },
    PropertyChanged {
        name: String,
        value: PropertyValue,
    },
    Log {
        level: String,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndFileReason {
    Eof,
    Stop,
    Quit,
    Error,
    Redirect,
    Other(i32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PropertyValue {
    Flag(bool),
    Double(f64),
    Int(i64),
    String(String),
    None,
}

/// Summary of one drain of the player backend's events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerEvents {
    /// Player state may have changed in a way the UI redraws for.
    pub changed: bool,
    /// The only visible change was the playback position; chrome and metadata
    /// are unchanged.
    pub position_only: bool,
}
