//! Modern Minimalist Design System for Waffle (Linear / Raycast / Granola / Zed inspired).
//!
//! - Loads crisp native Windows 11 typography (`Segoe UI` + `Segoe UI Semibold` + `Cascadia Mono`)
//! - Dual curated themes: **Warm Paper & Glass (Light)** and **Obsidian Glass (Dark)**
//! - Lucide-style crisp vector stroke icons painted directly via `egui::Painter`
//! - Custom iOS/macOS pill toggle switches, segmented pill controls, animated dual-channel
//!   waveform bars, speaker avatar bubbles, and frosted glass cards.

use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2,
    Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub dark: bool,
    // Translucent frosted surfaces (let Windows 11 Acrylic/Mica shine through!)
    pub glass_popover: Color32,
    pub glass_popover_border: Color32,
    pub glass_specular: Color32,
    pub sidebar_bg: Color32,
    pub canvas_bg: Color32,
    pub surface: Color32,
    pub surface_subtle: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,

    // Typography hierarchy
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Waffle Signature Accents
    pub amber: Color32,
    pub amber_soft: Color32,
    pub matcha: Color32,
    pub matcha_soft: Color32,
    pub berry: Color32,
    pub berry_soft: Color32,
    pub indigo: Color32,
    pub indigo_soft: Color32,
}

impl ThemePalette {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::obsidian_glass()
        } else {
            Self::warm_paper()
        }
    }

    pub fn warm_paper() -> Self {
        Self {
            dark: false,
            glass_popover: Color32::from_rgba_unmultiplied(252, 250, 246, 205),
            glass_popover_border: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
            glass_specular: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
            sidebar_bg: Color32::from_rgba_unmultiplied(245, 242, 236, 236),
            canvas_bg: Color32::from_rgba_unmultiplied(252, 251, 248, 246),
            surface: Color32::from_rgb(255, 255, 255),
            surface_subtle: Color32::from_rgb(247, 244, 238),
            surface_hover: Color32::from_rgb(239, 235, 227),
            border: Color32::from_rgb(233, 227, 218),
            border_strong: Color32::from_rgb(214, 206, 194),
            text_primary: Color32::from_rgb(24, 22, 20),
            text_secondary: Color32::from_rgb(108, 102, 95),
            text_muted: Color32::from_rgb(156, 149, 140),
            amber: Color32::from_rgb(217, 119, 6),
            amber_soft: Color32::from_rgb(254, 243, 199),
            matcha: Color32::from_rgb(13, 148, 136),
            matcha_soft: Color32::from_rgb(204, 251, 241),
            berry: Color32::from_rgb(225, 29, 72),
            berry_soft: Color32::from_rgb(255, 228, 230),
            indigo: Color32::from_rgb(79, 70, 229),
            indigo_soft: Color32::from_rgb(224, 231, 255),
        }
    }

    pub fn obsidian_glass() -> Self {
        Self {
            dark: true,
            glass_popover: Color32::from_rgba_unmultiplied(22, 22, 27, 192),
            glass_popover_border: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
            glass_specular: Color32::from_rgba_unmultiplied(255, 255, 255, 58),
            sidebar_bg: Color32::from_rgba_unmultiplied(20, 20, 24, 225),
            canvas_bg: Color32::from_rgba_unmultiplied(24, 24, 29, 240),
            surface: Color32::from_rgb(32, 32, 39),
            surface_subtle: Color32::from_rgb(28, 28, 34),
            surface_hover: Color32::from_rgb(42, 42, 51),
            border: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            border_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            text_primary: Color32::from_rgb(244, 244, 247),
            text_secondary: Color32::from_rgb(164, 164, 176),
            text_muted: Color32::from_rgb(112, 112, 126),
            amber: Color32::from_rgb(245, 158, 11),
            amber_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 34),
            matcha: Color32::from_rgb(45, 212, 191),
            matcha_soft: Color32::from_rgba_unmultiplied(20, 184, 166, 34),
            berry: Color32::from_rgb(251, 113, 133),
            berry_soft: Color32::from_rgba_unmultiplied(225, 29, 72, 38),
            indigo: Color32::from_rgb(129, 140, 248),
            indigo_soft: Color32::from_rgba_unmultiplied(99, 102, 241, 36),
        }
    }

    pub fn speaker_colors(&self, speaker_id: &str) -> (Color32, Color32) {
        if speaker_id == "you" {
            return (self.matcha_soft, self.matcha);
        }
        let palette = [
            (self.amber_soft, self.amber),
            (self.indigo_soft, self.indigo),
            (self.berry_soft, self.berry),
            (
                if self.dark {
                    Color32::from_rgba_unmultiplied(192, 132, 252, 34)
                } else {
                    Color32::from_rgb(243, 232, 255)
                },
                if self.dark {
                    Color32::from_rgb(192, 132, 252)
                } else {
                    Color32::from_rgb(126, 34, 206)
                },
            ),
        ];
        let hash: usize = speaker_id
            .bytes()
            .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
        palette[hash % palette.len()]
    }
}

