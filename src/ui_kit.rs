#![allow(dead_code)]
//! Pure-Rust shadcn/ui + Material UI (MUI) Component Kit & Sunset Apricot Analogous Theme Engine.
//!
//! Zero React, zero Node.js, zero npm.
//! Color Architecture: Each palette uses a fluent 3-4 step analogous orange/apricot base gradient
//! + 2 disciplined contrast accents (Eucalyptus Mint for live/ready, Warm Crimson for recording/errors).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct WafflePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub swatches: [&'static str; 5],

    // Light surfaces
    pub l_canvas: &'static str,
    pub l_sidebar: &'static str,
    pub l_titlebar: &'static str,
    pub l_surface: &'static str,
    pub l_subtle: &'static str,
    pub l_hover: &'static str,
    pub l_border: &'static str,
    pub l_border_strong: &'static str,
    pub l_text: &'static str,
    pub l_text_2: &'static str,
    pub l_text_3: &'static str,

    // Light analogous gradient + 2 contrast colors
    pub l_base_1: &'static str,
    pub l_base_2: &'static str,
    pub l_base_3: &'static str,
    /// Accent dark enough for text and icons on light surfaces.
    pub l_ink: &'static str,
    pub l_base_soft: &'static str,
    pub l_contrast_ok: &'static str,
    pub l_contrast_ok_soft: &'static str,
    pub l_contrast_rec: &'static str,
    pub l_contrast_rec_soft: &'static str,
    pub l_ring: &'static str,

    // Dark surfaces
    pub d_canvas: &'static str,
    pub d_sidebar: &'static str,
    pub d_titlebar: &'static str,
    pub d_surface: &'static str,
    pub d_subtle: &'static str,
    pub d_hover: &'static str,
    pub d_border: &'static str,
    pub d_border_strong: &'static str,
    pub d_text: &'static str,
    pub d_text_2: &'static str,
    pub d_text_3: &'static str,

    // Dark analogous gradient + 2 contrast colors
    pub d_base_1: &'static str,
    pub d_base_2: &'static str,
    pub d_base_3: &'static str,
    pub d_base_soft: &'static str,
    pub d_contrast_ok: &'static str,
    pub d_contrast_ok_soft: &'static str,
    pub d_contrast_rec: &'static str,
    pub d_contrast_rec_soft: &'static str,
    pub d_ring: &'static str,
}

