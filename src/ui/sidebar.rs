use egui::{Color32, RichText, Ui};
use crate::state::{AppState, View};
use super::theme;

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    ui.add_space(20.0);

    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
        // ── Logo ──────────────────────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            let logo_sz = 26.0;
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(logo_sz, logo_sz),
                egui::Sense::hover(),
            );
            paint_vinyl(ui.painter(), rect);
            ui.add_space(9.0);
            ui.label(
                RichText::new("Resonant")
                    .size(15.0)
                    .color(theme::TEXT)
                    .strong(),
            );
        });

        ui.add_space(28.0);

        nav_item(ui, state, View::Library, "Library");
        nav_item(ui, state, View::Queue, "Queue");
        nav_item(ui, state, View::Settings, "Settings");

        ui.add_space(20.0);

        // ── Playlists label ───────────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.label(
                RichText::new("PLAYLISTS")
                    .size(10.0)
                    .color(theme::SUBTEXT),
            );
        });
        ui.add_space(6.0);

        let playlists = state.playlists.clone();
        for pl in &playlists {
            let selected =
                state.view == View::Playlist && state.active_playlist == Some(pl.id);

            // Inline rename input
            if state.renaming_playlist == Some(pl.id) {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut state.rename_buffer)
                            .desired_width(124.0)
                            .hint_text("Playlist name"),
                    );
                    input.request_focus();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let esc   = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let confirmed = enter
                        || ui.button(RichText::new("✓").size(11.0)).clicked();
                    if confirmed {
                        let name = state.rename_buffer.trim().to_string();
                        if !name.is_empty() {
                            state.pending_rename = Some((pl.id, name));
                        }
                        state.renaming_playlist = None;
                        state.rename_buffer.clear();
                    }
                    if esc || ui.button(RichText::new("✕").size(11.0)).clicked() {
                        state.renaming_playlist = None;
                        state.rename_buffer.clear();
                    }
                });
                ui.add_space(2.0);
                continue;
            }

            let item_color = if selected { theme::TEXT } else { theme::SUBTEXT };
            let available = ui.available_width();
            let row_min = ui.cursor().min;

            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(available, 28.0),
                egui::Sense::click(),
            );

            if resp.hovered() || selected {
                let bg = if selected {
                    Color32::from_rgba_unmultiplied(220, 80, 64, 18)
                } else {
                    theme::HOVER
                };
                ui.painter().rect_filled(rect, 4.0, bg);
            }

            if selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(row_min.x, row_min.y + 4.0),
                        egui::vec2(3.0, 20.0),
                    ),
                    1.5,
                    theme::ACCENT,
                );
            }

            ui.painter().text(
                egui::pos2(row_min.x + 22.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &pl.name,
                egui::FontId::proportional(13.0),
                item_color,
            );

            if resp.clicked() {
                state.view = View::Playlist;
                state.active_playlist = Some(pl.id);
            }

            let pl_id = pl.id;
            let pl_name = pl.name.clone();
            resp.context_menu(|ui| {
                if ui.button("✏  Rename").clicked() {
                    state.renaming_playlist = Some(pl_id);
                    state.rename_buffer = pl_name.clone();
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button(
                        RichText::new("🗑  Delete")
                            .color(Color32::from_rgb(220, 80, 64)),
                    )
                    .clicked()
                {
                    state.pending_delete_playlist = Some(pl_id);
                    ui.close_menu();
                }
            });

            ui.add_space(1.0);
        }

        ui.add_space(8.0);

        // ── New playlist ──────────────────────────────────────────────────────
        if state.creating_playlist {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                let input = ui.add(
                    egui::TextEdit::singleline(&mut state.new_playlist_name)
                        .desired_width(120.0)
                        .hint_text("Playlist name"),
                );
                input.request_focus();
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let esc   = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if enter || ui.button(RichText::new("✓").size(11.0)).clicked() {
                    let name = state.new_playlist_name.trim().to_string();
                    if !name.is_empty() {
                        state.pending_playlist = Some(name);
                    }
                    state.new_playlist_name.clear();
                    state.creating_playlist = false;
                }
                if esc || ui.button(RichText::new("✕").size(11.0)).clicked() {
                    state.new_playlist_name.clear();
                    state.creating_playlist = false;
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new("+ New Playlist")
                                .color(theme::SUBTEXT)
                                .size(12.0),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    state.creating_playlist = true;
                }
            });
        }

        // ── Spacer pushes footer to bottom ────────────────────────────────────
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(12.0);

            if !state.tracks.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(format!("{} tracks", state.tracks.len()))
                            .color(theme::SUBTEXT)
                            .size(11.0),
                    );
                });
                ui.add_space(4.0);
            }

            if state.scanning {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.spinner();
                    ui.add_space(6.0);
                    ui.label(RichText::new("Scanning…").color(theme::SUBTEXT).size(12.0));
                });
                ui.add_space(4.0);
            }

            if state.tagging {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.spinner();
                    ui.add_space(6.0);
                    let status = if state.tagging_status.is_empty() {
                        "Tagging…".to_string()
                    } else {
                        let s = &state.tagging_status;
                        if s.len() > 22 { format!("{}…", &s[..20]) } else { s.clone() }
                    };
                    ui.label(RichText::new(status).color(theme::SUBTEXT).size(11.0));
                });
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                ui.add_space(16.0);
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new("+ Add Folder")
                                .color(theme::SUBTEXT)
                                .size(12.5),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    state.open_folder_dialog = true;
                }
            });

            ui.add_space(4.0);

            // ── Re-tag Library button ─────────────────────────────────────────
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                let label = if state.tagging {
                    RichText::new("↻ Re-tag Library")
                        .color(theme::SUBTEXT.linear_multiply(0.4))
                        .size(12.0)
                } else {
                    RichText::new("↻ Re-tag Library")
                        .color(theme::SUBTEXT)
                        .size(12.0)
                };
                let resp = ui
                    .add(egui::Label::new(label).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() && !state.tagging {
                    state.start_tagging = true;
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.painter().line_segment(
                    [
                        ui.cursor().min,
                        egui::pos2(ui.max_rect().right() - 16.0, ui.cursor().min.y),
                    ],
                    egui::Stroke::new(1.0, theme::BORDER),
                );
            });
        });
    });
}

