use std::sync::mpsc::Sender;
use egui::{Color32, RichText, Ui};
use crate::audio::Command; // kept for public function signatures
use crate::state::{AppState, Playback, SortCol, SortDir, View};
use super::{theme, Action};

pub fn draw(ui: &mut Ui, state: &mut AppState, audio_tx: &Sender<Command>) -> Option<Action> {
    ui.add_space(10.0);

    // ── Search bar ────────────────────────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(RichText::new("⌕").size(15.0).color(theme::SUBTEXT));
        ui.add_space(2.0);
        let prev = state.search.clone();
        ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .desired_width(ui.available_width() - 44.0)
                .hint_text("Search tracks, artists, albums…")
                .font(egui::FontId::proportional(13.0)),
        );
        if state.search != prev {
            state.rebuild_filter();
        }
        if !state.search.is_empty() {
            if ui
                .add(
                    egui::Label::new(RichText::new("✕").color(theme::SUBTEXT).size(13.0))
                        .sense(egui::Sense::click()),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                state.search.clear();
                state.rebuild_filter();
                state.playlist_drag_row = None;
            }
        }
    });

    ui.add_space(10.0);

    match state.view {
        View::Library  => draw_library(ui, state, audio_tx),
        View::Queue    => draw_queue(ui, state, audio_tx),
        View::Playlist => draw_playlist(ui, state, audio_tx),
        View::Settings => None,
    }
}

// ── Library ───────────────────────────────────────────────────────────────────

fn draw_library(ui: &mut Ui, state: &mut AppState, _audio_tx: &Sender<Command>) -> Option<Action> {
    column_headers(ui, state, false, true);
    header_separator(ui);

    let mut action: Option<Action> = None;
    let playlists = state.playlists.clone();

    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        for row in 0..state.filtered.len() {
            let idx        = state.filtered[row];
            let is_current = state.current == Some(idx);
            let track_id = state.tracks[idx].id;

            let resp = track_row(ui, &state.tracks[idx], is_current, state.playback, row, false);

            if resp.double_clicked() {
                action = Some(Action::Play(idx));
            }

            resp.context_menu(|ui| {
                if ui.button("▶  Play").clicked() {
                    action = Some(Action::Play(idx));
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button("Add to Playlist  ▸", |ui| {
                    for pl in &playlists {
                        if ui.button(&pl.name).clicked() {
                            action = Some(Action::AddToPlaylist {
                                track_id,
                                playlist_id: pl.id,
                            });
                            ui.close_menu();
                        }
                    }
                    if !playlists.is_empty() { ui.separator(); }
                    if ui.button("＋  New Playlist").clicked() {
                        state.creating_playlist = true;
                        ui.close_menu();
                    }
                });
                ui.separator();
                if ui.button("Play Next").clicked() {
                    action = Some(Action::Play(idx));
                    ui.close_menu();
                }
            });
        }
    });

    action
}

// ── Playlist ──────────────────────────────────────────────────────────────────

