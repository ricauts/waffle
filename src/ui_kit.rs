#![allow(dead_code)]
//! Pure-Rust shadcn/ui + Material UI (MUI) Component Kit & Coolors Trending Theme Engine.
//!
//! Zero React, zero Node.js, zero npm — recreates modern shadcn/ui & MUI primitives
//! (Button, Badge/Chip, Card, Switch, Alert, StatCard, Avatar, LinearProgress, Tabs)
//! and Coolors.co trending design tokens natively in Rust.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CoolorsPalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub swatches: [&'static str; 5],
    // Light mode accents
    pub primary_light: &'static str,
    pub primary_hover_light: &'static str,
    pub primary_soft_light: &'static str,
    pub secondary_light: &'static str,
    pub secondary_soft_light: &'static str,
    pub highlight_light: &'static str,
    pub highlight_soft_light: &'static str,
    pub destructive_light: &'static str,
    pub destructive_soft_light: &'static str,
    pub ring_light: &'static str,
    // Dark mode accents
    pub primary_dark: &'static str,
    pub primary_hover_dark: &'static str,
    pub primary_soft_dark: &'static str,
    pub secondary_dark: &'static str,
    pub secondary_soft_dark: &'static str,
    pub highlight_dark: &'static str,
    pub highlight_soft_dark: &'static str,
    pub destructive_dark: &'static str,
    pub destructive_soft_dark: &'static str,
    pub ring_dark: &'static str,
}

/// Curated trending palettes inspired by coolors.co/palettes/trending paired with
/// shadcn/ui Zinc neutral foundations and MUI elevation layers.
pub fn coolors_palettes() -> &'static [CoolorsPalette] {
    &[
        CoolorsPalette {
            id: "electric",
            name: "Electric Pulse",
            subtitle: "Indigo · Carbon Mint · Coral (Coolors Trending)",
            swatches: ["#635BFF", "#14B8A6", "#F59E0B", "#F43F5E", "#18181B"],
            primary_light: "#635BFF",
            primary_hover_light: "#5148E5",
            primary_soft_light: "rgba(99, 91, 255, 0.11)",
            secondary_light: "#0D9488",
            secondary_soft_light: "rgba(13, 148, 136, 0.12)",
            highlight_light: "#D97706",
            highlight_soft_light: "rgba(217, 119, 6, 0.12)",
            destructive_light: "#E11D48",
            destructive_soft_light: "rgba(225, 29, 72, 0.11)",
            ring_light: "rgba(99, 91, 255, 0.28)",
            primary_dark: "#818CF8",
            primary_hover_dark: "#6366F1",
            primary_soft_dark: "rgba(129, 140, 248, 0.16)",
            secondary_dark: "#2DD4BF",
            secondary_soft_dark: "rgba(45, 212, 191, 0.15)",
            highlight_dark: "#FBBF24",
            highlight_soft_dark: "rgba(251, 191, 36, 0.16)",
            destructive_dark: "#FB7185",
            destructive_soft_dark: "rgba(251, 113, 133, 0.17)",
            ring_dark: "rgba(129, 140, 248, 0.34)",
        },
        CoolorsPalette {
            id: "sage",
            name: "Botanical Sage",
            subtitle: "Eucalyptus · Muted Pine · Warm Sand",
            swatches: ["#2A9D8F", "#52796F", "#E9C46A", "#E76F51", "#264653"],
            primary_light: "#2A9D8F",
            primary_hover_light: "#21867A",
            primary_soft_light: "rgba(42, 157, 143, 0.12)",
            secondary_light: "#3D6B62",
            secondary_soft_light: "rgba(61, 107, 98, 0.13)",
            highlight_light: "#D4A037",
            highlight_soft_light: "rgba(233, 196, 106, 0.20)",
            destructive_light: "#E76F51",
            destructive_soft_light: "rgba(231, 111, 81, 0.13)",
            ring_light: "rgba(42, 157, 143, 0.28)",
            primary_dark: "#4FD1C5",
            primary_hover_dark: "#38B2AC",
            primary_soft_dark: "rgba(79, 209, 197, 0.16)",
            secondary_dark: "#84A98C",
            secondary_soft_dark: "rgba(132, 169, 140, 0.18)",
            highlight_dark: "#F4D58D",
            highlight_soft_dark: "rgba(244, 213, 141, 0.16)",
            destructive_dark: "#F28482",
            destructive_soft_dark: "rgba(242, 132, 130, 0.17)",
            ring_dark: "rgba(79, 209, 197, 0.34)",
        },
        CoolorsPalette {
            id: "sunset",
            name: "Sunset Violet",
            subtitle: "Vivid Violet · Electric Cyan · Hot Rose",
            swatches: ["#8B5CF6", "#06B6D4", "#F59E0B", "#EC4899", "#1E1B4B"],
            primary_light: "#7C3AED",
            primary_hover_light: "#6D28D9",
            primary_soft_light: "rgba(124, 58, 237, 0.11)",
            secondary_light: "#0891B2",
            secondary_soft_light: "rgba(8, 145, 178, 0.12)",
            highlight_light: "#D97706",
            highlight_soft_light: "rgba(217, 119, 6, 0.12)",
            destructive_light: "#DB2777",
            destructive_soft_light: "rgba(219, 39, 119, 0.12)",
            ring_light: "rgba(124, 58, 237, 0.28)",
            primary_dark: "#A78BFA",
            primary_hover_dark: "#8B5CF6",
            primary_soft_dark: "rgba(167, 139, 250, 0.17)",
            secondary_dark: "#22D3EE",
            secondary_soft_dark: "rgba(34, 211, 238, 0.16)",
            highlight_dark: "#FBBF24",
            highlight_soft_dark: "rgba(251, 191, 36, 0.16)",
            destructive_dark: "#F472B6",
            destructive_soft_dark: "rgba(244, 114, 182, 0.17)",
            ring_dark: "rgba(167, 139, 250, 0.34)",
        },
    ]
}

