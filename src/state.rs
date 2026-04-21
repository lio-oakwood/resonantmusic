use std::path::PathBuf;
use std::time::Duration;
use crate::library::{Playlist, Track};

#[derive(PartialEq, Clone, Copy)]
pub enum SortCol { Title, Artist, Album, Duration }

#[derive(PartialEq, Clone, Copy)]
pub enum SortDir { Asc, Desc }

pub struct AppState {
    pub tracks:        Vec<Track>,
    pub filtered:      Vec<usize>,
    pub search:        String,
    pub search_lower:  String,

    pub current:  Option<usize>,
    pub playback: Playback,
    pub shuffle:  bool,
    pub repeat:   Repeat,

    pub position: Duration,
    pub duration: Duration,
    pub volume:   f32,
    pub seeking:  bool,

    pub view:               View,
    pub scanning:           bool,
    pub open_folder_dialog: bool,

    // Playlists
    pub playlists:          Vec<Playlist>,
    pub active_playlist:    Option<i64>,
    pub playlist_tracks:    Vec<Track>,
    pub creating_playlist:  bool,
    pub new_playlist_name:  String,
    pub pending_playlist:   Option<String>,

    // Playlist rename
    pub renaming_playlist:         Option<i64>,
    pub rename_buffer:             String,
    pub pending_rename:            Option<(i64, String)>,

    // Playlist delete
    pub pending_delete_playlist:   Option<i64>,

    // Playlist drag-reorder
    pub playlist_drag_row:         Option<usize>,

    pub art_expanded: bool,

    // Sort
    pub sort_col: SortCol,
    pub sort_dir: SortDir,

    // Tagger
    pub tagging:        bool,
    pub tagging_status: String,
    pub start_tagging:  bool,

    // Settings / folder management
    pub folders:               Vec<PathBuf>,
    pub pending_remove_folder: Option<PathBuf>,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Playback { Stopped, Playing, Paused }

#[derive(PartialEq, Clone, Copy)]
pub enum Repeat { None, One, All }

#[derive(PartialEq, Clone, Copy)]
pub enum View { Library, Queue, Playlist, Settings }

impl Default for AppState {
    fn default() -> Self {
        Self {
            tracks:             Vec::new(),
            filtered:           Vec::new(),
            search:             String::new(),
            search_lower:       String::new(),
            current:            None,
            playback:           Playback::Stopped,
            shuffle:            false,
            repeat:             Repeat::None,
            position:           Duration::ZERO,
            duration:           Duration::ZERO,
            volume:             0.8,
            seeking:            false,
            view:               View::Library,
            scanning:           false,
            open_folder_dialog: false,
            playlists:          Vec::new(),
            active_playlist:    None,
            playlist_tracks:    Vec::new(),
            creating_playlist:  false,
            new_playlist_name:  String::new(),
            pending_playlist:   None,
            renaming_playlist:         None,
            rename_buffer:             String::new(),
            pending_rename:            None,
            pending_delete_playlist:   None,
            playlist_drag_row:         None,
            art_expanded:              false,
            sort_col:                  SortCol::Artist,
            sort_dir:                  SortDir::Asc,
            tagging:                   false,
            tagging_status:            String::new(),
            start_tagging:             false,
            folders:                   Vec::new(),
            pending_remove_folder:     None,
        }
    }
}

impl AppState {
    pub fn rebuild_filter(&mut self) {
        self.search_lower = self.search.to_lowercase();
        let q = &self.search_lower;
        self.filtered = if q.is_empty() {
            (0..self.tracks.len()).collect()
        } else {
            self.tracks.iter().enumerate()
                .filter(|(_, t)| {
                    t.title.to_lowercase().contains(q.as_str())
                        || t.artist.to_lowercase().contains(q.as_str())
                        || t.album.to_lowercase().contains(q.as_str())
                })
                .map(|(i, _)| i)
                .collect()
        };
        self.apply_sort();
    }

    pub fn apply_sort(&mut self) {
        let tracks = &self.tracks;
        let col = self.sort_col;
        let dir = self.sort_dir;
        self.filtered.sort_by(|&a, &b| {
            let ta = &tracks[a];
            let tb = &tracks[b];
            let ord = match col {
                SortCol::Title    => ta.title.to_lowercase().cmp(&tb.title.to_lowercase()),
                SortCol::Artist   => ta.artist.to_lowercase().cmp(&tb.artist.to_lowercase()),
                SortCol::Album    => ta.album.to_lowercase().cmp(&tb.album.to_lowercase()),
                SortCol::Duration => ta.duration.cmp(&tb.duration),
            };
            if dir == SortDir::Desc { ord.reverse() } else { ord }
        });
    }

    pub fn next_index(&self) -> Option<usize> {
        let cur = self.current?;
        if self.shuffle { return self.random_other(cur); }
        let pos  = self.filtered.iter().position(|&i| i == cur)?;
        let next = pos + 1;
        if next >= self.filtered.len() {
            if self.repeat == Repeat::All { Some(self.filtered[0]) } else { Option::None }
        } else {
            Some(self.filtered[next])
        }
    }

    pub fn prev_index(&self) -> Option<usize> {
        let cur = self.current?;
        if self.position.as_secs() > 3 { return Some(cur); }
        let pos = self.filtered.iter().position(|&i| i == cur)?;
        if pos == 0 {
            if self.repeat == Repeat::All { self.filtered.last().copied() } else { Some(cur) }
        } else {
            Some(self.filtered[pos - 1])
        }
    }

    fn random_other(&self, cur: usize) -> Option<usize> {
        let candidates: Vec<usize> = self.filtered.iter().copied().filter(|&i| i != cur).collect();
        if candidates.is_empty() { return Option::None; }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as usize;
        Some(candidates[seed % candidates.len()])
    }
}
