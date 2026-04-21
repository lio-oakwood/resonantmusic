use std::path::{Path, PathBuf};
use rusqlite::{Connection, Result, params};
use crate::library::Playlist;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let version: i32 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;

        if version < 2 {
            // Drop old track-ID-based schema; tracks are now filesystem-only
            self.conn.execute_batch("
                DROP TABLE IF EXISTS playlist_tracks;
                DROP TABLE IF EXISTS tracks;
            ")?;
            self.conn.execute_batch("PRAGMA user_version = 2")?;
        }

        self.conn.execute_batch("
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS folders (
                path TEXT PRIMARY KEY
            );
            CREATE TABLE IF NOT EXISTS playlists (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT    NOT NULL
            );
            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                path        TEXT    NOT NULL,
                position    INTEGER NOT NULL DEFAULT 0,
                UNIQUE(playlist_id, path)
            );
        ")
    }

    // ── Folders ───────────────────────────────────────────────────────────────

    pub fn add_folder(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO folders (path) VALUES (?1)",
            [path.to_string_lossy().as_ref()],
        )?;
        Ok(())
    }

    pub fn remove_folder(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM folders WHERE path = ?1",
            [path.to_string_lossy().as_ref()],
        )?;
        Ok(())
    }

    pub fn folders(&self) -> Result<Vec<PathBuf>> {
        let mut stmt = self.conn.prepare("SELECT path FROM folders")?;
        let rows = stmt
            .query_map([], |r| Ok(PathBuf::from(r.get::<_, String>(0)?)))?
            .collect::<Result<Vec<_>>>()?;
        Ok(rows)
    }

    // ── Playlists ─────────────────────────────────────────────────────────────

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        self.conn.execute("INSERT INTO playlists (name) VALUES (?1)", [name])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name FROM playlists ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt
            .query_map([], |r| Ok(Playlist { id: r.get(0)?, name: r.get(1)? }))?
            .collect::<Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE playlists SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        Ok(())
    }

    // ── Playlist tracks (path-based) ──────────────────────────────────────────

    pub fn add_track_to_playlist(&self, playlist_id: i64, path: &Path) -> Result<()> {
        let pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            [playlist_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, path, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, path.to_string_lossy().as_ref(), pos],
        )?;
        Ok(())
    }

    pub fn remove_track_from_playlist(&self, playlist_id: i64, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND path = ?2",
            params![playlist_id, path.to_string_lossy().as_ref()],
        )?;
        Ok(())
    }

    pub fn playlist_track_paths(&self, playlist_id: i64) -> Result<Vec<PathBuf>> {
        let mut stmt = self.conn.prepare(
            "SELECT path FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([playlist_id], |r| Ok(PathBuf::from(r.get::<_, String>(0)?)))?
            .collect::<Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn move_track_in_playlist(
        &self,
        playlist_id: i64,
        from_pos: usize,
        to_pos: usize,
    ) -> Result<()> {
        let paths: Vec<String> = {
            let mut stmt = self.conn.prepare(
                "SELECT path FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
            )?;
            let result = stmt.query_map([playlist_id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>>>()?;
            result
        };

        if from_pos >= paths.len() || to_pos >= paths.len() || from_pos == to_pos {
            return Ok(());
        }

        let mut reordered = paths.clone();
        let item = reordered.remove(from_pos);
        reordered.insert(to_pos, item);

        for (pos, path) in reordered.iter().enumerate() {
            self.conn.execute(
                "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND path = ?3",
                params![pos as i64, playlist_id, path],
            )?;
        }
        Ok(())
    }
}
