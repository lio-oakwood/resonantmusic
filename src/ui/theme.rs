use egui::{Color32, Context, Rounding, Stroke, Visuals};

pub const BG:       Color32 = Color32::from_rgb(10,  10,  10);
pub const SURFACE:  Color32 = Color32::from_rgb(17,  17,  17);
pub const ELEVATED: Color32 = Color32::from_rgb(28,  28,  28);
pub const ACCENT:   Color32 = Color32::from_rgb(220, 80,  64);
pub const TEXT:     Color32 = Color32::from_rgb(235, 235, 235);
pub const SUBTEXT:  Color32 = Color32::from_rgb(128, 128, 128);
pub const HOVER:    Color32 = Color32::from_rgb(22,  22,  22);
pub const BORDER:   Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);

pub fn apply(ctx: &Context) {
    let mut v = Visuals::dark();

    v.panel_fill         = BG;
    v.window_fill        = SURFACE;
    v.extreme_bg_color   = Color32::from_rgb(6, 6, 6);
    v.faint_bg_color     = ELEVATED;
    v.window_rounding    = Rounding::same(8.0);
    v.window_shadow      = egui::Shadow::NONE;
    v.window_stroke      = Stroke::new(1.0, BORDER);

    v.widgets.noninteractive.bg_fill         = SURFACE;
    v.widgets.noninteractive.fg_stroke.color = SUBTEXT;
    v.widgets.noninteractive.bg_stroke       = Stroke::new(1.0, BORDER);

    v.widgets.inactive.bg_fill               = ELEVATED;
    v.widgets.inactive.fg_stroke.color       = TEXT;
    v.widgets.inactive.bg_stroke             = Stroke::NONE;

    v.widgets.hovered.bg_fill                = Color32::from_rgb(38, 38, 38);
    v.widgets.hovered.fg_stroke.color        = TEXT;
    v.widgets.hovered.bg_stroke              = Stroke::NONE;

    v.widgets.active.bg_fill                 = ACCENT;
    v.widgets.active.fg_stroke.color         = Color32::WHITE;
    v.widgets.active.bg_stroke               = Stroke::NONE;

    v.selection.bg_fill      = Color32::from_rgba_unmultiplied(220, 80, 64, 45);
    v.selection.stroke.color = ACCENT;

    ctx.set_visuals(v);
}
