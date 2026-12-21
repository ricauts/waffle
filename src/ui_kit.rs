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
    pub l_glass: &'static str,

    // Light analogous gradient + 2 contrast colors
    pub l_base_1: &'static str,
    pub l_base_2: &'static str,
    pub l_base_3: &'static str,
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
    pub d_glass: &'static str,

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
            l_text_3: "#9B867E",
            l_glass: "linear-gradient(135deg, rgba(255, 248, 244, 0.24), rgba(248, 236, 228, 0.14))",

            l_base_1: "#F47E54",
            l_base_2: "#EB6C42",
            l_base_3: "#CC4E26",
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
            d_text_3: "#857168",
            d_glass: "linear-gradient(135deg, rgba(30, 23, 20, 0.28), rgba(18, 14, 13, 0.18))",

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
            l_text_3: "#988077",
            l_glass: "linear-gradient(135deg, rgba(255, 246, 242, 0.24), rgba(244, 230, 222, 0.14))",

            l_base_1: "#F26835",
            l_base_2: "#E85A26",
            l_base_3: "#C94318",
            l_base_soft: "rgba(232, 90, 38, 0.12)",
            l_contrast_ok: "#1E7F66",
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
            d_text_3: "#827067",
            d_glass: "linear-gradient(135deg, rgba(28, 23, 21, 0.28), rgba(18, 15, 14, 0.18))",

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
            l_text_3: "#71717A",
            l_glass: "linear-gradient(135deg, rgba(255, 255, 255, 0.24), rgba(244, 244, 245, 0.14))",

            l_base_1: "#FF8B42",
            l_base_2: "#F46A1F",
            l_base_3: "#D4520B",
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
            d_text_3: "#71717A",
            d_glass: "linear-gradient(135deg, rgba(24, 24, 28, 0.28), rgba(16, 16, 19, 0.18))",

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
              --glass-bg: {lgl};\n\
              --glass-border: rgba(255, 255, 255, 0.80);\n\
              --glass-outer-stroke: rgba(48, 26, 18, 0.14);\n\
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
            lgl = p.l_glass,
            b1 = p.l_base_1,
            b2 = p.l_base_2,
            b3 = p.l_base_3,
            bsoft = p.l_base_soft,
            ok = p.l_contrast_ok,
            oksoft = p.l_contrast_ok_soft,
            rec = p.l_contrast_rec,
            recsoft = p.l_contrast_rec_soft,
            ring = p.l_ring,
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
              --glass-bg: {dgl};\n\
              --glass-border: rgba(255, 224, 208, 0.14);\n\
              --glass-outer-stroke: rgba(0, 0, 0, 0.55);\n\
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
            dgl = p.d_glass,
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

/// Pure-Rust Funky Apricot component CSS primitives (plump pills, tactile micro-lip depth,
/// spring-overshoot switches, breathing Bouncy Wave W motion, and warm ambient backdrop glow).
pub fn render_funky_components_css() -> &'static str {
    r#"
/* Pure-Rust Funky Apricot Component Primitives (src/ui_kit.rs — Zero React) */
:root {
  --ease-bouncy: cubic-bezier(0.34, 1.56, 0.64, 1);
  --ease-smooth: cubic-bezier(0.22, 1, 0.36, 1);
  --radius-sm: 10px;
  --radius-md: 13px;
  --radius-lg: 17px;
  --radius-xl: 20px;
  --radius-pill: 999px;
}

@keyframes waffleBreathe {
  0%, 100% { transform: scale(1) rotate(0deg); }
  50% { transform: scale(1.08) rotate(-4deg); }
}
@keyframes pillPopIn {
  0% { opacity: 0; transform: translateY(6px) scale(0.97); }
  100% { opacity: 1; transform: translateY(0) scale(1); }
}

.waffle-logo-live { animation: waffleBreathe 2.1s ease-in-out infinite; }
.funky-pop { animation: pillPopIn 0.24s var(--ease-bouncy) both; }

/* Subtle warm apricot + mint atmospheric canvas glow */
.dash-shell {
  background-image:
    radial-gradient(620px 320px at 88% -8%, var(--primary-soft), transparent 72%),
    radial-gradient(500px 260px at 10% 108%, var(--matcha-soft), transparent 74%);
}

