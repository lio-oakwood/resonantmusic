use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use eframe::egui;
use crate::audio::{AudioEngine, Command, Event};
use crate::library::{Database, Track, scanner, tagger};
use crate::library::tagger::TaggerEvent;
use crate::state::{AppState, Playback, Repeat};
use crate::ui::{self, theme, Action};

pub struct App {
    state:            AppState,
    audio_tx:         Sender<Command>,
    audio_rx:         Receiver<Event>,
    scan_rx:          Option<Receiver<Track>>,
    folder_dialog_rx: Option<Receiver<Option<PathBuf>>>,
    db:               Database,

    album_art:        Option<egui::TextureHandle>,
    current_art_idx:  Option<usize>,
    art_load_rx:      Option<Receiver<Option<(Vec<u8>, [usize; 2])>>>,
    loaded_playlist_id: Option<i64>,
    tagger_rx:        Option<Receiver<TaggerEvent>>,
    next_track_id:    i64,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        AudioEngine::spawn(cmd_rx, evt_tx);

        let db_path = data_path();
        let db      = Database::open(&db_path).expect("failed to open library database");

        let folders   = db.folders().unwrap_or_default();
        let playlists = db.playlists().unwrap_or_default();

        let mut state      = AppState::default();
        state.playlists = playlists;
        state.folders   = folders.clone();
        state.rebuild_filter();

        let mut app = App {
            state,
            audio_tx:           cmd_tx,
            audio_rx:           evt_rx,
            scan_rx:            None,
            folder_dialog_rx:   None,
            db,
            album_art:          None,
            current_art_idx:    None,
            art_load_rx:        None,
            loaded_playlist_id: None,
            tagger_rx:          None,
            next_track_id:      0,
        };

        app.audio_tx.send(Command::Volume(app.state.volume)).ok();

        // Tracks come exclusively from scanning — no DB cache
        if !folders.is_empty() {
            app.start_scan(folders);
        }

