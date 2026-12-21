#![allow(dead_code)]
//! Waffle — Open-Source Brand Identity & Pure-Rust Antialiased Bézier RGBA Icon Generator.
//!
//! Renders the exact single-path "Bouncy Wave W" logo (Sunset Apricot `#FF8C61`) with 4x4
//! supersampled antialiasing for crisp Windows taskbar & system tray icons (zero image-crate bloat).

pub const APP_NAME: &str = "Waffle";
pub const APP_TAGLINE: &str = "Capture the waffle. Keep the good bits.";

/// Generate a crisp 64x64 RGBA icon of Waffle's single-path Bouncy Wave W mark.
pub fn build_waffle_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];

    // Exact cubic Bézier segments of our single-path Bouncy Wave W (120x120 viewBox, rotated -6 deg)
    let segments: &[((f32, f32), (f32, f32), (f32, f32), (f32, f32))] = &[
        ((19.0, 45.0), (8.0, 49.0), (8.0, 73.0), (19.0, 88.0)),
        ((19.0, 88.0), (29.0, 101.0), (45.0, 104.0), (55.0, 95.0)),
        ((55.0, 95.0), (57.0, 93.0), (58.6, 90.0), (59.6, 87.2)),
        ((59.6, 87.2), (59.8, 78.0), (58.5, 67.0), (54.8, 57.5)),
        ((54.8, 57.5), (54.4, 56.5), (55.2, 56.2), (55.7, 57.2)),
        ((55.7, 57.2), (59.9, 66.2), (61.5, 76.8), (61.4, 86.2)),
        ((61.4, 86.2), (64.5, 95.8), (74.0, 102.0), (86.0, 98.5)),
        ((86.0, 98.5), (101.0, 94.0), (110.0, 74.0), (111.0, 50.0)),
        ((111.0, 50.0), (112.0, 30.0), (102.0, 17.0), (89.0, 19.0)),
        ((89.0, 19.0), (78.0, 21.0), (73.2, 33.0), (72.6, 46.8)),
        ((72.6, 46.8), (72.5, 57.5), (74.2, 68.5), (78.8, 75.5)),
        ((78.8, 75.5), (79.3, 76.2), (78.5, 76.8), (77.9, 76.0)),
        ((77.9, 76.0), (72.6, 69.2), (70.6, 58.2), (70.7, 46.8)),
        ((70.7, 46.8), (70.1, 30.0), (61.5, 17.0), (49.5, 19.0)),
        ((49.5, 19.0), (38.0, 21.0), (34.4, 36.5), (35.4, 51.5)),
        ((35.4, 51.5), (36.4, 63.0), (35.8, 72.5), (32.8, 78.2)),
        ((32.8, 78.2), (32.3, 79.0), (31.6, 78.5), (32.0, 77.6)),
        ((32.0, 77.6), (34.5, 71.8), (34.8, 62.5), (33.6, 51.8)),
        ((33.6, 51.8), (30.2, 44.5), (24.5, 43.0), (19.0, 45.0)),
    ];

    let angle = -6.0_f32.to_radians();
    let (sin_a, cos_a) = angle.sin_cos();
    let rot = |x: f32, y: f32| -> (f32, f32) {
        let dx = x - 60.0;
        let dy = y - 60.0;
        (60.0 + dx * cos_a - dy * sin_a, 60.0 + dx * sin_a + dy * cos_a)
    };

    let mut poly: Vec<(f32, f32)> = Vec::with_capacity(segments.len() * 14);
    for &(p0, p1, p2, p3) in segments {
        let steps = 14usize;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            let x = u * u * u * p0.0
                + 3.0 * u * u * t * p1.0
                + 3.0 * u * t * t * p2.0
                + t * t * t * p3.0;
            let y = u * u * u * p0.1
                + 3.0 * u * u * t * p1.1
                + 3.0 * u * t * t * p2.1
                + t * t * t * p3.1;
            poly.push(rot(x, y));
        }
    }

    // Sunset Apricot primary fill (#FF8C61 -> subtle warm depth to #EC6B42)
    let scale = 120.0 / size as f32;
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) * 0.25) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) * 0.25) * scale;
                    if point_in_poly(x, y, &poly) {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let alpha = ((hits as f32 / 16.0) * 255.0).round() as u8;
                let t = (py as f32 / size as f32).clamp(0.0, 1.0);
                let r = (255.0 * (1.0 - t) + 235.0 * t).round() as u8;
                let g = (146.0 * (1.0 - t) + 108.0 * t).round() as u8;
                let b = (104.0 * (1.0 - t) + 66.0 * t).round() as u8;
                let idx = (py * size + px) * 4;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = alpha;
            }
        }
    }

    (rgba, size as u32, size as u32)
}

fn point_in_poly(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn build_tao_window_icon() -> Option<tao::window::Icon> {
    let (rgba, w, h) = build_waffle_icon_rgba();
    tao::window::Icon::from_rgba(rgba, w, h).ok()
}