fn draw_playlist(
    ui: &mut Ui,
    state: &mut AppState,
    _audio_tx: &Sender<Command>,
) -> Option<Action> {
    let name = state
        .playlists
        .iter()
        .find(|p| Some(p.id) == state.active_playlist)
        .map(|p| p.name.clone())
        .unwrap_or_default();

    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(RichText::new(&name).size(17.0).color(theme::TEXT).strong());
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("{} tracks", state.playlist_tracks.len()))
                .size(12.0)
                .color(theme::SUBTEXT),
        );
    });
    ui.add_space(8.0);

    let search_active = !state.search.is_empty();
    if search_active && state.playlist_drag_row.is_some() {
        state.playlist_drag_row = None;
    }
    if search_active {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(
                RichText::new("Clear search to reorder tracks")
                    .size(11.0)
                    .color(theme::SUBTEXT)
                    .italics(),
            );
        });
        ui.add_space(4.0);
    }

    column_headers(ui, state, true, false);
    header_separator(ui);

    let mut action: Option<Action> = None;
    let search_q = &state.search_lower;

    let visible: Vec<usize> = (0..state.playlist_tracks.len())
        .filter(|&i| {
            let t = &state.playlist_tracks[i];
            state.search.is_empty()
                || t.title.to_lowercase().contains(search_q.as_str())
                || t.artist.to_lowercase().contains(search_q.as_str())
                || t.album.to_lowercase().contains(search_q.as_str())
        })
        .collect();

    let is_dragging       = state.playlist_drag_row.is_some() && !search_active;
    let pointer_pos       = ui.ctx().pointer_hover_pos();
    let pointer_released  = is_dragging && ui.ctx().input(|i| i.pointer.any_released());
    let mut insert_before: Option<usize> = None;

    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        for (vis_row, &track_idx) in visible.iter().enumerate() {
            let row_top_y = ui.cursor().min.y;
            let row_mid_y = row_top_y + 20.0;

            if is_dragging {
                if let Some(pos) = pointer_pos {
                    if pos.y < row_mid_y && insert_before.is_none() {
                        insert_before = Some(vis_row);
                    }
                }
            }

            if is_dragging && insert_before == Some(vis_row) {
                let clip = ui.clip_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(clip.min.x + 8.0, row_top_y),
                        egui::pos2(clip.max.x - 8.0, row_top_y),
                    ],
                    egui::Stroke::new(2.0, theme::ACCENT),
                );
            }

            let (is_current, is_being_dragged, track_id) = {
                let track = &state.playlist_tracks[track_idx];
                let is_current = state.current
                    .and_then(|i| state.tracks.get(i))
                    .map(|t| t.id == track.id)
                    .unwrap_or(false);
                (is_current, state.playlist_drag_row == Some(track_idx), track.id)
            };

            let resp = track_row(ui, &state.playlist_tracks[track_idx], is_current, state.playback, vis_row, !search_active);

            if is_being_dragged {
                ui.painter().rect_filled(
                    resp.rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                );
            }

            if resp.drag_started() && !search_active {
                state.playlist_drag_row = Some(track_idx);
            }

            if resp.double_clicked() {
                if let Some(idx) = state.tracks.iter().position(|t| t.id == track_id) {
                    action = Some(Action::Play(idx));
                }
            }

            resp.context_menu(|ui| {
                if ui.button("▶  Play").clicked() {
                    if let Some(idx) = state.tracks.iter().position(|t| t.id == track_id) {
                        action = Some(Action::Play(idx));
                    }
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Remove from Playlist").clicked() {
                    action = Some(Action::RemoveFromPlaylist { track_id });
                    ui.close_menu();
                }
            });
        }

        if is_dragging && insert_before.is_none() {
            let bottom_y = ui.cursor().min.y;
            if pointer_pos.map(|p| p.y >= bottom_y).unwrap_or(false)
                || insert_before.is_none()
            {
                insert_before = Some(visible.len());
            }
        }

        if is_dragging && insert_before == Some(visible.len()) {
            let bottom_y = ui.cursor().min.y;
            let clip = ui.clip_rect();
            ui.painter().line_segment(
                [
                    egui::pos2(clip.min.x + 8.0, bottom_y),
                    egui::pos2(clip.max.x - 8.0, bottom_y),
                ],
                egui::Stroke::new(2.0, theme::ACCENT),
            );
        }
    });

    if pointer_released {
        if let (Some(from_idx), Some(to_vis)) = (state.playlist_drag_row, insert_before) {
            let n = state.playlist_tracks.len();
            let to_idx = if to_vis >= visible.len() {
                n.saturating_sub(1)
            } else {
                visible[to_vis]
            };
            let to_pos = if to_vis >= visible.len() {
                n.saturating_sub(1)
            } else if to_idx > from_idx {
                to_idx.saturating_sub(1)
            } else {
                to_idx
            };
            if to_pos != from_idx {
                action = Some(Action::MovePlaylistTrack { from_pos: from_idx, to_pos });
            }
        }
        state.playlist_drag_row = None;
    }

    action
}

// ── Queue ─────────────────────────────────────────────────────────────────────