fn nav_item(ui: &mut Ui, state: &mut AppState, view: View, label: &str) {
    let selected   = state.view == view;
    let available  = ui.available_width();
    let row_min    = ui.cursor().min;

    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(available, 32.0),
        egui::Sense::click(),
    );

    if resp.hovered() || selected {
        let bg = if selected {
            Color32::from_rgba_unmultiplied(220, 80, 64, 18)
        } else {
            theme::HOVER
        };
        ui.painter().rect_filled(rect, 4.0, bg);
    }

    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(row_min.x, row_min.y + 5.0),
                egui::vec2(3.0, 22.0),
            ),
            1.5,
            theme::ACCENT,
        );
    }

    let color = if selected { theme::TEXT } else { theme::SUBTEXT };
    ui.painter().text(
        egui::pos2(row_min.x + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.5),
        color,
    );

    if resp.clicked() {
        state.view = view;
    }

    ui.add_space(2.0);
}

fn paint_vinyl(painter: &egui::Painter, rect: egui::Rect) {
    let center = rect.center();
    let r = rect.height() / 2.0;

    painter.rect_filled(rect, egui::Rounding::same(r * 0.22), theme::ACCENT);

    painter.circle_stroke(
        center,
        r * 0.72,
        egui::Stroke::new(r * 0.065, Color32::WHITE),
    );
    painter.circle_stroke(
        center,
        r * 0.30,
        egui::Stroke::new(r * 0.05, Color32::WHITE),
    );
    painter.circle_filled(center, r * 0.10, Color32::WHITE);

    // Needle
    let needle_top = egui::pos2(center.x, rect.top() + r * 0.10);
    let needle_bot = egui::pos2(center.x, center.y - r * 0.24);
    let mid_y = (needle_top.y + needle_bot.y) / 2.0;
    painter.rect_filled(
        egui::Rect::from_center_size(
            egui::pos2(center.x, mid_y),
            egui::vec2(r * 0.065, needle_bot.y - needle_top.y),
        ),
        egui::Rounding::same(r * 0.04),
        Color32::WHITE,
    );
}
