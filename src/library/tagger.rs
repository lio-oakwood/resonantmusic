use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub enum TaggerEvent {
    Progress(String),
    TrackUpdated { path: PathBuf, title: String, artist: String, album: String },
    Done,
}

struct MbMeta {
    title:  String,
    artist: Option<String>,
    album:  Option<String>,
}

// ── Filename parsing ──────────────────────────────────────────────────────────

fn clean_stem(stem: &str) -> String {
    let mut s = stem.to_string();
    // Strip _spotdown.org download suffix
    if let Some(pos) = s.find("_spotdown.org") {
        s.truncate(pos);
    }
    // Strip (youtube) suffix (case-insensitive)
    let lower = s.to_lowercase();
    if let Some(pos) = lower.rfind("(youtube)") {
        s.truncate(pos);
    }
    s.trim().to_string()
}

fn strip_feat(s: &str) -> String {
    let mut result = s.to_string();
    for (open, close) in [("(feat.", ')'), ("[feat.", ']')] {
        loop {
            let lower = result.to_lowercase();
            if let Some(start) = lower.find(open) {
                if let Some(off) = result[start..].find(close) {
                    result = format!("{}{}", &result[..start], &result[start + off + 1..]);
                    continue;
                }
            }
            break;
        }
    }
    result.trim().to_string()
}

fn parse_filename(path: &Path) -> (Option<String>, String) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let name = clean_stem(&stem);

    if let Some(dash) = name.find(" - ") {
        let left  = name[..dash].trim().to_string();
        let right = name[dash + 3..].trim().to_string();
        // If right side is a modifier word, treat whole thing as title
        let rl = right.to_lowercase();
        let is_modifier = ["remaster", "deluxe", "live at", "live from",
                           "instrumental", "acoustic", "demo", "radio edit"]
            .iter().any(|kw| rl.starts_with(kw));
        if is_modifier {
            return (None, strip_feat(&left));
        }
        return (Some(strip_feat(&left)), strip_feat(&right));
    }

    (None, strip_feat(&name))
}

// ── MusicBrainz API ───────────────────────────────────────────────────────────

fn query_mb(title: &str, artist: Option<&str>) -> Result<Option<MbMeta>, String> {
    let query = match artist {
        Some(a) => format!("recording:\"{}\" AND artist:\"{}\"", title, a),
        None    => format!("recording:\"{}\"", title),
    };

    let resp: serde_json::Value = ureq::get("https://musicbrainz.org/ws/2/recording/")
        .set("User-Agent", "Resonant/0.1.0 (leonarman01@gmail.com)")
        .query("query", &query)
        .query("limit", "1")
        .query("fmt", "json")
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;

    let recordings = match resp["recordings"].as_array() {
        Some(r) if !r.is_empty() => r.clone(),
        _ => return Ok(None),
    };

    let rec      = &recordings[0];
    let mb_title = rec["title"].as_str().unwrap_or(title).to_string();

    let artist_name = rec["artist-credit"]
        .as_array()
        .map(|credits| {
            credits.iter()
                .filter_map(|ac| {
                    ac["name"].as_str().or_else(|| ac["artist"]["name"].as_str())
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());

    let album = rec["releases"]
        .as_array()
        .and_then(|rels| rels.first())
        .and_then(|rel| rel["title"].as_str())
        .map(|s| s.to_string());

    Ok(Some(MbMeta { title: mb_title, artist: artist_name, album }))
}

// ── Tag writing ───────────────────────────────────────────────────────────────

fn write_tags(path: &Path, meta: &MbMeta) -> Result<(), String> {
    use lofty::prelude::*;
    use lofty::probe::Probe;
    use lofty::config::WriteOptions;

    let mut tagged = Probe::open(path)
        .map_err(|e| e.to_string())?
        .read()
        .map_err(|e| e.to_string())?;

    let has_primary = tagged.primary_tag().is_some();
    let tag_opt = if has_primary { tagged.primary_tag_mut() } else { tagged.first_tag_mut() };
    if let Some(tag) = tag_opt {
        tag.set_title(meta.title.clone());
        if let Some(a) = &meta.artist { tag.set_artist(a.clone()); }
        if let Some(al) = &meta.album { tag.set_album(al.clone()); }
    }

    tagged.save_to_path(path, WriteOptions::default())
        .map_err(|e| e.to_string())
}

// ── Core tag logic ────────────────────────────────────────────────────────────

fn try_tag(path: &Path, title: &str, artist: Option<&str>) -> Result<Option<MbMeta>, String> {
    let meta = query_mb(title, artist)?;

    // If not found and we had an artist guess, retry without it
    if meta.is_none() && artist.is_some() {
        thread::sleep(Duration::from_millis(1200));
        if let Some(m) = query_mb(title, None)? {
            write_tags(path, &m).ok();
            return Ok(Some(m));
        }
        return Ok(None);
    }

    if let Some(m) = meta {
        write_tags(path, &m).ok();
        return Ok(Some(m));
    }

    Ok(None)
}

// ── Public entry point ────────────────────────────────────────────────────────

pub fn tag_tracks(paths: Vec<PathBuf>, tx: Sender<TaggerEvent>) {
    for path in paths {
        let (artist, title) = parse_filename(&path);
        let filename = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        // Step 1: immediately apply filename-parsed data
        let fn_artist = artist.clone().unwrap_or_else(|| "Unknown Artist".into());
        let fn_meta = MbMeta { title: title.clone(), artist: artist.clone(), album: None };
        write_tags(&path, &fn_meta).ok();
        tx.send(TaggerEvent::Progress(format!("{} → from filename", filename))).ok();
        tx.send(TaggerEvent::TrackUpdated {
            path:   path.clone(),
            title:  title.clone(),
            artist: fn_artist,
            album:  "Unknown Album".into(),
        }).ok();

        // Step 2: search MusicBrainz — overwrite if a match is found
        thread::sleep(Duration::from_millis(1200));
        match try_tag(&path, &title, artist.as_deref()) {
            Ok(Some(meta)) => {
                let t  = meta.title.clone();
                let a  = meta.artist.unwrap_or_else(|| "Unknown Artist".into());
                let al = meta.album.unwrap_or_else(|| "Unknown Album".into());
                tx.send(TaggerEvent::Progress(format!("{} → tagged", filename))).ok();
                tx.send(TaggerEvent::TrackUpdated { path, title: t, artist: a, album: al }).ok();
            }
            Ok(None) => {
                // filename data already applied above — nothing more to do
            }
            Err(e) => {
                tx.send(TaggerEvent::Progress(format!("{} → MB error: {}", filename, e))).ok();
            }
        }

        thread::sleep(Duration::from_millis(1200));
    }

    tx.send(TaggerEvent::Done).ok();
}
