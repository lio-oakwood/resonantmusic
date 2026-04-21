mod audio;
mod library;
mod state;
mod ui;
mod app;

pub fn run() -> eframe::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/resonant.png"))
        .unwrap_or_default();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Resonant")
            .with_inner_size([1060.0, 680.0])
            .with_min_inner_size([720.0, 500.0])
            .with_icon(icon),
        ..Default::default()
    };

    eframe::run_native(
        "Resonant",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

#[cfg(target_os = "android")]
mod android {
    #[no_mangle]
    fn android_main(app: winit::platform::android::activity::AndroidApp) {
        let options = eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };
        eframe::run_native(
            "Resonant",
            options,
            Box::new(|cc| Ok(Box::new(super::app::App::new(cc)))),
        )
        .ok();
    }
}
