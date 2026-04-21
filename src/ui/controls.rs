use std::sync::mpsc::Sender;
use std::time::Duration;
use egui::{Color32, RichText, TextureHandle, Ui};
use crate::audio::Command;
use crate::state::{AppState, Playback, Repeat};
use super::theme;

pub fn draw(
    ui: &mut Ui,
    state: &mut AppState,
    audio_tx: &Sender<Command>,
    album_art: Option<&TextureHandle>,
) {
    // Top separator line
    let panel_rect = ui.max_rect();
    ui.painter().line_segment(
        [panel_rect.left_top(), panel_rect.right_top()],
        egui::Stroke::new(1.0, theme::BORDER),
    );

    egui::Frame::none()
        .fill(Color32::from_rgb(13, 13, 13))
        .inner_margin(egui::Margin::symmetric(16.0, 0.0))
        .show(ui, |ui| {
            ui.set_min_height(88.0);
            ui.horizontal(|ui| {
                let total  = ui.available_width();
                let side_w = (total * 0.28).clamp(180.0, 300.0);
                let vol_w  = (total * 0.24).clamp(150.0, 260.0);
                let cent_w = (total - side_w - vol_w).max(200.0);

                // ── Left: album art + track info ──────────────────────────────
                ui.allocate_ui_with_layout(
                    egui::vec2(side_w, 88.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        art_thumb(ui, state, album_art);
                        track_info(ui, state);
                    },
                );

                // ── Center: transport + seek (truly centered) ─────────────────
                ui.allocate_ui_with_layout(
                    egui::vec2(cent_w, 88.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.add_space(12.0);
                        transport_row(ui, state, audio_tx);
                        ui.add_space(6.0);
                        seek_row(ui, state, audio_tx);
                    },
                );

                // ── Right: volume + now-playing toggle ────────────────────────
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 88.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        volume_row(ui, state, audio_tx);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(4.0);
                            let col = if state.art_expanded { theme::ACCENT } else { theme::SUBTEXT };
                            if icon_btn(ui, "▣", col, 14.0) {
                                state.art_expanded = !state.art_expanded;
                            }
                        });
                    },
                );
            });
        });
}

fn art_thumb(ui: &mut Ui, state: &mut AppState, album_art: Option<&TextureHandle>) {
    if let Some(tex) = album_art {
        let img_resp = ui.add(
            egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), tex.size_vec2()))
                .fit_to_exact_size(egui::vec2(50.0, 50.0))
                .rounding(egui::Rounding::same(5.0))
                .sense(egui::Sense::click()),
        );
        if img_resp.hovered() {
            // Expand icon overlay in bottom-right corner
            let r = img_resp.rect;
            let box_rect = egui::Rect::from_min_size(r.max - egui::vec2(16.0, 16.0), egui::vec2(14.0, 14.0));
            ui.painter().rect_filled(box_rect, 3.0, Color32::from_black_alpha(170));
            let s = egui::Stroke::new(1.5, Color32::WHITE);
            let ir = box_rect.shrink(3.0);
            ui.painter().line_segment([ir.right_top() + egui::vec2(-4.0, 0.0), ir.right_top()], s);
            ui.painter().line_segment([ir.right_top(), ir.right_top() + egui::vec2(0.0, 4.0)], s);
            ui.painter().line_segment([ir.left_bottom() + egui::vec2(4.0, 0.0), ir.left_bottom()], s);
            ui.painter().line_segment([ir.left_bottom(), ir.left_bottom() + egui::vec2(0.0, -4.0)], s);
        }
        if img_resp.clicked() {
            state.art_expanded = true;
        }
        ui.add_space(12.0);
    } else if state.current.is_some() {
        let (resp, painter) = ui.allocate_painter(egui::vec2(50.0, 50.0), egui::Sense::hover());
        painter.rect_filled(resp.rect, 5.0, theme::ELEVATED);
        painter.text(
            resp.rect.center(),
            egui::Align2::CENTER_CENTER,
            "♪",
            egui::FontId::proportional(20.0),
            theme::SUBTEXT,
        );
        ui.add_space(12.0);
    }
}

fn track_info(ui: &mut Ui, state: &AppState) {
    if let Some(idx) = state.current {
        let track = &state.tracks[idx];
        ui.vertical(|ui| {
            ui.add_space(1.0);
            ui.label(
                RichText::new(&track.title)
                    .color(theme::TEXT)
                    .size(13.5)
                    .strong(),
            );
            ui.label(RichText::new(&track.artist).color(theme::SUBTEXT).size(12.0));
        });
    }
}

