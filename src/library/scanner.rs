use std::path::Path;
use std::sync::mpsc::Sender;
use walkdir::WalkDir;
use lofty::prelude::*;
use lofty::probe::Probe;
use crate::library::Track;

const EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a", "opus", "aac", "wma"];

pub fn scan(root: &Path, tx: Sender<Track>) {
    for entry in WalkDir::new(root).follow_links(true).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext  = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
        let is_audio = ext.map(|e| EXTENSIONS.contains(&e.as_str())).unwrap_or(false);
        if !is_audio {
            continue;
        }
        if let Some(track) = read_track(path) {
            if tx.send(track).is_err() {
                return;
            }
        }
    }
}

fn read_track(path: &Path) -> Option<Track> {
    let tagged   = Probe::open(path).ok()?.read().ok()?;
    let duration = tagged.properties().duration();

    let (title, artist, album) = tagged
        .primary_tag()
        .or_else(|| tagged.first_tag())
        .map(|tag| (
            tag.title().map(|s| s.to_string()),
            tag.artist().map(|s| s.to_string()),
            tag.album().map(|s| s.to_string()),
        ))
        .unwrap_or((None, None, None));

    let title = title.unwrap_or_else(|| {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string()
    });

    Some(Track {
        id:       0,
        path:     path.to_path_buf(),
        title,
        artist:   artist.unwrap_or_else(|| "Unknown Artist".into()),
        album:    album.unwrap_or_else(|| "Unknown Album".into()),
        duration,
    })
}
