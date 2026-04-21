use egui::{Color32, RichText, Ui};
use crate::state::AppState;
use super::theme;

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    ui.add_space(24.0);

    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.label(RichText::new("Settings").size(20.0).color(theme::TEXT).strong());
    });

    ui.add_space(20.0);

    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.label(RichText::new("MUSIC FOLDERS").size(10.0).color(theme::SUBTEXT));
    });

    ui.add_space(8.0);

    if state.folders.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new("No folders added yet.").size(13.0).color(theme::SUBTEXT));
        });
    } else {
        let folders = state.folders.clone();
        for folder in &folders {
            let folder_str = folder.to_string_lossy().to_string();

            let resp = ui.horizontal(|ui| {
                ui.add_space(24.0);

                // Folder path — takes all remaining space except for the button
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(24.0);

                    let forget_btn = ui.add(
                        egui::Button::new(
                            RichText::new("Forget")
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(160, 50, 38))
                        .rounding(4.0)
                        .min_size(egui::vec2(60.0, 24.0)),
                    );

                    ui.add_space(8.0);

                    // Truncate long paths with ellipsis on the left side
                    let available = ui.available_width();
                    let display = if folder_str.len() > 60 {
                        format!("…{}", &folder_str[folder_str.len().saturating_sub(57)..])
                    } else {
                        folder_str.clone()
                    };
                    ui.add_space(available - ui.fonts(|f| {
                        f.layout_no_wrap(display.clone(), egui::FontId::proportional(12.5), theme::TEXT).size().x
                    }).min(available));
                    ui.label(RichText::new(display).size(12.5).color(theme::TEXT));

                    forget_btn
                })
                .inner
            });

            if resp.inner.clicked() {
                state.pending_remove_folder = Some(folder.clone());
            }

            ui.add_space(4.0);
        }
    }

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.label(
            RichText::new("Forgetting a folder removes it and its tracks from the library.")
                .size(11.0)
                .color(theme::SUBTEXT),
        );
    });
}
