#![allow(dead_code)]
//! Waffle — Open-Source Brand Identity & Procedural RGBA Icon Generator (zero image-crate bloat).

pub const APP_NAME: &str = "Waffle";
pub const APP_TAGLINE: &str = "Capture the waffle. Keep the good bits.";

/// Generate a crisp 64x64 RGBA icon for the Waffle mascot (used by both Windows taskbar and system tray).
pub fn build_waffle_icon_rgba() -> (Vec<u8>, u32, u32) {
    let w = 64usize;
    let h = 64usize;
    let mut rgba = vec![0u8; w * h * 4];

    let electric = [70u8, 168, 140, 255]; // Eucalyptus Sage contrast (#46A88C)
    let brown = [154u8, 88, 27, 255];     // Caramel Bronze (#9A581B)
    let gold = [224u8, 159, 62, 255];     // Golden Honey (#E09F3E)
    let ink = [24u8, 19, 15, 255];        // Dark Espresso (#18130F)
    let white = [250u8, 245, 238, 255];   // Warm Cream (#FAF5EE)
    let coral = [224u8, 90, 90, 255];     // Spiced Berry (#E05A5A)

    let set_px = |buf: &mut [u8], x: i32, y: i32, c: [u8; 4]| {
        if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
            let idx = ((y as usize) * w + (x as usize)) * 4;
            buf[idx..idx + 4].copy_from_slice(&c);
        }
    };

    let fill_circle = |buf: &mut [u8], cx: f32, cy: f32, r: f32, c: [u8; 4]| {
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

    let fill_rounded_rect =
        |buf: &mut [u8], x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, c: [u8; 4]| {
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

    for i in 0..=180 {
        let ang = std::f32::consts::PI * (i as f32 / 180.0);
        let x = 32.0 + 22.0 * ang.cos();
        let y = 29.0 - 19.0 * ang.sin();
        fill_circle(&mut rgba, x, y, 2.5, electric);
    }
    fill_rounded_rect(&mut rgba, 6.0, 26.0, 13.0, 42.0, 3.0, electric);
    fill_rounded_rect(&mut rgba, 51.0, 26.0, 58.0, 42.0, 3.0, electric);

    fill_rounded_rect(&mut rgba, 12.0, 16.0, 52.0, 56.0, 9.0, brown);
    fill_rounded_rect(&mut rgba, 14.0, 18.0, 50.0, 54.0, 7.5, gold);

    fill_circle(&mut rgba, 25.5, 32.0, 5.5, ink);
    fill_circle(&mut rgba, 25.5, 32.0, 4.4, white);
    fill_circle(&mut rgba, 26.8, 31.5, 2.0, ink);

    fill_circle(&mut rgba, 38.5, 31.0, 6.6, ink);
    fill_circle(&mut rgba, 38.5, 31.0, 5.4, white);
    fill_circle(&mut rgba, 37.5, 30.5, 2.3, ink);

    fill_circle(&mut rgba, 41.0, 47.5, 3.4, coral);

    (rgba, w as u32, h as u32)
}

pub fn build_tao_window_icon() -> Option<tao::window::Icon> {
    let (rgba, w, h) = build_waffle_icon_rgba();
    tao::window::Icon::from_rgba(rgba, w, h).ok()
}
