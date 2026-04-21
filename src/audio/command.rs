use std::path::PathBuf;
use std::time::Duration;

#[allow(dead_code)]
pub enum Command {
    Load { path: PathBuf, duration: Duration },
    Pause,
    Resume,
    Stop,
    Seek(Duration),
    Volume(f32),
    Quit,
}

pub enum Event {
    Position { pos: Duration, duration: Duration },
    TrackEnded,
    Error(String),
}