/// Install native Windows 11 system fonts (`Segoe UI` + `Cascadia Mono`) for modern crisp typography.
pub fn install_modern_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    for path in proportional_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("modern_sans".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "modern_sans".to_owned());
            }
            break;
        }
    }

    let mono_candidates = [
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("modern_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "modern_mono".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Apply refined modern spacing, soft corners, subtle strokes, and theme colors globally.
pub fn apply_modern_style(ctx: &egui::Context, p: &ThemePalette) {
    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(36.0, 28.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.combo_height = 240.0;

    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.window_fill = Color32::TRANSPARENT;
    v.panel_fill = Color32::TRANSPARENT;
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.surface_subtle;
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.dark { 110 } else { 32 }),
    };

    v.widgets.noninteractive.bg_fill = p.surface_subtle;
    v.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = p.surface_subtle;
    v.widgets.inactive.weak_bg_fill = p.surface_subtle;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = p.surface_hover;
    v.widgets.hovered.weak_bg_fill = p.surface_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = p.amber_soft;
    v.widgets.active.weak_bg_fill = p.amber_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.amber);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    v.selection.bg_fill = p.amber_soft;
    v.selection.stroke = Stroke::new(1.2_f32, p.amber);
    v.hyperlink_color = p.matcha;

    style.visuals = v;
    ctx.set_style(style);
}

// ============================================================================
// Lucide-Style Vector Icon Set (Crisp 1.5px Geometric Paths)
// ============================================================================

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Calendar,
    Document,
    Sparkles,
    Brain,
    Plug,
    Sliders,
    Chart,
    Mic,
    Speaker,
    Sun,
    Moon,
    Popout,
    Expand,
    Minus,
    Close,
    Plus,
    Folder,
    Upload,
    Copy,
    Search,
}

pub fn paint_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_icon_in_rect(ui.painter(), rect, icon, color);
    resp
}

