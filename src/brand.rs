#![allow(dead_code)]
//! Waffle — Open-Source Brand Identity, Custom Color Palette & Vector Logo Renderer.
//!
//! Tagline: "Capture the waffle. Keep the good bits."
//! Aesthetic: Warm, clean, minimalist, playful — distinct from GNOME Adwaita and Granola.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

pub const APP_NAME: &str = "Waffle";
pub const APP_TAGLINE: &str = "Capture the waffle. Keep the good bits.";

// Custom Waffle Color Palette
pub const BG_CANVAS: Color32 = Color32::from_rgb(252, 251, 247); // Warm Oat Milk #FCFBF7
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(244, 239, 230); // Toasted Cream #F4EFE6
pub const BG_CARD: Color32 = Color32::from_rgb(255, 255, 255); // Pure Paper White
pub const BG_SUBTLE: Color32 = Color32::from_rgb(249, 245, 237); // Soft Butter #F9F5ED
pub const BORDER_WARM: Color32 = Color32::from_rgb(231, 223, 210); // Crisp Biscuit #E7DFD2

pub const INK_PRIMARY: Color32 = Color32::from_rgb(28, 25, 23); // Espresso #1C1917
pub const INK_SECONDARY: Color32 = Color32::from_rgb(120, 113, 108); // Muted Cocoa #78716C
pub const INK_MUTED: Color32 = Color32::from_rgb(161, 153, 144); // Light Cocoa

pub const ACCENT_AMBER: Color32 = Color32::from_rgb(217, 119, 6); // Maple Syrup #D97706
pub const ACCENT_AMBER_LIGHT: Color32 = Color32::from_rgb(254, 243, 199); // Butter Glow #FEF3C7
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(245, 158, 11); // Toasted Waffle #F59E0B
pub const ACCENT_BROWN: Color32 = Color32::from_rgb(146, 64, 14); // Waffle Crust #92400E

pub const ACCENT_BERRY: Color32 = Color32::from_rgb(225, 29, 72); // Berry Jam #E11D48
pub const ACCENT_BERRY_LIGHT: Color32 = Color32::from_rgb(255, 228, 230); // Soft Berry #FFE4E6

pub const ACCENT_MATCHA: Color32 = Color32::from_rgb(15, 118, 110); // Matcha Teal #0F766E
pub const ACCENT_MATCHA_LIGHT: Color32 = Color32::from_rgb(204, 251, 241); // Mint Foam #CCFBF1

pub const ACCENT_BLUEBERRY: Color32 = Color32::from_rgb(67, 56, 202); // Blueberry #4338CA
pub const ACCENT_BLUEBERRY_LIGHT: Color32 = Color32::from_rgb(224, 231, 255); // Soft Indigo

/// Calendar block color sets: (background, left-stripe / border, text)
pub fn calendar_block_palette(seed: &str) -> (Color32, Color32, Color32) {
    let palettes = [
        (ACCENT_AMBER_LIGHT, ACCENT_AMBER, Color32::from_rgb(120, 53, 15)),
        (ACCENT_MATCHA_LIGHT, ACCENT_MATCHA, Color32::from_rgb(17, 94, 89)),
        (ACCENT_BLUEBERRY_LIGHT, ACCENT_BLUEBERRY, Color32::from_rgb(49, 46, 129)),
        (ACCENT_BERRY_LIGHT, ACCENT_BERRY, Color32::from_rgb(136, 19, 55)),
    ];
    let hash: usize = seed.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    palettes[hash % palettes.len()]
}

pub fn apply_waffle_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_CANVAS;
    visuals.widgets.noninteractive.bg_fill = BG_SUBTLE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK_PRIMARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(242, 236, 226);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(235, 227, 214);
    visuals.widgets.active.bg_fill = ACCENT_AMBER_LIGHT;
    visuals.selection.bg_fill = ACCENT_AMBER_LIGHT;
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT_AMBER);
    visuals.hyperlink_color = ACCENT_MATCHA;
    ctx.set_visuals(visuals);
}

