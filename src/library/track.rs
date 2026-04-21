use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Duration,
}

impl Track {
    pub fn fmt_duration(&self) -> String {
        let s = self.duration.as_secs();
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