/// Curated harmonious orange-family palettes: analogous base ramp + 2 restrained contrast accents.
pub fn coolors_palettes() -> &'static [WafflePalette] {
    &[
        // 1. SUNSET APRICOT (Default) — Soft Peach -> Apricot -> Burnt Coral + Eucalyptus Mint
        WafflePalette {
            id: "apricot",
            name: "Sunset Apricot",
            subtitle: "Peach · Apricot · Coral + Mint",
            swatches: ["#FFB894", "#FF8C61", "#D95B34", "#5EC6A2", "#FDF7F3"],

            l_canvas: "rgba(253, 247, 243, 0.97)",
            l_sidebar: "rgba(247, 236, 229, 0.90)",
            l_titlebar: "rgba(250, 242, 237, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#F5EAE3",
            l_hover: "#ECDCD2",
            l_border: "rgba(86, 48, 34, 0.10)",
            l_border_strong: "rgba(86, 48, 34, 0.20)",
            l_text: "#211714",
            l_text_2: "#69554E",
            l_text_3: "#78645C",

            l_base_1: "#F47E54",
            l_base_2: "#EB6C42",
            l_base_3: "#CC4E26",
            l_ink: "#B0421C",
            l_base_soft: "rgba(235, 108, 66, 0.12)",
            l_contrast_ok: "#267A62",
            l_contrast_ok_soft: "rgba(38, 122, 98, 0.12)",
            l_contrast_rec: "#D13B3E",
            l_contrast_rec_soft: "rgba(209, 59, 62, 0.11)",
            l_ring: "rgba(235, 108, 66, 0.28)",

            d_canvas: "rgba(20, 16, 15, 0.96)",
            d_sidebar: "rgba(26, 21, 19, 0.92)",
            d_titlebar: "rgba(22, 18, 16, 0.94)",
            d_surface: "rgba(35, 28, 25, 0.95)",
            d_subtle: "rgba(46, 37, 33, 0.84)",
            d_hover: "rgba(60, 48, 43, 0.90)",
            d_border: "rgba(255, 206, 184, 0.095)",
            d_border_strong: "rgba(255, 206, 184, 0.18)",
            d_text: "#FDF6F2",
            d_text_2: "#BFA99F",
            d_text_3: "#A08B81",

            d_base_1: "#FFB28C",
            d_base_2: "#FF8C61",
            d_base_3: "#E3683E",
            d_base_soft: "rgba(255, 140, 97, 0.15)",
            d_contrast_ok: "#65CCA8",
            d_contrast_ok_soft: "rgba(101, 204, 168, 0.15)",
            d_contrast_rec: "#F05D5E",
            d_contrast_rec_soft: "rgba(240, 93, 94, 0.16)",
            d_ring: "rgba(255, 140, 97, 0.34)",
        },
        // 2. PERSIMMON & BLUSH — Reference poster warm burnt orange + soft blush & sage teal
        WafflePalette {
            id: "persimmon",
            name: "Persimmon & Blush",
            subtitle: "Coral · Persimmon · Rust + Sage",
            swatches: ["#FF9B70", "#F26835", "#C94318", "#3FC4A2", "#FAF0EA"],

            l_canvas: "rgba(250, 240, 234, 0.97)",
            l_sidebar: "rgba(244, 230, 222, 0.90)",
            l_titlebar: "rgba(247, 235, 228, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#F2E4DC",
            l_hover: "#E8D5CA",
            l_border: "rgba(92, 42, 24, 0.10)",
            l_border_strong: "rgba(92, 42, 24, 0.20)",
            l_text: "#1D1512",
            l_text_2: "#665048",
            l_text_3: "#766158",

            l_base_1: "#F26835",
            l_base_2: "#E85A26",
            l_base_3: "#C94318",
            l_ink: "#AD3B12",
            l_base_soft: "rgba(232, 90, 38, 0.12)",
            l_contrast_ok: "#1B755E",
            l_contrast_ok_soft: "rgba(30, 127, 102, 0.12)",
            l_contrast_rec: "#C93338",
            l_contrast_rec_soft: "rgba(201, 51, 56, 0.11)",
            l_ring: "rgba(232, 90, 38, 0.28)",

            d_canvas: "rgba(20, 18, 17, 0.96)",
            d_sidebar: "rgba(26, 23, 21, 0.92)",
            d_titlebar: "rgba(22, 20, 18, 0.94)",
            d_surface: "rgba(34, 30, 28, 0.95)",
            d_subtle: "rgba(45, 39, 36, 0.84)",
            d_hover: "rgba(58, 50, 46, 0.90)",
            d_border: "rgba(255, 210, 190, 0.095)",
            d_border_strong: "rgba(255, 210, 190, 0.18)",
            d_text: "#FAF4F0",
            d_text_2: "#BBA89E",
            d_text_3: "#9D8A80",

            d_base_1: "#FF8A59",
            d_base_2: "#F26835",
            d_base_3: "#D44B1D",
            d_base_soft: "rgba(242, 104, 53, 0.16)",
            d_contrast_ok: "#3FC4A2",
            d_contrast_ok_soft: "rgba(63, 196, 162, 0.15)",
            d_contrast_rec: "#F0565B",
            d_contrast_rec_soft: "rgba(240, 86, 91, 0.16)",
            d_ring: "rgba(242, 104, 53, 0.34)",
        },
        // 3. TANGERINE & OBSIDIAN — Crisp neutral obsidian/milk + juicy tangerine orange
        WafflePalette {
            id: "tangerine",
            name: "Tangerine & Obsidian",
            subtitle: "Tangerine · Amber · Obsidian + Mint",
            swatches: ["#FFA963", "#FF7A2F", "#D9530E", "#2DD4BF", "#18181B"],

            l_canvas: "rgba(250, 250, 250, 0.97)",
            l_sidebar: "rgba(244, 244, 245, 0.90)",
            l_titlebar: "rgba(248, 248, 249, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#F4F4F5",
            l_hover: "#E4E4E7",
            l_border: "rgba(24, 24, 27, 0.095)",
            l_border_strong: "rgba(24, 24, 27, 0.18)",
            l_text: "#111113",
            l_text_2: "#52525B",
            l_text_3: "#676770",

            l_base_1: "#FF8B42",
            l_base_2: "#F46A1F",
            l_base_3: "#D4520B",
            l_ink: "#A84308",
            l_base_soft: "rgba(244, 106, 31, 0.12)",
            l_contrast_ok: "#0F766E",
            l_contrast_ok_soft: "rgba(15, 118, 110, 0.12)",
            l_contrast_rec: "#DC2626",
            l_contrast_rec_soft: "rgba(220, 38, 38, 0.11)",
            l_ring: "rgba(244, 106, 31, 0.28)",

            d_canvas: "rgba(16, 16, 18, 0.96)",
            d_sidebar: "rgba(21, 21, 24, 0.92)",
            d_titlebar: "rgba(18, 18, 21, 0.94)",
            d_surface: "rgba(28, 28, 32, 0.95)",
            d_subtle: "rgba(38, 38, 44, 0.84)",
            d_hover: "rgba(50, 50, 58, 0.90)",
            d_border: "rgba(255, 255, 255, 0.085)",
            d_border_strong: "rgba(255, 255, 255, 0.16)",
            d_text: "#FAFAFA",
            d_text_2: "#A1A1AA",
            d_text_3: "#8E8E98",

            d_base_1: "#FFA45B",
            d_base_2: "#FF7A2F",
            d_base_3: "#E05E14",
            d_base_soft: "rgba(255, 122, 47, 0.16)",
            d_contrast_ok: "#2DD4BF",
            d_contrast_ok_soft: "rgba(45, 212, 191, 0.15)",
            d_contrast_rec: "#F87171",
            d_contrast_rec_soft: "rgba(248, 113, 113, 0.16)",
            d_ring: "rgba(255, 122, 47, 0.34)",
        },
    ]
}