fn draw_queue(ui: &mut Ui, state: &mut AppState, _audio_tx: &Sender<Command>) -> Option<Action> {
    let Some(cur) = state.current else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Nothing playing").color(theme::SUBTEXT).size(14.0));
        });
        return None;
    };

    let pos   = state.filtered.iter().position(|&i| i == cur).unwrap_or(0);
    let start = pos.saturating_add(1);

    if start >= state.filtered.len() {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Queue is empty").color(theme::SUBTEXT).size(14.0));
        });
        return None;
    }

    let search_q = &state.search_lower;
    let visible: Vec<usize> = state.filtered[start..]
        .iter()
        .copied()
        .filter(|&i| {
            let t = &state.tracks[i];
            state.search.is_empty()
                || t.title.to_lowercase().contains(search_q.as_str())
                || t.artist.to_lowercase().contains(search_q.as_str())
                || t.album.to_lowercase().contains(search_q.as_str())
        })
        .collect();

    column_headers(ui, state, false, true);
    header_separator(ui);

    let mut action: Option<Action> = None;
    let playlists = state.playlists.clone();

    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        for (row, &idx) in visible.iter().enumerate() {
            let track    = &state.tracks[idx];
            let track_id = track.id;
            let resp = track_row(ui, track, false, state.playback, row, false);

            if resp.double_clicked() {
                action = Some(Action::Play(idx));
            }

            resp.context_menu(|ui| {
                if ui.button("▶  Play").clicked() {
                    action = Some(Action::Play(idx));
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button("Add to Playlist  ▸", |ui| {
                    for pl in &playlists {
                        if ui.button(&pl.name).clicked() {
                            action = Some(Action::AddToPlaylist {
                                track_id,
                                playlist_id: pl.id,
                            });
                            ui.close_menu();
                        }
                    }
                    if !playlists.is_empty() { ui.separator(); }
                    if ui.button("＋  New Playlist").clicked() {
                        state.creating_playlist = true;
                        ui.close_menu();
                    }
                });
            });
        }
    });

    action
}

// ── Shared helpers ────────────────────────────────────────────────────────────

fn column_headers(ui: &mut Ui, state: &mut AppState, with_drag_col: bool, sortable: bool) {
    let available = ui.available_width();
    let row_min   = ui.cursor().min;
    let sense = if sortable { egui::Sense::click() } else { egui::Sense::hover() };
    let (resp, painter) = ui.allocate_painter(egui::vec2(available, 26.0), sense);

    let col = col_positions(row_min.x, available, with_drag_col);
    let cy  = row_min.y + 13.0;
    let f   = egui::FontId::proportional(11.0);

    if sortable {
        // Handle click — determine which column based on pointer x
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let clicked_col = if pos.x < col.artist {
                    SortCol::Title
                } else if pos.x < col.album {
                    SortCol::Artist
                } else if pos.x < col.dur - 48.0 {
                    SortCol::Album
                } else {
                    SortCol::Duration
                };
                if state.sort_col == clicked_col {
                    state.sort_dir = if state.sort_dir == SortDir::Asc {
                        SortDir::Desc
                    } else {
                        SortDir::Asc
                    };
                } else {
                    state.sort_col = clicked_col;
                    state.sort_dir = SortDir::Asc;
                }
                state.rebuild_filter();
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    let indicator = |c: SortCol| -> &'static str {
        if !sortable || state.sort_col != c { return ""; }
        if state.sort_dir == SortDir::Asc { " ▲" } else { " ▼" }
    };
    let hdr_color = |c: SortCol| -> egui::Color32 {
        if sortable && state.sort_col == c { theme::TEXT } else { theme::SUBTEXT }
    };

    painter.text(egui::pos2(col.title,  cy), egui::Align2::LEFT_CENTER,
        format!("Title{}", indicator(SortCol::Title)),   f.clone(), hdr_color(SortCol::Title));
    painter.text(egui::pos2(col.artist, cy), egui::Align2::LEFT_CENTER,
        format!("Artist{}", indicator(SortCol::Artist)), f.clone(), hdr_color(SortCol::Artist));
    painter.text(egui::pos2(col.album,  cy), egui::Align2::LEFT_CENTER,
        format!("Album{}", indicator(SortCol::Album)),   f.clone(), hdr_color(SortCol::Album));
    painter.text(egui::pos2(col.dur,    cy), egui::Align2::RIGHT_CENTER,
        format!("Time{}", indicator(SortCol::Duration)), f,         hdr_color(SortCol::Duration));
}

