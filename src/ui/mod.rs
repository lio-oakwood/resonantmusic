pub mod theme;
pub mod sidebar;
pub mod tracklist;
pub mod controls;
pub mod settings;

pub enum Action {
    Play(usize),
    AddToPlaylist { track_id: i64, playlist_id: i64 },
    RemoveFromPlaylist { track_id: i64 },
    MovePlaylistTrack { from_pos: usize, to_pos: usize },
}