/// Generate the cohesive shadcn/ui + MUI CSS custom properties for all Waffle palettes natively in Rust.
pub fn render_theme_tokens_css() -> String {
    let mut css = String::with_capacity(6144);
    css.push_str("/* Generated natively by Rust (src/ui_kit.rs) — Zero React */\n");

    for (idx, p) in coolors_palettes().iter().enumerate() {
        let light_sel = if idx == 0 {
            format!(":root, body.palette-{}", p.id)
        } else {
            format!("body.palette-{}", p.id)
        };
        css.push_str(&format!(
            "{sel} {{\n\
              --bg-canvas: {lc};\n\
              --bg-sidebar: {lsb};\n\
              --bg-titlebar: {ltb};\n\
              --bg-surface: {ls};\n\
              --bg-subtle: {lsub};\n\
              --bg-hover: {lh};\n\
              --border: {lb};\n\
              --border-strong: {lbs};\n\
              --text: {lt};\n\
              --text-2: {lt2};\n\
              --text-3: {lt3};\n\
              --ink-inv: #FFFFFF;\n\
              --primary-ink: {ink};\n\
              --on-primary: {lt};\n\
              --event-bg: color-mix(in srgb, {b2} 16%, #FFFFFF);\n\
              --event-hover: color-mix(in srgb, {b2} 26%, #FFFFFF);\n\
              --event-ics: color-mix(in srgb, {ok} 12%, #FFFFFF);\n\
              --speaker-you: {ok};\n\
              --speaker-1: {ink};\n\
              --speaker-2: #76489B;\n\
              --speaker-3: #2A6490;\n\
              --speaker-4: #6F5B12;\n\
              --speaker-5: #A8326B;\n\
              --speaker-6: #3F6B1F;\n\
              --speaker-7: #4F5B66;\n\
              --base-1: {b1};\n\
              --base-2: {b2};\n\
              --base-3: {b3};\n\
              --primary: {b2};\n\
              --primary-hover: {b3};\n\
              --primary-soft: {bsoft};\n\
              --amber: {b2};\n\
              --amber-soft: {bsoft};\n\
              --indigo: {b3};\n\
              --indigo-soft: {bsoft};\n\
              --matcha: {ok};\n\
              --matcha-soft: {oksoft};\n\
              --berry: {rec};\n\
              --berry-soft: {recsoft};\n\
              --ring: {ring};\n\
            }}\n",
            sel = light_sel,
            lc = p.l_canvas,
            lsb = p.l_sidebar,
            ltb = p.l_titlebar,
            ls = p.l_surface,
            lsub = p.l_subtle,
            lh = p.l_hover,
            lb = p.l_border,
            lbs = p.l_border_strong,
            lt = p.l_text,
            lt2 = p.l_text_2,
            lt3 = p.l_text_3,
            b1 = p.l_base_1,
            b2 = p.l_base_2,
            b3 = p.l_base_3,
            bsoft = p.l_base_soft,
            ok = p.l_contrast_ok,
            oksoft = p.l_contrast_ok_soft,
            rec = p.l_contrast_rec,
            recsoft = p.l_contrast_rec_soft,
            ring = p.l_ring,
            ink = p.l_ink,
        ));

        let dark_sel = if idx == 0 {
            format!("body.theme-dark, body.theme-dark.palette-{}", p.id)
        } else {
            format!("body.theme-dark.palette-{}", p.id)
        };
        css.push_str(&format!(
            "{sel} {{\n\
              --bg-canvas: {dc};\n\
              --bg-sidebar: {dsb};\n\
              --bg-titlebar: {dtb};\n\
              --bg-surface: {ds};\n\
              --bg-subtle: {dsub};\n\
              --bg-hover: {dh};\n\
              --border: {db};\n\
              --border-strong: {dbs};\n\
              --text: {dt};\n\
              --text-2: {dt2};\n\
              --text-3: {dt3};\n\
              --ink-inv: #161210;\n\
              --primary-ink: {b1};\n\
              --on-primary: #1A110E;\n\
              --event-bg: color-mix(in srgb, {b2} 26%, #201A18);\n\
              --event-hover: color-mix(in srgb, {b2} 38%, #201A18);\n\
              --event-ics: color-mix(in srgb, {ok} 22%, #201A18);\n\
              --speaker-you: {ok};\n\
              --speaker-1: {b1};\n\
              --speaker-2: #CBA8E8;\n\
              --speaker-3: #93C1E6;\n\
              --speaker-4: #DCC66A;\n\
              --speaker-5: #F0A3C4;\n\
              --speaker-6: #A9D27A;\n\
              --speaker-7: #B7C2CC;\n\
              --base-1: {b1};\n\
              --base-2: {b2};\n\
              --base-3: {b3};\n\
              --primary: {b2};\n\
              --primary-hover: {b3};\n\
              --primary-soft: {bsoft};\n\
              --amber: {b2};\n\
              --amber-soft: {bsoft};\n\
              --indigo: {b1};\n\
              --indigo-soft: {bsoft};\n\
              --matcha: {ok};\n\
              --matcha-soft: {oksoft};\n\
              --berry: {rec};\n\
              --berry-soft: {recsoft};\n\
              --ring: {ring};\n\
            }}\n",
            sel = dark_sel,
            dc = p.d_canvas,
            dsb = p.d_sidebar,
            dtb = p.d_titlebar,
            ds = p.d_surface,
            dsub = p.d_subtle,
            dh = p.d_hover,
            db = p.d_border,
            dbs = p.d_border_strong,
            dt = p.d_text,
            dt2 = p.d_text_2,
            dt3 = p.d_text_3,
            b1 = p.d_base_1,
            b2 = p.d_base_2,
            b3 = p.d_base_3,
            bsoft = p.d_base_soft,
            ok = p.d_contrast_ok,
            oksoft = p.d_contrast_ok_soft,
            rec = p.d_contrast_rec,
            recsoft = p.d_contrast_rec_soft,
            ring = p.d_ring,
        ));
    }

    css
}