        app
    }

    // ── Scanning ──────────────────────────────────────────────────────────────

    fn start_scan(&mut self, folders: Vec<PathBuf>) {
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.state.scanning = true;
        std::thread::Builder::new()
            .name("scanner".into())
            .spawn(move || {
                for folder in folders {
                    scanner::scan(&folder, tx.clone());
                }
            })
            .expect("failed to spawn scanner thread");
    }

    fn start_tagger(&mut self) {
        if self.state.tagging { return; }
        let paths: Vec<PathBuf> = self.state.tracks.iter().map(|t| t.path.clone()).collect();
        if paths.is_empty() { return; }
        let (tx, rx) = mpsc::channel();
        self.tagger_rx          = Some(rx);
        self.state.tagging      = true;
        self.state.tagging_status = "Starting…".into();
        std::thread::Builder::new()
            .name("tagger".into())
            .spawn(move || tagger::tag_tracks(paths, tx))
            .ok();
    }

    fn process_tagger_events(&mut self) {
        let Some(rx) = &self.tagger_rx else { return };
        loop {
            match rx.try_recv() {
                Ok(TaggerEvent::Progress(msg)) => {
                    self.state.tagging_status = msg;
                }
                Ok(TaggerEvent::TrackUpdated { path, title, artist, album }) => {
                    if let Some(track) = self.state.tracks.iter_mut().find(|t| t.path == path) {
                        track.title  = title;
                        track.artist = artist;
                        track.album  = album;
                    }
                    self.state.rebuild_filter();
                }
                Ok(TaggerEvent::Done) => {
                    self.state.tagging        = false;
                    self.state.tagging_status = String::new();
                    self.tagger_rx            = None;
                    break;
                }
                Err(TryRecvError::Empty)        => break,
                Err(TryRecvError::Disconnected) => {
                    self.state.tagging = false;
                    self.tagger_rx     = None;
                    break;
                }
            }
        }
    }

    fn open_folder_dialog(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.folder_dialog_rx = Some(rx);
        std::thread::Builder::new()
            .name("folder-dialog".into())
            .spawn(move || {
                #[cfg(not(target_os = "android"))]
                let result = rfd::FileDialog::new().pick_folder();
                #[cfg(target_os = "android")]
                let result: Option<PathBuf> = None;
                tx.send(result).ok();
            })
            .expect("failed to spawn dialog thread");
    }

    // ── Per-frame processors ──────────────────────────────────────────────────

    fn process_audio_events(&mut self) {
        loop {
            match self.audio_rx.try_recv() {
                Ok(Event::Position { pos, duration }) => {
                    if !self.state.seeking {
                        self.state.position = pos;
                        self.state.duration = duration;
                    }
                }
                Ok(Event::TrackEnded) => {
                    if self.state.repeat == Repeat::One {
                        if let Some(idx) = self.state.current {
                            if let Some(track) = self.state.tracks.get(idx) {
                                self.audio_tx.send(Command::Load {
                                    path:     track.path.clone(),
                                    duration: track.duration,
                                }).ok();
                                self.state.position = std::time::Duration::ZERO;
                            }
                        }
                    } else if let Some(next) = self.state.next_index() {
                        if let Some(track) = self.state.tracks.get(next) {
                            self.audio_tx.send(Command::Load {
                                path:     track.path.clone(),
                                duration: track.duration,
                            }).ok();
                            self.state.current  = Some(next);
                            self.state.position = std::time::Duration::ZERO;
                        }
                    } else {
                        self.state.playback = Playback::Stopped;
                    }
                }
                Ok(Event::Error(e)) => eprintln!("[audio] {e}"),
                Err(TryRecvError::Empty)        => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    fn process_scan_results(&mut self) {
        let Some(rx) = &self.scan_rx else { return };
        let mut dirty = false;
        loop {
            match rx.try_recv() {
                Ok(track) => {
                    if self.state.tracks.iter().any(|t| t.path == track.path) { continue; }
                    let mut t = track;
                    t.id = self.next_track_id;
                    self.next_track_id += 1;
                    self.state.tracks.push(t);
                    dirty = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.state.scanning = false;
                    self.scan_rx = None;
                    // Start tagger once scan completes
                    self.start_tagger();
                    break;
                }
            }
        }
        if dirty { self.state.rebuild_filter(); }
    }

    fn process_folder_dialog(&mut self) {
        let Some(rx) = &self.folder_dialog_rx else { return };
        match rx.try_recv() {
            Ok(Some(path)) => {
                self.folder_dialog_rx = None;
                self.db.add_folder(&path).ok();
                if !self.state.folders.contains(&path) {
                    self.state.folders.push(path.clone());
                }
                self.start_scan(vec![path]);
            }
            Ok(None) => { self.folder_dialog_rx = None; }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => { self.folder_dialog_rx = None; }
        }
    }

    fn process_folder_removal(&mut self) {
        let Some(folder) = self.state.pending_remove_folder.take() else { return };
        self.db.remove_folder(&folder).ok();

        let folder_str = folder.to_string_lossy().to_string();
        let prefix     = format!("{}{}", folder_str, std::path::MAIN_SEPARATOR);

        // Save current track path so we can restore the index after retain
        let current_path = self.state.current
            .and_then(|i| self.state.tracks.get(i))
            .map(|t| t.path.clone());

        self.state.tracks.retain(|t| {
            let p = t.path.to_string_lossy();
            p != folder_str.as_str() && !p.starts_with(prefix.as_str())
        });

        // Restore current index (None if that track was in the removed folder)
        self.state.current = current_path
            .and_then(|cp| self.state.tracks.iter().position(|t| t.path == cp));

        self.state.rebuild_filter();
        self.state.folders.retain(|f| f != &folder);
    }

    fn process_playlist_creation(&mut self) {
        let Some(name) = self.state.pending_playlist.take() else { return };
        if let Ok(id) = self.db.create_playlist(&name) {
            self.state.playlists.push(crate::library::Playlist { id, name });
        }
    }

    fn process_pending_rename(&mut self) {
        let Some((id, name)) = self.state.pending_rename.take() else { return };
        self.db.rename_playlist(id, &name).ok();
        if let Some(pl) = self.state.playlists.iter_mut().find(|p| p.id == id) {
            pl.name = name;
        }
    }

    fn process_pending_delete(&mut self) {
        let Some(id) = self.state.pending_delete_playlist.take() else { return };
        self.db.delete_playlist(id).ok();
        self.state.playlists.retain(|p| p.id != id);
        if self.state.active_playlist == Some(id) {
            self.state.active_playlist = None;
            self.state.playlist_tracks.clear();
            self.state.view = crate::state::View::Library;
            self.loaded_playlist_id = None;
        }
    }

    fn process_action(&mut self, action: Action) {
        match action {
            Action::Play(idx) => {
                if let Some(track) = self.state.tracks.get(idx) {
                    self.audio_tx.send(Command::Load {
                        path:     track.path.clone(),
                        duration: track.duration,
                    }).ok();
                    self.state.current  = Some(idx);
                    self.state.playback = Playback::Playing;
                    self.state.position = std::time::Duration::ZERO;
                }
            }
            Action::AddToPlaylist { track_id, playlist_id } => {
                if let Some(track) = self.state.tracks.iter().find(|t| t.id == track_id) {
                    let path = track.path.clone();
                    self.db.add_track_to_playlist(playlist_id, &path).ok();
                    if self.state.active_playlist == Some(playlist_id) {
                        self.reload_playlist_tracks();
                    }
                }
            }
            Action::RemoveFromPlaylist { track_id } => {
                if let Some(pid) = self.state.active_playlist {
                    if let Some(track) = self.state.playlist_tracks.iter().find(|t| t.id == track_id) {
                        let path = track.path.clone();
                        self.db.remove_track_from_playlist(pid, &path).ok();
                    }
                    self.reload_playlist_tracks();
                }
            }
            Action::MovePlaylistTrack { from_pos, to_pos } => {
                if let Some(pid) = self.state.active_playlist {
                    self.db.move_track_in_playlist(pid, from_pos, to_pos).ok();
                    self.reload_playlist_tracks();
                }
            }
        }
    }

    fn reload_playlist_tracks(&mut self) {
        if let Some(pid) = self.state.active_playlist {
            let paths = self.db.playlist_track_paths(pid).unwrap_or_default();
            // Resolve paths against the current in-memory track list
            self.state.playlist_tracks = paths.iter()
                .filter_map(|p| self.state.tracks.iter().find(|t| &t.path == p).cloned())
                .collect();
        }
        self.loaded_playlist_id = self.state.active_playlist;
    }

    fn refresh_album_art(&mut self) {
        if self.current_art_idx == self.state.current { return; }
        self.current_art_idx = self.state.current;
        self.album_art       = None;
        self.art_load_rx     = None;
        let Some(idx) = self.state.current else { return };
        let Some(track) = self.state.tracks.get(idx) else { return };
        let path = track.path.clone();
        let (tx, rx) = mpsc::channel();
        self.art_load_rx = Some(rx);
        std::thread::Builder::new()
            .name("art-loader".into())
            .spawn(move || { tx.send(load_art(&path)).ok(); })
            .ok();
    }

    fn poll_album_art(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.art_load_rx else { return };
        match rx.try_recv() {
            Ok(result) => {
                self.art_load_rx = None;
                if let Some((bytes, size)) = result {
                    let img = egui::ColorImage::from_rgba_unmultiplied(size, &bytes);
                    self.album_art = Some(ctx.load_texture(
                        "album_art", img, egui::TextureOptions::LINEAR));
                }
            }
            Err(TryRecvError::Empty)        => {}
            Err(TryRecvError::Disconnected) => { self.art_load_rx = None; }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ui::theme::apply(ctx);

        self.process_audio_events();
        self.process_scan_results();
        self.process_folder_dialog();
        self.process_tagger_events();
        self.process_playlist_creation();
        self.process_pending_rename();
        self.process_pending_delete();
        self.process_folder_removal();
        self.refresh_album_art();
        self.poll_album_art(ctx);

        if self.state.start_tagging {
            self.state.start_tagging = false;
            self.start_tagger();
        }

        if self.state.open_folder_dialog {
            self.state.open_folder_dialog = false;
            self.open_folder_dialog();
        }

        if self.state.view == crate::state::View::Playlist
            && self.state.active_playlist != self.loaded_playlist_id
        {
            self.reload_playlist_tracks();
        }

        let art = self.album_art.as_ref();

        egui::TopBottomPanel::bottom("controls")
            .min_height(80.0)
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                ui::controls::draw(ui, &mut self.state, &self.audio_tx, art);
            });

        egui::SidePanel::left("sidebar")
            .min_width(185.0)
            .max_width(225.0)
            .frame(egui::Frame::none().fill(egui::Color32::from_rgb(14, 14, 14)))
            .show(ctx, |ui| {
                ui::sidebar::draw(ui, &mut self.state);
            });

        if self.state.art_expanded {
            let art_tex    = self.album_art.clone();
            let track_info = self.state.current.and_then(|idx| {
                self.state.tracks.get(idx).map(|t| {
                    (t.title.clone(), t.artist.clone(), t.album.clone())
                })
            });
            let position = self.state.position;
            let duration = self.state.duration;
            let mut close = false;

            egui::SidePanel::right("now_playing")
                .exact_width(260.0)
                .resizable(false)
                .frame(egui::Frame::none()
                    .fill(egui::Color32::from_rgb(14, 14, 14))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)))
                .show(ctx, |ui| {
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("NOW PLAYING")
                            .color(theme::SUBTEXT).size(10.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(16.0);
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(20.0, 20.0), egui::Sense::click());
                            let col = if resp.hovered() { egui::Color32::WHITE } else { theme::SUBTEXT };
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER,
                                "✕", egui::FontId::proportional(13.0), col);
                            if resp.clicked() { close = true; }
                        });
                    });

                    ui.add_space(20.0);

                    let art_sz = 228.0_f32;
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        if let Some(tex) = &art_tex {
                            ui.add(
                                egui::Image::from_texture(egui::load::SizedTexture::new(
                                    tex.id(), tex.size_vec2()))
                                    .fit_to_exact_size(egui::vec2(art_sz, art_sz))
                                    .rounding(egui::Rounding::same(10.0)),
                            );
                        } else {
                            let (resp, painter) = ui.allocate_painter(
                                egui::vec2(art_sz, art_sz), egui::Sense::hover());
                            painter.rect_filled(resp.rect, 10.0, theme::ELEVATED);
                            painter.text(resp.rect.center(), egui::Align2::CENTER_CENTER,
                                "♪", egui::FontId::proportional(56.0), theme::SUBTEXT);
                        }
                    });

                    ui.add_space(20.0);

                    if let Some((title, artist, album)) = &track_info {
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(title)
                                    .color(theme::TEXT).size(14.5).strong());
                                ui.add_space(3.0);
                                ui.label(egui::RichText::new(artist)
                                    .color(theme::SUBTEXT).size(12.5));
                                if !album.is_empty() {
                                    ui.add_space(1.0);
                                    ui.label(egui::RichText::new(album)
                                        .color(theme::SUBTEXT).size(11.0));
                                }
                            });
                        });

                        ui.add_space(16.0);

                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            let dur_s    = duration.as_secs_f32().max(1.0);
                            let progress = (position.as_secs_f32() / dur_s).clamp(0.0, 1.0);
                            let (bar_rect, _) = ui.allocate_exact_size(
                                egui::vec2(art_sz, 3.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_rect, 1.5, theme::ELEVATED);
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    bar_rect.min,
                                    egui::vec2(bar_rect.width() * progress, 3.0)),
                                1.5, theme::ACCENT,
                            );
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            let fmt_time = |d: std::time::Duration| {
                                let s = d.as_secs();
                                format!("{:02}:{:02}", s / 60, s % 60)
                            };
                            ui.label(egui::RichText::new(fmt_time(position))
                                .color(theme::SUBTEXT).size(10.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(16.0);
                                ui.label(egui::RichText::new(fmt_time(duration))
                                    .color(theme::SUBTEXT).size(10.5));
                            });
                        });
                    }
                });

            if close { self.state.art_expanded = false; }
        }

        let action = egui::CentralPanel::default().show(ctx, |ui| {
            if self.state.view == crate::state::View::Settings {
                ui::settings::draw(ui, &mut self.state);
                None
            } else {
                ui::tracklist::draw(ui, &mut self.state, &self.audio_tx)
            }
        }).inner;

        if let Some(a) = action {
            self.process_action(a);
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.audio_tx.send(Command::Quit).ok();
    }
}

fn data_path() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir  = base.join("resonant");
    std::fs::create_dir_all(&dir).ok();
    dir.join("library.db")
}

fn load_art(path: &std::path::Path) -> Option<(Vec<u8>, [usize; 2])> {
    use lofty::prelude::*;
    use lofty::probe::Probe;
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag    = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic    = tag.pictures().first()?;
    let img    = image::load_from_memory(pic.data()).ok()?.into_rgba8();
    let size   = [img.width() as usize, img.height() as usize];
    Some((img.into_raw(), size))
}
