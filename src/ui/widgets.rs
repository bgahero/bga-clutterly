use eframe::egui::{self, Color32, RichText, Sense, Stroke};

use super::theme::{
    self, AQUA, BORDER, CARD_ELEVATED, CYAN, GOLD, MUTED, OK, SAPPHIRE, TEXT,
};

pub fn full_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    theme::card().show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(120.0));
        add_contents(ui);
    });
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(26.0).color(TEXT).strong());
    ui.add_space(2.0);
    ui.label(RichText::new(subtitle).color(MUTED));
    ui.add_space(12.0);
}

pub fn nav_button(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 38.0), Sense::click());
    let fill = if selected {
        Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 48)
    } else if response.hovered() {
        CARD_ELEVATED
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, 10.0, fill);
    if selected {
        ui.painter().rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, 90)),
            egui::StrokeKind::Inside,
        );
        let indicator = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 4.0, rect.top() + 8.0),
            egui::vec2(3.0, rect.height() - 16.0),
        );
        ui.painter().rect_filled(indicator, 2.0, CYAN);
    }
    let text_color = if selected { AQUA } else { TEXT };
    ui.painter().text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.5),
        text_color,
    );
    response.clicked()
}

pub fn metric_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    subtitle: &str,
    fraction: Option<f32>,
    fill: Color32,
) {
    theme::card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(title).color(MUTED).small().strong());
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(22.0).color(TEXT).strong());
        ui.label(RichText::new(subtitle).color(MUTED).small());
        if let Some(fraction) = fraction {
            ui.add_space(8.0);
            theme::progress_bar(ui, fraction, fill);
        }
    });
}

pub fn status_banner(ui: &mut egui::Ui, status: &str, error: bool) {
    let (fill, stroke, color) = if error {
        (
            Color32::from_rgba_unmultiplied(0xF8, 0x71, 0x71, 28),
            Color32::from_rgb(0xF8, 0x71, 0x71),
            Color32::from_rgb(0xFE, 0xCA, 0xCA),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, 22),
            BORDER,
            TEXT,
        )
    };
    let width = ui.available_width();
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width((width - 26.0).max(120.0));
            ui.label(RichText::new(status).color(color));
        });
}

pub fn usage_color(fraction: f32) -> Color32 {
    if fraction >= 0.9 {
        GOLD
    } else if fraction >= 0.75 {
        SAPPHIRE
    } else {
        CYAN
    }
}

pub fn safe_badge(ui: &mut egui::Ui) {
    theme::badge(
        ui,
        "Safe",
        Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 36),
        OK,
    );
}

pub fn admin_badge(ui: &mut egui::Ui) {
    theme::badge(
        ui,
        "Admin Required",
        Color32::from_rgba_unmultiplied(0xFC, 0xD3, 0x4D, 36),
        GOLD,
    );
}

pub fn optional_badge(ui: &mut egui::Ui) {
    theme::badge(
        ui,
        "Optional",
        Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 40),
        SAPPHIRE,
    );
}