/// Shared component styles. Shape says what a thing is: pills are actions, 8px corners are fields and
/// rows, 12px corners are groups. No shadows anywhere except the focus ring.
pub fn render_components_css() -> &'static str {
    r#"
:root {
  --font-sans: 'Segoe UI Variable Text', 'Segoe UI Variable', 'Segoe UI', system-ui, sans-serif;
  --ease-bouncy: cubic-bezier(0.34, 1.56, 0.64, 1);
  --radius-sm: 8px;
  --radius-md: 8px;
  --radius-lg: 12px;
}

@keyframes waffleBreathe {
  0%, 100% { transform: scale(1) rotate(0deg); }
  50% { transform: scale(1.08) rotate(-4deg); }
}
@keyframes pulse { 0%, 100% { opacity: 1; } 50% { opacity: 0.35; } }
.waffle-logo-live { animation: waffleBreathe 2.1s ease-in-out infinite; }
.pulse-dot { width: 7px; height: 7px; flex-shrink: 0; border-radius: 50%; background: var(--berry); animation: pulse 1.3s infinite ease-in-out; }

:focus-visible { outline: 2px solid var(--primary-ink); outline-offset: 1px; }

/* Buttons: one filled action per view, everything else outlined or quiet */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  height: 32px;
  padding: 0 14px;
  border-radius: 999px;
  border: 1px solid var(--border-strong);
  background: var(--bg-surface);
  color: var(--text);
  font-weight: 550;
  white-space: nowrap;
  transition: transform 0.16s var(--ease-bouncy);
}
.btn:hover:not(:disabled) { background: var(--bg-hover); }
.btn:active:not(:disabled) { transform: scale(0.97); }
.btn:disabled { opacity: 0.5; cursor: not-allowed; }
.btn-sm { height: 28px; padding: 0 11px; font-size: 12.5px; }
.btn-primary { background: var(--primary); border-color: transparent; color: var(--on-primary); font-weight: 650; }
.btn-primary:hover:not(:disabled) { background: var(--base-1); }
.btn-matcha { background: var(--matcha); border-color: transparent; color: var(--ink-inv); font-weight: 650; }
.btn-matcha:hover:not(:disabled) { background: var(--matcha); }
.btn-stop { background: var(--text); border-color: transparent; color: var(--ink-inv); font-weight: 650; }
.btn-stop:hover:not(:disabled) { background: var(--text-2); }
.btn-quiet, .ui-btn-ghost { background: transparent; border-color: transparent; color: var(--text-2); }
.btn-quiet:hover:not(:disabled) { color: var(--text); }
.icon-btn { width: 28px; height: 28px; display: inline-grid; place-items: center; flex-shrink: 0; border-radius: var(--radius-sm); color: var(--text-2); }
.icon-btn:hover { background: var(--bg-hover); color: var(--text); }
.icon-btn.danger:hover { background: var(--berry-soft); color: var(--berry); }
.link { color: var(--primary-ink); text-decoration: underline; text-underline-offset: 2px; }