/* Pure Flat Editorial Pill Buttons (zero shadows — matches Bouncy Wave W graphic aesthetic) */
.btn {
  border-radius: var(--radius-pill);
  border-width: 1.5px;
  box-shadow: none !important;
  transition: transform 0.16s var(--ease-bouncy), background-color 0.14s ease, border-color 0.14s ease;
}
.btn:hover:not(:disabled) {
  transform: translateY(-0.5px);
  box-shadow: none !important;
}
.btn:active:not(:disabled) {
  transform: scale(0.975);
  box-shadow: none !important;
}
.btn-primary {
  background: var(--primary);
  box-shadow: none !important;
}
.btn-primary:hover:not(:disabled) {
  background: var(--primary-hover);
  box-shadow: none !important;
}
.btn-record {
  background: var(--primary);
  color: #1A110E;
  font-weight: 700;
  box-shadow: none !important;
}
body.theme-light .btn-record { color: #FFFFFF; }
.btn-record:hover:not(:disabled) {
  background: var(--primary-hover);
  box-shadow: none !important;
}

/* Pure Flat Squircle Cards — crisp tonal fill + clean hairline border, zero shadows */
.card {
  border-radius: var(--radius-xl);
  border-width: 1.5px;
  box-shadow: none !important;
}
.rec-bar {
  border-radius: var(--radius-pill);
  padding: 9px 14px;
}

/* Flat Capsule Tabs */
.segmented {
  border-radius: var(--radius-pill);
  padding: 4px;
  border-width: 1.5px;
}
.seg-btn {
  border-radius: var(--radius-pill);
  padding: 5px 14px;
  transition: all 0.16s var(--ease-bouncy);
}
.seg-btn.active {
  background: var(--bg-surface);
  color: var(--primary);
  border-color: var(--border);
  box-shadow: none !important;
}

/* Flat Sidebar Nav Pills */
.nav-item {
  border-radius: var(--radius-pill);
  padding: 8px 12px;
  transition: transform 0.16s var(--ease-bouncy), background-color 0.14s ease, color 0.14s ease;
}
.nav-item:hover { transform: translateX(2px); }
.nav-item.active {
  border-width: 1.5px;
  border-color: var(--border-strong);
  box-shadow: none !important;
}
.nav-item.active::before {
  display: none;
}

/* Flat Squishy Switch */
.switch {
  width: 42px;
  height: 24px;
  border: 1.5px solid transparent;
}
.switch::after {
  width: 18px;
  height: 18px;
  top: 1.5px;
  left: 2px;
  box-shadow: none !important;
  transition: transform 0.26s var(--ease-bouncy);
}
.switch.on::after { transform: translateX(18px); }

/* Funky Squircle Speaker Avatars */
.avatar {
  border-radius: 11px;
  transform: rotate(-3deg);
  transition: transform 0.18s var(--ease-bouncy);
}
.turn-row:hover .avatar { transform: rotate(2deg) scale(1.06); }

/* Flat Inputs & Palette Cards */
.input, .select, .textarea {
  border-radius: var(--radius-md);
  border-width: 1.5px;
}
.search-box {
  border-radius: var(--radius-pill);
  border-width: 1.5px;
  padding: 7px 12px;
}
.palette-card, .choice-card, .provider-card {
  border-radius: var(--radius-lg);
  border-width: 1.5px;
  box-shadow: none !important;
  transition: transform 0.16s var(--ease-bouncy), border-color 0.14s ease, background-color 0.14s ease;
}
.palette-card:hover, .choice-card:hover { transform: translateY(-1px); }

/* Nano Glass Bar — True translucent Win11 Acrylic frosted glass, flush corners, zero overflow */
.mini-shell {
  padding: 0 !important;
}
.mini-pill {
  border-radius: 8px !important;
  border: none !important;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.50), inset 0 0 0 1px rgba(255, 255, 255, 0.28) !important;
  padding: 0 12px !important;
  gap: 8px !important;
  background: var(--glass-bg) !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
}
body.theme-dark .mini-pill {
  box-shadow: inset 0 1px 0 rgba(255, 230, 215, 0.18), inset 0 0 0 1px rgba(255, 224, 208, 0.14) !important;
}
.mini-pill::before {
  display: none !important;
}
.mini-pill .btn-record, .mini-pill .btn-stop {
  height: 28px;
  padding: 0 12px;
  font-size: 11.5px;
  box-shadow: none !important;
}
.mini-pill .mini-icon-circle {
  width: 24px;
  height: 24px;
  background: rgba(255, 255, 255, 0.55);
}
body.theme-dark .mini-pill .mini-icon-circle {
  background: rgba(255, 255, 255, 0.10);
}
.mini-pill .mini-src-chip {
  background: rgba(255, 255, 255, 0.42);
}
body.theme-dark .mini-pill .mini-src-chip {
  background: rgba(255, 255, 255, 0.08);
}

/* Flat Empty Hero Accent Badge */
.waffle-hero-badge {
  width: 68px;
  height: 68px;
  border-radius: 22px;
  background: var(--primary-soft);
  border: 1.5px solid var(--border);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-shadow: none !important;
}
.meeting-row.active, .cal-grid-wrap, .cal-event:hover, .toast, .onboard-modal, .dot.on {
  box-shadow: none !important;
}
"#
}

/// Complete Rust-generated design system stylesheet (palette tokens + funky component primitives).
pub fn render_design_system_css() -> String {
    let mut out = render_theme_tokens_css();
    out.push_str(render_funky_components_css());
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
