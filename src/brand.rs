#![allow(dead_code)]
//! Waffle — Open-Source Brand Identity & Pure-Rust HiDPI Supersampled Bézier RGBA Icon Generator.
//!
//! Renders the official single-path "Bouncy Wave W" mark (Sunset Apricot `#FF8C61`) inside a sleek
//! dark espresso squircle app tile with 4x4 supersampled antialiasing at 128x128 for razor-sharp
//! Windows 11 HiDPI Taskbar, Alt-Tab, and System Tray icons.

pub const APP_NAME: &str = "Waffle";
pub const APP_TAGLINE: &str = "Capture the waffle. Keep the good bits.";

/// Generate a crisp HiDPI 128x128 RGBA app icon for Windows Taskbar & System Tray.
pub fn build_waffle_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size = 128usize;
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
    let transform_w = |x: f32, y: f32| -> (f32, f32) {
        let dx = (x - 60.0) * 0.72;
        let dy = (y - 60.0) * 0.72;
        (60.0 + dx * cos_a - dy * sin_a, 60.0 + dx * sin_a + dy * cos_a)
    };

    let mut poly: Vec<(f32, f32)> = Vec::with_capacity(segments.len() * 16);
    for &(p0, p1, p2, p3) in segments {
        let steps = 16usize;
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
            poly.push(transform_w(x, y));
        }
    }

    let scale = 120.0 / size as f32;
    for py in 0..size {
        for px in 0..size {
            let mut r_acc = 0.0_f32;
            let mut g_acc = 0.0_f32;
            let mut b_acc = 0.0_f32;
            let mut a_acc = 0.0_f32;

            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) * 0.25) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) * 0.25) * scale;

                    // Outer rounded squircle app tile (4..116, radius 26)
                    let d_tile = sd_rounded_rect(x - 60.0, y - 60.0, 56.0, 56.0, 26.0);
                    if d_tile <= 0.0 {
                        a_acc += 1.0;
                        if point_in_poly(x, y, &poly) {
                            let t = ((y - 20.0) / 80.0).clamp(0.0, 1.0);
                            r_acc += 255.0 * (1.0 - t) + 235.0 * t;
                            g_acc += 150.0 * (1.0 - t) + 106.0 * t;
                            b_acc += 108.0 * (1.0 - t) + 64.0 * t;
                        } else if d_tile > -2.4 {
                            // Crisp warm subtle edge highlight
                            r_acc += 62.0;
                            g_acc += 48.0;
                            b_acc += 42.0;
                        } else {
                            // Matte warm espresso tile (#1D1715 -> #15110F)
                            let t = (y / 120.0).clamp(0.0, 1.0);
                            r_acc += 31.0 * (1.0 - t) + 20.0 * t;
                            g_acc += 24.0 * (1.0 - t) + 16.0 * t;
                            b_acc += 22.0 * (1.0 - t) + 15.0 * t;
                        }
                    }
                }
            }

            if a_acc > 0.0 {
                let idx = (py * size + px) * 4;
                rgba[idx] = (r_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (g_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (b_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = ((a_acc / 16.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    (rgba, size as u32, size as u32)
}

fn sd_rounded_rect(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - (bx - r);
    let qy = py.abs() - (by - r);
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - r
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
