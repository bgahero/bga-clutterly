use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Shadow, Stroke, Style,
    TextStyle, Visuals,
};

/// Deep cool slate canvas sampled against the BGA-Clutterly mark.
pub const CANVAS: Color32 = Color32::from_rgb(0x16, 0x1D, 0x26);
pub const CARD: Color32 = Color32::from_rgb(0x1E, 0x28, 0x36);
pub const CARD_ELEVATED: Color32 = Color32::from_rgb(0x25, 0x32, 0x43);
pub const BORDER: Color32 = Color32::from_rgb(0x3B, 0x4F, 0x66);
pub const COBALT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub const SAPPHIRE: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const CYAN: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
pub const SKY: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const AQUA: Color32 = Color32::from_rgb(0x67, 0xE8, 0xF9);
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const GOLD: Color32 = Color32::from_rgb(0xFC, 0xD3, 0x4D);
pub const OK: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x12, 0x18, 0x21);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = CANVAS;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.extreme_bg_color = Color32::from_rgb(0x10, 0x16, 0x1E);
    visuals.faint_bg_color = CARD_ELEVATED;
    visuals.text_edit_bg_color = Some(Color32::from_rgb(0x14, 0x1C, 0x26));
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = SKY;
    visuals.warn_fg_color = GOLD;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 90);
    visuals.selection.stroke = Stroke::new(1.0, CYAN);
    visuals.button_frame = true;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.slider_trailing_fill = true;
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.weak_bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = CARD_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = CARD_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x2C, 0x3E, 0x55);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2C, 0x3E, 0x55);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, SKY);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, AQUA);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = COBALT;
    visuals.widgets.active.weak_bg_fill = COBALT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, TEXT);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.widgets.open.bg_fill = CARD_ELEVATED;
    visuals.widgets.open.weak_bg_fill = CARD_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, CYAN);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style: &mut Style| {
        style.spacing.item_spacing = egui::vec2(12.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.indent = 18.0;
        style.spacing.interact_size = egui::vec2(44.0, 32.0);
        style.spacing.icon_width = 18.0;
        style.spacing.icon_width_inner = 10.0;
        style.spacing.icon_spacing = 8.0;
        style.spacing.combo_width = 180.0;
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.spacing.scroll.bar_width = 8.0;
        style.animation_time = 0.12;
        style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Button, FontId::new(14.5, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
    });
}

pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14.0)
        .inner_margin(Margin::same(16))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(50),
        })
}

pub fn elevated_card() -> Frame {
    Frame::new()
        .fill(CARD_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12.0)
        .inner_margin(Margin::same(14))
}

pub fn sidebar_frame() -> Frame {
    Frame::new()
        .fill(SIDEBAR)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(14, 16))
}

pub fn topbar_frame() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(16, 12))
}

pub fn badge(ui: &mut egui::Ui, label: &str, fill: Color32, text: Color32) {
    Frame::new()
        .fill(fill)
        .corner_radius(999.0)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(text).small().strong());
        });
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(TEXT).strong())
            .fill(COBALT)
            .stroke(Stroke::new(1.0, SAPPHIRE))
            .corner_radius(10.0)
            .min_size(egui::vec2(108.0, 36.0)),
    )
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(TEXT))
            .fill(CARD_ELEVATED)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10.0)
            .min_size(egui::vec2(96.0, 34.0)),
    )
}

pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, fill: Color32) {
    ui.add(
        egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
            .desired_height(8.0)
            .fill(fill)
            .corner_radius(999.0),
    );
}
