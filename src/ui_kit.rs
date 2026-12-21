#![allow(dead_code)]
//! Pure-Rust shadcn/ui + Material UI (MUI) Component Kit & Harmonious Waffle Analogous Theme Engine.
//!
//! Zero React, zero Node.js, zero npm.
//! Color Architecture: Each palette uses a fluent 4-step analogous base gradient + 1-2 deliberate
//! contrast accents, tuned specifically for the Waffle brand across Dark & Light surfaces.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct WafflePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    /// Visual swatch preview: 3-step base gradient + 2 contrast accents
    pub swatches: [&'static str; 5],

    // Light surfaces (tinted to match the palette base so everything feels cohesive!)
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

    // Light analogous gradient (4 harmonious steps) + 2 contrast colors
    pub l_base_1: &'static str, // brightest ramp step
    pub l_base_2: &'static str, // primary accent
    pub l_base_3: &'static str, // hover / deeper accent
    pub l_base_soft: &'static str,
    pub l_contrast_ok: &'static str,
    pub l_contrast_ok_soft: &'static str,
    pub l_contrast_rec: &'static str,
    pub l_contrast_rec_soft: &'static str,
    pub l_ring: &'static str,

    // Dark surfaces (harmonious deep base tint)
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

/// Curated harmonious palettes: 4-step analogous base gradient + 2 restrained contrast accents.
pub fn coolors_palettes() -> &'static [WafflePalette] {
    &[
        // 1. GOLDEN WAFFLE (Default) — Espresso-to-Honey analogous ramp + Sage Mint & Spiced Berry contrasts
        WafflePalette {
            id: "waffle",
            name: "Golden Waffle",
            subtitle: "Honey · Maple · Espresso + Sage",
            swatches: ["#F6C667", "#E09F3E", "#B86E22", "#46A88C", "#E05A5A"],

            l_canvas: "rgba(251, 248, 243, 0.97)",
            l_sidebar: "rgba(244, 237, 226, 0.90)",
            l_titlebar: "rgba(248, 243, 235, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#F3ECE0",
            l_hover: "#EAE0CF",
            l_border: "rgba(78, 53, 27, 0.11)",
            l_border_strong: "rgba(78, 53, 27, 0.21)",
            l_text: "#1F1711",
            l_text_2: "#635446",
            l_text_3: "#948372",
            l_glass: "linear-gradient(135deg, rgba(255, 252, 247, 0.86), rgba(245, 238, 226, 0.78))",

            l_base_1: "#E5A542",
            l_base_2: "#C87D1D",
            l_base_3: "#A86212",
            l_base_soft: "rgba(200, 125, 29, 0.12)",
            l_contrast_ok: "#237A63",
            l_contrast_ok_soft: "rgba(35, 122, 99, 0.12)",
            l_contrast_rec: "#C93B3B",
            l_contrast_rec_soft: "rgba(201, 59, 59, 0.11)",
            l_ring: "rgba(200, 125, 29, 0.26)",

            d_canvas: "rgba(18, 15, 12, 0.96)",
            d_sidebar: "rgba(24, 19, 15, 0.92)",
            d_titlebar: "rgba(21, 17, 13, 0.94)",
            d_surface: "rgba(32, 26, 21, 0.95)",
            d_subtle: "rgba(42, 34, 27, 0.84)",
            d_hover: "rgba(56, 45, 36, 0.90)",
            d_border: "rgba(246, 212, 160, 0.095)",
            d_border_strong: "rgba(246, 212, 160, 0.18)",
            d_text: "#FAF5EE",
            d_text_2: "#B9AA9A",
            d_text_3: "#7E7062",
            d_glass: "linear-gradient(135deg, rgba(30, 24, 19, 0.84), rgba(18, 14, 11, 0.78))",

            d_base_1: "#F6C667",
            d_base_2: "#E09F3E",
            d_base_3: "#C47D24",
            d_base_soft: "rgba(224, 159, 62, 0.15)",
            d_contrast_ok: "#46A88C",
            d_contrast_ok_soft: "rgba(70, 168, 140, 0.15)",
            d_contrast_rec: "#E05A5A",
            d_contrast_rec_soft: "rgba(224, 90, 90, 0.16)",
            d_ring: "rgba(224, 159, 62, 0.32)",
        },
        // 2. MATCHA WAFFLE — 4-step Botanical Eucalyptus/Sage gradient + Warm Honey & Terracotta contrasts
        WafflePalette {
            id: "matcha",
            name: "Matcha Waffle",
            subtitle: "Sage · Eucalyptus · Pine + Honey",
            swatches: ["#A3C9A8", "#5E9A80", "#356856", "#E09F3E", "#D96B52"],

            l_canvas: "rgba(246, 249, 246, 0.97)",
            l_sidebar: "rgba(235, 242, 237, 0.90)",
            l_titlebar: "rgba(241, 246, 242, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#E8F0EA",
            l_hover: "#DCE7DF",
            l_border: "rgba(38, 72, 58, 0.11)",
            l_border_strong: "rgba(38, 72, 58, 0.21)",
            l_text: "#14201B",
            l_text_2: "#4B6057",
            l_text_3: "#7B9087",
            l_glass: "linear-gradient(135deg, rgba(250, 253, 250, 0.86), rgba(235, 243, 237, 0.78))",

            l_base_1: "#5E9A80",
            l_base_2: "#3B7A64",
            l_base_3: "#2B5E4C",
            l_base_soft: "rgba(59, 122, 100, 0.12)",
            l_contrast_ok: "#C87D1D",
            l_contrast_ok_soft: "rgba(200, 125, 29, 0.13)",
            l_contrast_rec: "#C9533B",
            l_contrast_rec_soft: "rgba(201, 83, 59, 0.12)",
            l_ring: "rgba(59, 122, 100, 0.26)",

            d_canvas: "rgba(13, 18, 16, 0.96)",
            d_sidebar: "rgba(17, 24, 21, 0.92)",
            d_titlebar: "rgba(15, 21, 18, 0.94)",
            d_surface: "rgba(23, 32, 28, 0.95)",
            d_subtle: "rgba(31, 43, 38, 0.84)",
            d_hover: "rgba(42, 56, 50, 0.90)",
            d_border: "rgba(163, 201, 168, 0.10)",
            d_border_strong: "rgba(163, 201, 168, 0.19)",
            d_text: "#F2F7F4",
            d_text_2: "#9FB5AA",
            d_text_3: "#687E74",
            d_glass: "linear-gradient(135deg, rgba(22, 31, 27, 0.84), rgba(13, 19, 16, 0.78))",

            d_base_1: "#95C9AE",
            d_base_2: "#5FA88A",
            d_base_3: "#44876C",
            d_base_soft: "rgba(95, 168, 138, 0.16)",
            d_contrast_ok: "#E5A946",
            d_contrast_ok_soft: "rgba(229, 169, 70, 0.16)",
            d_contrast_rec: "#E0725B",
            d_contrast_rec_soft: "rgba(224, 114, 91, 0.17)",
            d_ring: "rgba(95, 168, 138, 0.32)",
        },
        // 3. MAPLE SLATE — 4-step Warm Charcoal-to-Stone monochrome ramp + Golden Honey & Berry contrasts
        WafflePalette {
            id: "slate",
            name: "Maple Slate",
            subtitle: "Stone · Graphite · Ink + Honey",
            swatches: ["#A8A29E", "#78716C", "#44403C", "#E09F3E", "#E05A5A"],

            l_canvas: "rgba(249, 249, 248, 0.97)",
            l_sidebar: "rgba(242, 241, 239, 0.90)",
            l_titlebar: "rgba(246, 245, 243, 0.93)",
            l_surface: "#FFFFFF",
            l_subtle: "#F0EFEA",
            l_hover: "#E6E4DE",
            l_border: "rgba(28, 25, 23, 0.095)",
            l_border_strong: "rgba(28, 25, 23, 0.18)",
            l_text: "#181715",
            l_text_2: "#57534E",
            l_text_3: "#8C8680",
            l_glass: "linear-gradient(135deg, rgba(255, 255, 255, 0.86), rgba(244, 243, 240, 0.78))",

            l_base_1: "#57534E",
            l_base_2: "#292524",
            l_base_3: "#1C1917",
            l_base_soft: "rgba(41, 37, 36, 0.09)",
            l_contrast_ok: "#C87D1D",
            l_contrast_ok_soft: "rgba(200, 125, 29, 0.13)",
            l_contrast_rec: "#C93B3B",
            l_contrast_rec_soft: "rgba(201, 59, 59, 0.11)",
            l_ring: "rgba(200, 125, 29, 0.25)",

            d_canvas: "rgba(15, 15, 14, 0.96)",
            d_sidebar: "rgba(21, 20, 19, 0.92)",
            d_titlebar: "rgba(18, 17, 16, 0.94)",
            d_surface: "rgba(28, 27, 25, 0.95)",
            d_subtle: "rgba(38, 36, 34, 0.84)",
            d_hover: "rgba(50, 47, 44, 0.90)",
            d_border: "rgba(255, 255, 255, 0.085)",
            d_border_strong: "rgba(255, 255, 255, 0.16)",
            d_text: "#F7F6F4",
            d_text_2: "#A8A29E",
            d_text_3: "#736D68",
            d_glass: "linear-gradient(135deg, rgba(28, 27, 25, 0.84), rgba(16, 15, 14, 0.78))",

            d_base_1: "#F3C16E",
            d_base_2: "#D99B38",
            d_base_3: "#B87C22",
            d_base_soft: "rgba(217, 155, 56, 0.14)",
            d_contrast_ok: "#46A88C",
            d_contrast_ok_soft: "rgba(70, 168, 140, 0.15)",
            d_contrast_rec: "#E05A5A",
            d_contrast_rec_soft: "rgba(224, 90, 90, 0.16)",
            d_ring: "rgba(217, 155, 56, 0.30)",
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
              --glass-border: rgba(255, 255, 255, 0.78);\n\
              --glass-outer-stroke: rgba(40, 26, 12, 0.14);\n\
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
              --ink-inv: #14100D;\n\
              --glass-bg: {dgl};\n\
              --glass-border: rgba(255, 240, 214, 0.14);\n\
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

// ============================================================================
// Pure-Rust Recreations of shadcn/ui & Material UI (MUI) Component Primitives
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_coolors_tokens_and_rust_shadcn_mui_components() {
        let css = render_theme_tokens_css();
        assert!(css.contains("#E09F3E"));
        assert!(css.contains("body.palette-matcha"));
        assert!(css.contains("body.theme-dark.palette-slate"));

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