/// Generate the shadcn/ui + MUI CSS custom properties for all Coolors Trending palettes natively in Rust.
pub fn render_theme_tokens_css() -> String {
    let mut css = String::with_capacity(4096);
    css.push_str("/* Generated natively by Rust (src/ui_kit.rs) — Zero React */\n");

    for (idx, p) in coolors_palettes().iter().enumerate() {
        let light_sel = if idx == 0 {
            format!(":root, body.palette-{}", p.id)
        } else {
            format!("body.palette-{}", p.id)
        };
        css.push_str(&format!(
            "{sel} {{\n\
              --primary: {pl};\n\
              --primary-hover: {phl};\n\
              --primary-soft: {psl};\n\
              --amber: {pl};\n\
              --amber-soft: {psl};\n\
              --matcha: {sl};\n\
              --matcha-soft: {ssl};\n\
              --highlight: {hl};\n\
              --highlight-soft: {hsl};\n\
              --berry: {dl};\n\
              --berry-soft: {dsl};\n\
              --indigo: {pl};\n\
              --indigo-soft: {psl};\n\
              --ring: {rl};\n\
            }}\n",
            sel = light_sel,
            pl = p.primary_light,
            phl = p.primary_hover_light,
            psl = p.primary_soft_light,
            sl = p.secondary_light,
            ssl = p.secondary_soft_light,
            hl = p.highlight_light,
            hsl = p.highlight_soft_light,
            dl = p.destructive_light,
            dsl = p.destructive_soft_light,
            rl = p.ring_light,
        ));

        let dark_sel = if idx == 0 {
            format!("body.theme-dark, body.theme-dark.palette-{}", p.id)
        } else {
            format!("body.theme-dark.palette-{}", p.id)
        };
        css.push_str(&format!(
            "{sel} {{\n\
              --primary: {pd};\n\
              --primary-hover: {phd};\n\
              --primary-soft: {psd};\n\
              --amber: {pd};\n\
              --amber-soft: {psd};\n\
              --matcha: {sd};\n\
              --matcha-soft: {ssd};\n\
              --highlight: {hd};\n\
              --highlight-soft: {hsd};\n\
              --berry: {dd};\n\
              --berry-soft: {dsd};\n\
              --indigo: {pd};\n\
              --indigo-soft: {psd};\n\
              --ring: {rd};\n\
            }}\n",
            sel = dark_sel,
            pd = p.primary_dark,
            phd = p.primary_hover_dark,
            psd = p.primary_soft_dark,
            sd = p.secondary_dark,
            ssd = p.secondary_soft_dark,
            hd = p.highlight_dark,
            hsd = p.highlight_soft_dark,
            dd = p.destructive_dark,
            dsd = p.destructive_soft_dark,
            rd = p.ring_dark,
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
    Default,     // shadcn/ui high-contrast ink button
    Brand,       // Coolors primary accent button (MUI Contained)
    Secondary,   // shadcn/ui secondary muted button
    Outline,     // shadcn/ui outline button
    Ghost,       // MUI Text / shadcn Ghost
    Destructive, // Coral rose destructive / record action
    Success,     // Carbon mint / emerald action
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

pub fn card(title: Option<&str>, description: Option<&str>, body_html: &str) -> String {
    let mut header = String::new();
    if title.is_some() || description.is_some() {
        header.push_str("<div class=\"ui-card-head\">");
        if let Some(t) = title {
            header.push_str(&format!("<div class=\"ui-card-title\">{}</div>", escape_html(t)));
        }
        if let Some(d) = description {
            header.push_str(&format!("<div class=\"ui-card-desc\">{}</div>", escape_html(d)));
        }
        header.push_str("</div>");
    }
    format!("<section class=\"card\">{}{}</section>", header, body_html)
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

pub fn stat_card(label: &str, value: &str, footnote: &str, accent_var: &str) -> String {
    format!(
        "<div class=\"card ui-stat-card\">\
         <div class=\"section-micro\" style=\"padding:0\">{}</div>\
         <div class=\"ui-stat-value\" style=\"color:var({})\">{}</div>\
         <div class=\"ui-stat-foot\">{}</div>\
         </div>",
        escape_html(label),
        accent_var,
        escape_html(value),
        escape_html(footnote),
    )
}

pub fn alert(message: &str, dismiss_onclick: &str) -> String {
    format!(
        "<div class=\"error-banner\" role=\"alert\"><span>{}</span>{}</div>",
        escape_html(message),
        button("Dismiss", ButtonVariant::Outline, ButtonSize::Sm, dismiss_onclick, false)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_coolors_tokens_and_rust_shadcn_mui_components() {
        let css = render_theme_tokens_css();
        assert!(css.contains("#635BFF"));
        assert!(css.contains("body.palette-sage"));
        assert!(css.contains("body.theme-dark.palette-sunset"));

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