fn transport_row(ui: &mut Ui, state: &mut AppState, audio_tx: &Sender<Command>) {
    ui.horizontal(|ui| {
        let shuf_col = if state.shuffle { theme::ACCENT } else { theme::SUBTEXT };
        if icon_btn(ui, "⇄", shuf_col, 13.5) {
            state.shuffle = !state.shuffle;
        }

        ui.add_space(6.0);

        if icon_btn(ui, "⏮", theme::TEXT, 15.0) {
            if let Some(prev) = state.prev_index() {
                cmd_play(state, audio_tx, prev);
            }
        }

        ui.add_space(4.0);

        if play_pause_btn(ui, state.playback == Playback::Playing) {
            match state.playback {
                Playback::Playing => {
                    audio_tx.send(Command::Pause).ok();
                    state.playback = Playback::Paused;
                }
                Playback::Paused => {
                    audio_tx.send(Command::Resume).ok();
                    state.playback = Playback::Playing;
                }
                Playback::Stopped => {}
            }
        }

        ui.add_space(4.0);

        if icon_btn(ui, "⏭", theme::TEXT, 15.0) {
            if let Some(next) = state.next_index() {
                cmd_play(state, audio_tx, next);
            }
        }

        ui.add_space(6.0);

        let (rep_sym, rep_col) = match state.repeat {
            Repeat::None => ("↻", theme::SUBTEXT),
            Repeat::All  => ("↻", theme::ACCENT),
            Repeat::One  => ("⟳", theme::ACCENT),
        };
        if icon_btn(ui, rep_sym, rep_col, 13.5) {
            state.repeat = match state.repeat {
                Repeat::None => Repeat::All,
                Repeat::All  => Repeat::One,
                Repeat::One  => Repeat::None,
            };
        }
    });
}

fn seek_row(ui: &mut Ui, state: &mut AppState, audio_tx: &Sender<Command>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(fmt(state.position)).color(theme::SUBTEXT).size(10.5));
        ui.add_space(4.0);

        let slider_w = (ui.available_width() - 52.0).max(60.0);
        let dur_s    = state.duration.as_secs_f32().max(1.0);
        let mut seek = state.position.as_secs_f32();
        let resp = ui.add_sized(
            [slider_w, 16.0],
            egui::Slider::new(&mut seek, 0.0..=dur_s)
                .show_value(false)
                .trailing_fill(true),
        );
        if resp.dragged() {
            state.seeking  = true;
            state.position = Duration::from_secs_f32(seek);
        }
        if resp.drag_stopped() {
            state.seeking = false;
            audio_tx.send(Command::Seek(Duration::from_secs_f32(seek))).ok();
        }

        ui.add_space(4.0);
        ui.label(RichText::new(fmt(state.duration)).color(theme::SUBTEXT).size(10.5));
    });
}

fn volume_row(ui: &mut Ui, state: &mut AppState, audio_tx: &Sender<Command>) {
    ui.horizontal(|ui| {
        let icon = if state.volume < 0.01 { "🔇" } else if state.volume < 0.5 { "🔉" } else { "🔊" };
        ui.label(RichText::new(icon).size(14.0).color(theme::SUBTEXT));
        ui.add_space(4.0);
        let mut vol = state.volume;
        if ui
            .add(
                egui::Slider::new(&mut vol, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(true),
            )
            .changed()
        {
            state.volume = vol;
            audio_tx.send(Command::Volume(vol)).ok();
        }
    });
}

// ── Custom widgets ────────────────────────────────────────────────────────────

fn play_pause_btn(ui: &mut Ui, playing: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            Color32::from_rgb(238, 100, 82)
        } else {
            theme::ACCENT
        };
        ui.painter().circle_filled(rect.center(), 21.0, fill);
        let sym = if playing { "⏸" } else { "▶" };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            sym,
            egui::FontId::proportional(16.0),
            Color32::WHITE,
        );
    }
    resp.clicked()
}

fn icon_btn(ui: &mut Ui, sym: &str, color: Color32, size: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().circle_filled(rect.center(), 13.0, theme::ELEVATED);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            sym,
            egui::FontId::proportional(size),
            color,
        );
    }
    resp.clicked()
}

fn cmd_play(state: &mut AppState, audio_tx: &Sender<Command>, idx: usize) {
    let track = &state.tracks[idx];
    audio_tx
        .send(Command::Load { path: track.path.clone(), duration: track.duration })
        .ok();
    state.current  = Some(idx);
    state.playback = Playback::Playing;
    state.position = Duration::ZERO;
}

fn fmt(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}