/// Draw the playful geometric Waffle mascot logo directly with egui's vector painter.
pub fn paint_waffle_logo(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let s = size / 128.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.min.x + x * s, rect.min.y + y * s);

    // Headphone cups (Matcha Teal)
    p.rect_filled(
        Rect::from_min_max(pt(11.0, 52.0), pt(26.0, 84.0)),
        CornerRadius::same((6.0 * s).max(2.0) as u8),
        ACCENT_MATCHA,
    );
    p.rect_filled(
        Rect::from_min_max(pt(102.0, 52.0), pt(117.0, 84.0)),
        CornerRadius::same((6.0 * s).max(2.0) as u8),
        ACCENT_MATCHA,
    );

    // Headphone top arc (approximated with smooth polyline)
    let mut arc_pts = Vec::with_capacity(13);
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let angle = std::f32::consts::PI * (1.0 - t);
        let x = 64.0 + 44.0 * angle.cos();
        let y = 58.0 - 38.0 * angle.sin();
        arc_pts.push(pt(x, y));
    }
    p.add(egui::Shape::line(
        arc_pts,
        Stroke::new((7.5 * s).max(1.5), ACCENT_MATCHA),
    ));

    // Waffle body
    let body_rect = Rect::from_min_max(pt(25.0, 34.0), pt(103.0, 112.0));
    let r = (16.0 * s).max(4.0) as u8;
    p.rect_filled(body_rect, CornerRadius::same(r), ACCENT_GOLD);
    p.rect_stroke(
        body_rect,
        CornerRadius::same(r),
        Stroke::new((3.2 * s).max(1.0), ACCENT_BROWN),
        egui::StrokeKind::Inside,
    );

    // Subtle 3x3 waffle grid pockets
    let pocket_color = Color32::from_rgba_unmultiplied(180, 83, 9, 64);
    for gx in [36.0, 57.0, 78.0] {
        for gy in [45.0, 66.0, 87.0] {
            p.rect_filled(
                Rect::from_min_max(pt(gx, gy), pt(gx + 14.0, gy + 14.0)),
                CornerRadius::same((3.0 * s).max(1.0) as u8),
                pocket_color,
            );
        }
    }

    // Goofy mismatched minimalist cartoon eyes!
    let eye_stroke = Stroke::new((2.4 * s).max(1.0), INK_PRIMARY);
    // Left eye (normal)
    p.circle(pt(51.0, 64.0), 10.0 * s, Color32::WHITE, eye_stroke);
    p.circle_filled(pt(53.5, 63.0), 4.2 * s, INK_PRIMARY);
    p.circle_filled(pt(55.0, 61.5), 1.5 * s, Color32::WHITE);
    // Right eye (extra wide & goofy)
    p.circle(pt(77.0, 62.0), 12.2 * s, Color32::WHITE, eye_stroke);
    p.circle_filled(pt(75.0, 61.0), 4.8 * s, INK_PRIMARY);
    p.circle_filled(pt(76.8, 59.4), 1.7 * s, Color32::WHITE);

    // Playful crooked grin
    let mouth_pts = vec![
        pt(52.0, 85.0),
        pt(60.0, 90.0),
        pt(69.0, 89.0),
        pt(77.0, 83.0),
    ];
    p.add(egui::Shape::line(
        mouth_pts,
        Stroke::new((3.0 * s).max(1.0), INK_PRIMARY),
    ));

    // Tiny boom mic + Berry Jam tip
    let mic_pts = vec![pt(108.0, 78.0), pt(102.0, 92.0), pt(84.0, 95.0)];
    p.add(egui::Shape::line(
        mic_pts,
        Stroke::new((3.8 * s).max(1.0), ACCENT_MATCHA),
    ));
    p.circle(
        pt(81.0, 95.0),
        5.8 * s,
        ACCENT_BERRY,
        Stroke::new((1.8 * s).max(0.8), INK_PRIMARY),
    );

    response
}

/// Generate a crisp 64x64 RGBA window/taskbar icon for the Waffle mascot (zero external PNG decoding needed).
pub fn build_window_icon() -> egui::IconData {
    let w = 64usize;
    let h = 64usize;
    let mut rgba = vec![0u8; w * h * 4];

    let set_px = |buf: &mut [u8], x: i32, y: i32, c: Color32| {
        if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
            let idx = ((y as usize) * w + (x as usize)) * 4;
            buf[idx] = c.r();
            buf[idx + 1] = c.g();
            buf[idx + 2] = c.b();
            buf[idx + 3] = c.a();
        }
    };

    let fill_circle = |buf: &mut [u8], cx: f32, cy: f32, r: f32, c: Color32| {
        let r2 = r * r;
        for y in ((cy - r).floor() as i32)..=((cy + r).ceil() as i32) {
            for x in ((cx - r).floor() as i32)..=((cx + r).ceil() as i32) {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if dx * dx + dy * dy <= r2 {
                    set_px(buf, x, y, c);
                }
            }
        }
    };

    let fill_rounded_rect = |buf: &mut [u8], x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, c: Color32| {
        for y in (y0.floor() as i32)..=(y1.ceil() as i32) {
            for x in (x0.floor() as i32)..=(x1.ceil() as i32) {
                let fx = x as f32;
                let fy = y as f32;
                let cx = fx.clamp(x0 + rad, x1 - rad);
                let cy = fy.clamp(y0 + rad, y1 - rad);
                if (fx - cx).powi(2) + (fy - cy).powi(2) <= rad * rad {
                    set_px(buf, x, y, c);
                }
            }
        }
    };

    // Headphone band
    for i in 0..=180 {
        let ang = std::f32::consts::PI * (i as f32 / 180.0);
        let x = 32.0 + 22.0 * ang.cos();
        let y = 29.0 - 19.0 * ang.sin();
        fill_circle(&mut rgba, x, y, 2.5, ACCENT_MATCHA);
    }
    // Ear cups
    fill_rounded_rect(&mut rgba, 6.0, 26.0, 13.0, 42.0, 3.0, ACCENT_MATCHA);
    fill_rounded_rect(&mut rgba, 51.0, 26.0, 58.0, 42.0, 3.0, ACCENT_MATCHA);

    // Waffle crust & golden body
    fill_rounded_rect(&mut rgba, 12.0, 16.0, 52.0, 56.0, 9.0, ACCENT_BROWN);
    fill_rounded_rect(&mut rgba, 14.0, 18.0, 50.0, 54.0, 7.5, ACCENT_GOLD);

    // Goofy eyes
    fill_circle(&mut rgba, 25.5, 32.0, 5.5, INK_PRIMARY);
    fill_circle(&mut rgba, 25.5, 32.0, 4.4, Color32::WHITE);
    fill_circle(&mut rgba, 26.8, 31.5, 2.0, INK_PRIMARY);

    fill_circle(&mut rgba, 38.5, 31.0, 6.6, INK_PRIMARY);
    fill_circle(&mut rgba, 38.5, 31.0, 5.4, Color32::WHITE);
    fill_circle(&mut rgba, 37.5, 30.5, 2.3, INK_PRIMARY);

    // Berry jam mic tip
    fill_circle(&mut rgba, 41.0, 47.5, 3.4, ACCENT_BERRY);

    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}