pub fn draw_icon_in_rect(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.min.x + x * s, rect.min.y + y * s);
    let st = Stroke::new((1.55 * s).max(1.1), color);

    match icon {
        Icon::Calendar => {
            p.rect_stroke(
                Rect::from_min_max(pt(2.0, 3.5), pt(14.0, 14.0)),
                CornerRadius::same(2),
                st,
                StrokeKind::Middle,
            );
            p.line_segment([pt(2.0, 6.8), pt(14.0, 6.8)], st);
            p.line_segment([pt(5.2, 2.0), pt(5.2, 4.5)], st);
            p.line_segment([pt(10.8, 2.0), pt(10.8, 4.5)], st);
        }
        Icon::Document => {
            p.rect_stroke(
                Rect::from_min_max(pt(3.0, 2.0), pt(13.0, 14.0)),
                CornerRadius::same(2),
                st,
                StrokeKind::Middle,
            );
            p.line_segment([pt(5.3, 5.5), pt(10.7, 5.5)], st);
            p.line_segment([pt(5.3, 8.2), pt(10.7, 8.2)], st);
            p.line_segment([pt(5.3, 10.9), pt(8.8, 10.9)], st);
        }
        Icon::Sparkles => {
            // 4-point modern AI star
            let star = vec![
                pt(8.0, 1.8),
                pt(9.6, 6.4),
                pt(14.2, 8.0),
                pt(9.6, 9.6),
                pt(8.0, 14.2),
                pt(6.4, 9.6),
                pt(1.8, 8.0),
                pt(6.4, 6.4),
                pt(8.0, 1.8),
            ];
            p.add(egui::Shape::line(star, st));
        }
        Icon::Brain => {
            p.circle_stroke(pt(5.8, 6.0), 2.8 * s, st);
            p.circle_stroke(pt(10.2, 6.0), 2.8 * s, st);
            p.circle_stroke(pt(6.2, 10.0), 2.6 * s, st);
            p.circle_stroke(pt(9.8, 10.0), 2.6 * s, st);
            p.line_segment([pt(8.0, 3.5), pt(8.0, 12.5)], st);
        }
        Icon::Plug => {
            p.rect_stroke(
                Rect::from_min_max(pt(4.5, 6.0), pt(11.5, 11.2)),
                CornerRadius::same(3),
                st,
                StrokeKind::Middle,
            );
            p.line_segment([pt(6.2, 2.2), pt(6.2, 6.0)], st);
            p.line_segment([pt(9.8, 2.2), pt(9.8, 6.0)], st);
            p.line_segment([pt(8.0, 11.2), pt(8.0, 14.2)], st);
        }
        Icon::Sliders => {
            for (y, cx) in [(4.0, 6.0), (8.0, 10.5), (12.0, 5.5)] {
                p.line_segment([pt(2.0, y), pt(14.0, y)], st);
                p.circle_filled(pt(cx, y), 1.9 * s, color);
            }
        }
        Icon::Chart => {
            p.line_segment([pt(3.5, 13.5), pt(3.5, 8.5)], Stroke::new(2.2 * s, color));
            p.line_segment([pt(8.0, 13.5), pt(8.0, 3.5)], Stroke::new(2.2 * s, color));
            p.line_segment([pt(12.5, 13.5), pt(12.5, 6.2)], Stroke::new(2.2 * s, color));
        }
        Icon::Mic => {
            p.rect_stroke(
                Rect::from_min_max(pt(5.8, 2.0), pt(10.2, 9.2)),
                CornerRadius::same(4),
                st,
                StrokeKind::Middle,
            );
            p.line_segment([pt(4.0, 8.0), pt(4.0, 9.5)], st);
            p.line_segment([pt(12.0, 8.0), pt(12.0, 9.5)], st);
            p.line_segment([pt(4.0, 9.5), pt(8.0, 11.6)], st);
            p.line_segment([pt(12.0, 9.5), pt(8.0, 11.6)], st);
            p.line_segment([pt(8.0, 11.6), pt(8.0, 14.2)], st);
        }
        Icon::Speaker => {
            let pts = vec![
                pt(2.5, 6.0),
                pt(5.5, 6.0),
                pt(9.2, 3.0),
                pt(9.2, 13.0),
                pt(5.5, 10.0),
                pt(2.5, 10.0),
                pt(2.5, 6.0),
            ];
            p.add(egui::Shape::line(pts, st));
            p.line_segment([pt(11.6, 5.8), pt(12.6, 8.0)], st);
            p.line_segment([pt(12.6, 8.0), pt(11.6, 10.2)], st);
        }
        Icon::Sun => {
            p.circle_stroke(pt(8.0, 8.0), 3.0 * s, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                p.line_segment(
                    [
                        pt(8.0 + 4.8 * a.cos(), 8.0 + 4.8 * a.sin()),
                        pt(8.0 + 6.4 * a.cos(), 8.0 + 6.4 * a.sin()),
                    ],
                    st,
                );
            }
        }
        Icon::Moon => {
            p.circle_stroke(pt(8.0, 8.0), 4.8 * s, st);
            p.circle_filled(pt(10.0, 6.5), 3.0 * s, color);
        }
        Icon::Popout => {
            p.rect_stroke(
                Rect::from_min_max(pt(2.2, 2.5), pt(13.8, 13.5)),
                CornerRadius::same(2),
                st,
                StrokeKind::Middle,
            );
            p.rect_filled(
                Rect::from_min_max(pt(7.2, 7.6), pt(12.2, 11.8)),
                CornerRadius::same(2),
                color,
            );
        }
        Icon::Expand => {
            p.line_segment([pt(9.2, 2.8), pt(13.2, 2.8)], st);
            p.line_segment([pt(13.2, 2.8), pt(13.2, 6.8)], st);
            p.line_segment([pt(13.2, 2.8), pt(7.8, 8.2)], st);
            p.line_segment([pt(6.8, 13.2), pt(2.8, 13.2)], st);
            p.line_segment([pt(2.8, 13.2), pt(2.8, 9.2)], st);
        }
        Icon::Minus => {
            p.line_segment([pt(3.5, 8.0), pt(12.5, 8.0)], st);
        }
        Icon::Close => {
            p.line_segment([pt(4.0, 4.0), pt(12.0, 12.0)], st);
            p.line_segment([pt(12.0, 4.0), pt(4.0, 12.0)], st);
        }
        Icon::Plus => {
            p.line_segment([pt(8.0, 3.2), pt(8.0, 12.8)], st);
            p.line_segment([pt(3.2, 8.0), pt(12.8, 8.0)], st);
        }
        Icon::Folder => {
            let pts = vec![
                pt(2.0, 4.0),
                pt(6.2, 4.0),
                pt(7.6, 5.6),
                pt(14.0, 5.6),
                pt(14.0, 12.8),
                pt(2.0, 12.8),
                pt(2.0, 4.0),
            ];
            p.add(egui::Shape::line(pts, st));
        }
        Icon::Upload => {
            p.line_segment([pt(8.0, 11.2), pt(8.0, 3.2)], st);
            p.line_segment([pt(4.8, 6.2), pt(8.0, 3.0)], st);
            p.line_segment([pt(11.2, 6.2), pt(8.0, 3.0)], st);
            p.line_segment([pt(3.0, 13.2), pt(13.0, 13.2)], st);
        }
        Icon::Copy => {
            p.rect_stroke(
                Rect::from_min_max(pt(5.5, 5.2), pt(13.2, 13.2)),
                CornerRadius::same(2),
                st,
                StrokeKind::Middle,
            );
            p.line_segment([pt(3.0, 10.5), pt(3.0, 3.0)], st);
            p.line_segment([pt(3.0, 3.0), pt(10.5, 3.0)], st);
        }
        Icon::Search => {
            p.circle_stroke(pt(7.0, 7.0), 4.0 * s, st);
            p.line_segment([pt(10.0, 10.0), pt(13.5, 13.5)], st);
        }
    }
}

