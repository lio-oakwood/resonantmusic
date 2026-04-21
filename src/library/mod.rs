mod track;
mod db;
pub mod scanner;
pub mod tagger;

pub use track::Track;
pub use db::Database;

#[derive(Clone, Debug)]
pub struct Playlist {
    pub id:   i64,
    pub name: String,
}