.segmented { display: inline-flex; padding: 2px; border-radius: 999px; background: var(--bg-subtle); }
.seg-btn { height: 24px; padding: 0 12px; border-radius: 999px; color: var(--text-2); }
.seg-btn:hover { color: var(--text); }
.seg-btn.active { background: var(--bg-surface); color: var(--text); font-weight: 600; }
body.theme-dark .seg-btn.active { background: var(--border-strong); }

/* Fields */
.input, .select, .textarea {
  width: 100%;
  min-height: 32px;
  padding: 5px 10px;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-strong);
  background: var(--bg-surface);
  color: var(--text);
}
.input::placeholder, .textarea::placeholder, .notes-area::placeholder, .search-box input::placeholder { color: var(--text-3); }
.input:focus, .select:focus, .textarea:focus { outline: 0; border-color: var(--primary); box-shadow: 0 0 0 3px var(--ring); }
.select option, .select optgroup { background: #FFFFFF; color: #211714; }
body.theme-dark .select option, body.theme-dark .select optgroup { background: #231C19; color: #FDF6F2; }

.toggle-row { display: flex; align-items: center; justify-content: space-between; gap: 16px; width: 100%; padding: 8px 0; }
.toggle-row small { display: block; }
.switch-label { display: inline-flex; align-items: center; gap: 8px; color: var(--text-2); }
.switch { position: relative; width: 34px; height: 20px; flex-shrink: 0; border-radius: 99px; background: var(--text-3); }
.switch::after { content: ''; position: absolute; top: 3px; left: 3px; width: 14px; height: 14px; border-radius: 50%; background: #FFFFFF; transition: transform 0.22s var(--ease-bouncy); }
.switch.on { background: var(--primary); }
.switch.on::after { transform: translateX(14px); }

/* Groups */
.card { padding: 16px 18px; border-radius: var(--radius-lg); border: 1px solid var(--border); background: var(--bg-surface); }
.card > h3, .card > .card-head { margin-bottom: 10px; }
.palette-card, .choice-card { width: 100%; padding: 10px 12px; border-radius: var(--radius-md); border: 1px solid var(--border-strong); background: var(--bg-surface); cursor: pointer; }
.palette-card:hover, .choice-card:hover { background: var(--bg-hover); }
.palette-card.active, .choice-card.active { border-color: var(--primary); background: var(--primary-soft); box-shadow: 0 0 0 1px var(--primary); }
.section-micro { font-size: 12px; font-weight: 600; color: var(--text-2); }
.pill { display: inline-flex; align-items: center; padding: 1px 8px; border-radius: 99px; font-size: 12px; font-weight: 550; background: var(--bg-subtle); color: var(--text-2); }
.pill-matcha { background: var(--matcha-soft); color: var(--matcha); }
.pill-berry { background: var(--berry-soft); color: var(--berry); }
.waffle-hero-badge { display: inline-grid; place-items: center; border-radius: var(--radius-lg); background: var(--primary-soft); }
"#
}

/// Complete Rust-generated design system stylesheet (palette tokens + shared components).
pub fn render_design_system_css() -> String {
    let mut out = render_theme_tokens_css();
    out.push_str(render_components_css());
    out
}

/// Pure-Rust SVG builder for Waffle's official single-path Bouncy Wave W mark.
pub fn waffle_logo_svg(size_px: u32, live_pulse: bool) -> String {
    let cls = if live_pulse { " class=\"waffle-logo-live\"" } else { "" };
    format!(
        "<svg{cls} viewBox=\"0 0 120 120\" width=\"{s}\" height=\"{s}\" style=\"flex-shrink:0\">\
         <g transform=\"rotate(-6 60 60)\">\
         <path d=\"M 19 45 C 8 49, 8 73, 19 88 C 29 101, 45 104, 55 95 C 57 93, 58.6 90, 59.6 87.2 \
         C 59.8 78, 58.5 67, 54.8 57.5 C 54.4 56.5, 55.2 56.2, 55.7 57.2 \
         C 59.9 66.2, 61.5 76.8, 61.4 86.2 C 64.5 95.8, 74 102, 86 98.5 \
         C 101 94, 110 74, 111 50 C 112 30, 102 17, 89 19 C 78 21, 73.2 33, 72.6 46.8 \
         C 72.5 57.5, 74.2 68.5, 78.8 75.5 C 79.3 76.2, 78.5 76.8, 77.9 76.0 \
         C 72.6 69.2, 70.6 58.2, 70.7 46.8 C 70.1 30, 61.5 17, 49.5 19 \
         C 38 21, 34.4 36.5, 35.4 51.5 C 36.4 63, 35.8 72.5, 32.8 78.2 \
         C 32.3 79.0, 31.6 78.5, 32.0 77.6 C 34.5 71.8, 34.8 62.5, 33.6 51.8 \
         C 30.2 44.5, 24.5 43, 19 45 Z\" fill=\"var(--primary)\"/>\
         </g></svg>",
        cls = cls,
        s = size_px
    )
}

// ============================================================================
// Pure-Rust Recreations of Funky Minimalist shadcn/ui & MUI Component Primitives
// ============================================================================

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Default,
    Brand,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    Success,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
    Lg,
}

pub fn button(
    label: &str,
    variant: ButtonVariant,
    size: ButtonSize,
    onclick: &str,
    disabled: bool,
) -> String {
    let v_cls = match variant {
        ButtonVariant::Default => "ui-btn-default",
        ButtonVariant::Brand => "btn-primary",
        ButtonVariant::Secondary => "ui-btn-secondary",
        ButtonVariant::Outline => "",
        ButtonVariant::Ghost => "ui-btn-ghost",
        ButtonVariant::Destructive => "btn-record",
        ButtonVariant::Success => "btn-matcha",
    };
    let s_cls = match size {
        ButtonSize::Sm => "btn-sm",
        ButtonSize::Md => "",
        ButtonSize::Lg => "ui-btn-lg",
    };
    let dis = if disabled { " disabled" } else { "" };
    format!(
        "<button class=\"btn {v} {s}\" onclick=\"{oc}\"{dis}>{lbl}</button>",
        v = v_cls,
        s = s_cls,
        oc = escape_html(onclick),
        dis = dis,
        lbl = escape_html(label),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Brand,
    Success,
    Warning,
    Destructive,
    Outline,
}

pub fn badge(label: &str, variant: BadgeVariant) -> String {
    let cls = match variant {
        BadgeVariant::Brand => "pill-indigo",
        BadgeVariant::Success => "pill-matcha",
        BadgeVariant::Warning => "pill-amber",
        BadgeVariant::Destructive => "pill-berry",
        BadgeVariant::Outline => "ui-badge-outline",
    };
    format!("<span class=\"pill {}\">{}</span>", cls, escape_html(label))
}

pub fn switch_row(title: &str, description: &str, checked: bool, onclick: &str) -> String {
    format!(
        "<div class=\"toggle-row\" role=\"switch\" aria-checked=\"{chk}\" onclick=\"{oc}\">\
         <div><div>{t}</div><small>{d}</small></div>\
         <span class=\"switch {on}\"></span></div>",
        chk = if checked { "true" } else { "false" },
        oc = escape_html(onclick),
        t = escape_html(title),
        d = escape_html(description),
        on = if checked { "on" } else { "" },
    )
}

pub fn linear_progress(percent: u8) -> String {
    let clamped = percent.min(100);
    format!(
        "<div class=\"progress-track\" role=\"progressbar\" aria-valuenow=\"{p}\" aria-valuemin=\"0\" aria-valuemax=\"100\">\
         <div class=\"progress-fill\" style=\"width:{p}%\"></div></div>",
        p = clamped
    )
}

pub fn funky_card(title: Option<&str>, body_html: &str) -> String {
    let head = title
        .map(|t| format!("<div class=\"ui-card-head\"><div class=\"ui-card-title\">{}</div></div>", escape_html(t)))
        .unwrap_or_default();
    format!("<section class=\"card funky-pop\">{}{}</section>", head, body_html)
}

pub fn stat_tile(label: &str, value: &str, footnote: &str, accent_var: &str) -> String {
    format!(
        "<div class=\"card funky-pop\">\
         <div class=\"section-micro\" style=\"padding:0\">{}</div>\
         <div class=\"ui-stat-value\" style=\"color:var({})\">{}</div>\
         <div class=\"ui-stat-foot\">{}</div></div>",
        escape_html(label),
        accent_var,
        escape_html(value),
        escape_html(footnote),
    )
}

pub fn empty_hero(title: &str, subtitle: &str, actions_html: &str) -> String {
    format!(
        "<div class=\"funky-pop\" style=\"text-align:center;padding:42px 16px;color:var(--text-3)\">\
         <div class=\"waffle-hero-badge\">{}</div>\
         <div style=\"font-weight:700;color:var(--text);margin-top:14px;font-size:16px;letter-spacing:-0.02em\">{}</div>\
         <div style=\"font-size:12.5px;margin-top:4px\">{}</div>\
         {}</div>",
        waffle_logo_svg(40, false),
        escape_html(title),
        escape_html(subtitle),
        actions_html,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: &str) -> f64 {
        let rgb: Vec<f64> = match color.strip_prefix('#') {
            Some(hex) => (0..3).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap() as f64).collect(),
            None => color["rgba(".len()..].split(',').take(3).map(|v| v.trim().parse().unwrap()).collect(),
        };
        let lin = |v: f64| if v <= 10.31475 { v / 255.0 / 12.92 } else { ((v / 255.0 + 0.055) / 1.055).powf(2.4) };
        0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_meets_wcag_aa_on_every_palette() {
        for p in coolors_palettes() {
            for (text, back) in [
                (p.l_text_2, p.l_sidebar), (p.l_text_3, p.l_canvas), (p.l_text_3, p.l_sidebar), (p.l_ink, p.l_canvas),
                (p.l_text, p.l_base_2), (p.l_contrast_ok, p.l_canvas), (p.l_contrast_rec, p.l_surface),
                (p.d_text_2, p.d_surface), (p.d_text_3, p.d_surface), (p.d_text_3, p.d_canvas), (p.d_base_1, p.d_surface),
                ("#1A110E", p.d_base_2), (p.d_contrast_ok, p.d_surface),
            ] {
                let ratio = contrast(text, back);
                assert!(ratio >= 4.5, "{}: {} on {} is only {:.2}", p.id, text, back, ratio);
            }
        }
    }

    #[test]
    fn renders_coolors_tokens_and_rust_shadcn_mui_components() {
        let css = render_design_system_css();
        assert!(css.contains("#FF8C61"));
        assert!(css.contains("body.palette-persimmon"));
        assert!(css.contains("body.theme-dark.palette-tangerine"));
        assert!(css.contains("--ease-bouncy"));
        assert!(css.contains("waffleBreathe"));

        let logo = waffle_logo_svg(32, true);
        assert!(logo.contains("waffle-logo-live"));
        assert!(logo.contains("rotate(-6 60 60)"));

        let hero = empty_hero("Ready", "Mic + speakers", "");
        assert!(hero.contains("waffle-hero-badge"));

        let btn = button("Save <Meeting>", ButtonVariant::Brand, ButtonSize::Sm, "W.save()", false);
        assert!(btn.contains("btn-primary"));
        assert!(btn.contains("Save &lt;Meeting&gt;"));

        let sw = switch_row("Startup", "Run in tray", true, "W.toggle()");
        assert!(sw.contains("aria-checked=\"true\""));
        assert!(sw.contains("switch on"));

        let prog = linear_progress(140);
        assert!(prog.contains("width:100%"));
    }
}