fn header_separator(ui: &mut Ui) {
    let available = ui.available_width();
    let y = ui.cursor().min.y;
    ui.painter().line_segment(
        [egui::pos2(0.0, y), egui::pos2(available, y)],
        egui::Stroke::new(1.0, theme::BORDER),
    );
    ui.add_space(1.0);
}

fn track_row(
    ui: &mut Ui,
    track: &crate::library::Track,
    is_current: bool,
    playback: Playback,
    row: usize,
    draggable: bool,
) -> egui::Response {
    let available = ui.available_width();
    let row_min   = ui.cursor().min;
    let sense     = if draggable {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let resp = ui.allocate_rect(
        egui::Rect::from_min_size(row_min, egui::vec2(available, 42.0)),
        sense,
    );

    let bg = if is_current {
        Color32::from_rgba_unmultiplied(220, 80, 64, 20)
    } else if resp.hovered() || resp.context_menu_opened() {
        theme::HOVER
    } else if row % 2 == 0 {
        Color32::from_rgba_unmultiplied(255, 255, 255, 2)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(resp.rect, 0.0, bg);

    let r  = resp.rect;
    let cy = r.center().y;
    let p  = ui.painter();

    // Drag handle
    if draggable {
        p.text(
            egui::pos2(r.left() + 12.0, cy),
            egui::Align2::CENTER_CENTER,
            "⠿",
            egui::FontId::proportional(12.0),
            if resp.hovered() {
                theme::SUBTEXT
            } else {
                Color32::from_rgba_unmultiplied(128, 128, 128, 60)
            },
        );
    }

    // Playing indicator
    if is_current && playback == Playback::Playing {
        p.circle_filled(
            egui::pos2(r.left() + (if draggable { 28.0 } else { 10.0 }), cy),
            3.5,
            theme::ACCENT,
        );
    }

    let col = col_positions(r.left(), available, draggable);

    // Calculate char limits from column widths (~7.5px per char at 13px font)
    let title_chars  = ((col.artist  - col.title  - 16.0) / 7.5) as usize;
    let artist_chars = ((col.album   - col.artist - 16.0) / 7.5) as usize;
    let album_chars  = ((col.dur     - col.album  - 20.0) / 7.5) as usize;

    p.text(
        egui::pos2(col.title, cy),
        egui::Align2::LEFT_CENTER,
        clip(&track.title, title_chars.max(8)),
        egui::FontId::proportional(13.5),
        if is_current { theme::ACCENT } else { theme::TEXT },
    );
    p.text(
        egui::pos2(col.artist, cy),
        egui::Align2::LEFT_CENTER,
        clip(&track.artist, artist_chars.max(6)),
        egui::FontId::proportional(12.5),
        theme::SUBTEXT,
    );
    p.text(
        egui::pos2(col.album, cy),
        egui::Align2::LEFT_CENTER,
        clip(&track.album, album_chars.max(6)),
        egui::FontId::proportional(12.5),
        theme::SUBTEXT,
    );
    p.text(
        egui::pos2(col.dur, cy),
        egui::Align2::RIGHT_CENTER,
        track.fmt_duration(),
        egui::FontId::proportional(12.0),
        theme::SUBTEXT,
    );

    resp
}

// ── Column layout ─────────────────────────────────────────────────────────────

struct ColPos {
    title:  f32,
    artist: f32,
    album:  f32,
    dur:    f32,
}

fn col_positions(left: f32, available: f32, with_drag: bool) -> ColPos {
    let drag_off     = if with_drag { 28.0 } else { 0.0 };
    let ind_off      = if with_drag { 18.0 } else { 14.0 };
    let content_left = left + drag_off + ind_off;
    let content_right = left + available - 8.0;
    let dur_right    = content_right;
    let dur_left     = dur_right - 44.0;
    let usable       = dur_left - content_left - 12.0;

    ColPos {
        title:  content_left,
        artist: content_left + usable * 0.44,
        album:  content_left + usable * 0.70,
        dur:    dur_right,
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let truncated: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", truncated)
    }
}