// ============================================================================
// Modern Custom Widgets (No Legacy egui Chrome)
// ============================================================================

/// Smooth iOS/macOS-style pill toggle switch (replaces ugly square checkboxes).
pub fn pill_toggle(ui: &mut Ui, on: &mut bool, label: &str, p: &ThemePalette) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let desired_size = Vec2::new(34.0, 19.0);
        let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
            changed = true;
        }
        let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
        let track_bg = if *on { p.matcha } else { p.border_strong };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), track_bg);
        let knob_x = egui::lerp((rect.min.x + 9.5)..=(rect.max.x - 9.5), how_on);
        ui.painter()
            .circle_filled(Pos2::new(knob_x, rect.center().y), 7.2, Color32::WHITE);

        let lbl = ui.add(
            egui::Label::new(RichText::new(label).size(12.5).color(p.text_primary))
                .sense(Sense::click()),
        );
        if lbl.clicked() {
            *on = !*on;
            changed = true;
        }
    });
    changed
}

/// Clean icon-only ghost button (for custom window chrome, toolbar actions, popover controls).
pub fn ghost_icon_button(
    ui: &mut Ui,
    icon: Icon,
    tooltip: &str,
    size: f32,
    p: &ThemePalette,
    danger_hover: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        let bg = if danger_hover {
            p.berry_soft
        } else {
            p.surface_hover
        };
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    let fg = if resp.hovered() && danger_hover {
        p.berry
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.54));
    draw_icon_in_rect(ui.painter(), icon_rect, icon, fg);
    resp.on_hover_text(tooltip)
}

/// Sleek sidebar navigation item with crisp vector icon + optional pill count badge.
pub fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    badge: Option<String>,
    selected: bool,
    p: &ThemePalette,
) -> Response {
    let desired = Vec2::new(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.surface);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.surface_hover);
    }

    let fg = if selected {
        p.text_primary
    } else {
        p.text_secondary
    };
    let icon_col = if selected { p.amber } else { p.text_secondary };

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.min.x + 17.0, rect.center().y),
        Vec2::splat(14.5),
    );
    draw_icon_in_rect(ui.painter(), icon_rect, icon, icon_col);

    ui.painter().text(
        Pos2::new(rect.min.x + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        fg,
    );

    if let Some(b) = badge {
        let b_rect = Rect::from_min_max(
            Pos2::new(rect.max.x - 30.0, rect.center().y - 8.5),
            Pos2::new(rect.max.x - 8.0, rect.center().y + 8.5),
        );
        ui.painter()
            .rect_filled(b_rect, CornerRadius::same(8), p.amber_soft);
        ui.painter().text(
            b_rect.center(),
            Align2::CENTER_CENTER,
            b,
            FontId::proportional(10.0),
            p.amber,
        );
    }

    resp
}

/// Modern pill segmented tab control (like Linear / Raycast / Apple settings).
pub fn segmented_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    items: &[(T, &str)],
    p: &ThemePalette,
) {
    egui::Frame::NONE
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for &(val, label) in items {
                    let active = *current == val;
                    let btn = egui::Button::new(
                        RichText::new(label)
                            .size(12.5)
                            .strong()
                            .color(if active { p.text_primary } else { p.text_secondary }),
                    )
                    .fill(if active { p.surface } else { Color32::TRANSPARENT })
                    .stroke(if active {
                        Stroke::new(1.0_f32, p.border)
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() {
                        *current = val;
                    }
                }
            });
        });
}

/// Clean elevated card container.
pub fn card_frame(p: &ThemePalette, padding: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(padding))
}

/// Circular speaker monogram avatar (replaces boxy tags with a refined Linear/Granola look).
pub fn speaker_avatar(ui: &mut Ui, name: &str, bg: Color32, fg: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), size * 0.5, bg);
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let label = if initials.is_empty() { "?" } else { &initials };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size * 0.42),
        fg,
    );
}

/// Live animated dual-channel voice waveform (24 smooth vertical bars for Mic + Speakers!).
pub fn paint_live_waveform(
    ui: &mut Ui,
    mic_history: &VecDeque<f32>,
    sys_history: &VecDeque<f32>,
    recording: bool,
    width: f32,
    height: f32,
    p: &ThemePalette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();

    let bars = 24usize;
    let gap = 3.0_f32;
    let bar_w = ((width - gap * (bars as f32 - 1.0)) / bars as f32).max(2.0);
    let mid_y = rect.center().y;

    for i in 0..bars {
        let mic_v = mic_history.get(i).copied().unwrap_or(0.0);
        let sys_v = sys_history.get(i).copied().unwrap_or(0.0);
        let dominant_sys = sys_v > mic_v * 1.15;
        let energy = mic_v.max(sys_v);

        let norm = if recording {
            (energy * 7.5).clamp(0.08, 1.0)
        } else {
            0.09
        };
        let half_h = (norm * (height * 0.46)).max(1.8);
        let x0 = rect.min.x + i as f32 * (bar_w + gap);
        let bar_rect = Rect::from_min_max(
            Pos2::new(x0, mid_y - half_h),
            Pos2::new(x0 + bar_w, mid_y + half_h),
        );

        let col = if !recording || energy < 0.01 {
            p.border_strong
        } else if dominant_sys {
            p.amber
        } else {
            p.matcha
        };

        painter.rect_filled(bar_rect, CornerRadius::same(3), col);
    }
}
