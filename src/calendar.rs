//! Microsoft Teams-inspired Meeting Transcript Calendar in Pure Rust (`egui`).
//!
//! Displays BOTH:
//! 1. **Recorded Waffle Transcripts** (solid pastel cards spanning exact start -> end time)
//! 2. **Synced `.ics` Scheduled Events** (crisp dashed-outline cards from Google/Outlook/Teams `.ics` feeds;
//!    click any scheduled meeting to create a pre-titled Waffle note with its attendees!)

use crate::brand::{
    calendar_block_palette, ACCENT_AMBER, ACCENT_AMBER_LIGHT, ACCENT_BERRY, ACCENT_MATCHA,
    BG_CARD, BG_SUBTLE, BORDER_WARM, INK_MUTED, INK_PRIMARY, INK_SECONDARY,
};
use crate::ics::ScheduledEvent;
use crate::models::{format_timestamp, Meeting};
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use egui::{Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarMode {
    WorkWeek, // Mon - Fri
    FullWeek, // Mon - Sun
    Month,    // Full month grid
}

#[derive(Debug, Clone)]
pub enum CalendarAction {
    OpenMeeting(usize),
    StartScheduled(ScheduledEvent),
}

pub struct CalendarState {
    pub mode: CalendarMode,
    pub anchor_date: NaiveDate,
    pub range_start_str: String,
    pub range_end_str: String,
    pub use_date_range: bool,
}

impl Default for CalendarState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        let monday = start_of_week(today);
        let sunday = monday + Duration::days(6);
        Self {
            mode: CalendarMode::WorkWeek,
            anchor_date: today,
            range_start_str: monday.format("%Y-%m-%d").to_string(),
            range_end_str: sunday.format("%Y-%m-%d").to_string(),
            use_date_range: false,
        }
    }
}

pub fn start_of_week(d: NaiveDate) -> NaiveDate {
    let offset = d.weekday().num_days_from_monday() as i64;
    d - Duration::days(offset)
}

/// Render the Teams-style calendar and return any user click action.
pub fn render_teams_calendar(
    ui: &mut egui::Ui,
    state: &mut CalendarState,
    meetings: &[Meeting],
    scheduled: &[ScheduledEvent],
) -> Option<CalendarAction> {
    // Top Navigation Bar (Teams Calendar style)
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Meeting Calendar")
                .size(21.0)
                .strong()
                .color(INK_PRIMARY),
        );
        ui.add_space(12.0);

        if ui.button("Today").clicked() {
            state.anchor_date = Local::now().date_naive();
        }
        if ui.button("◀").clicked() {
            state.anchor_date = match state.mode {
                CalendarMode::Month => shift_month(state.anchor_date, -1),
                _ => state.anchor_date - Duration::days(7),
            };
        }
        if ui.button("▶").clicked() {
            state.anchor_date = match state.mode {
                CalendarMode::Month => shift_month(state.anchor_date, 1),
                _ => state.anchor_date + Duration::days(7),
            };
        }

        let range_title = match state.mode {
            CalendarMode::Month => state.anchor_date.format("%B %Y").to_string(),
            CalendarMode::WorkWeek => {
                let mon = start_of_week(state.anchor_date);
                let fri = mon + Duration::days(4);
                format!("{} – {}", mon.format("%b %d"), fri.format("%b %d, %Y"))
            }
            CalendarMode::FullWeek => {
                let mon = start_of_week(state.anchor_date);
                let sun = mon + Duration::days(6);
                format!("{} – {}", mon.format("%b %d"), sun.format("%b %d, %Y"))
            }
        };
        ui.add_space(6.0);
        ui.label(RichText::new(range_title).size(14.5).strong().color(INK_PRIMARY));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.selectable_value(&mut state.mode, CalendarMode::Month, "Month");
            ui.selectable_value(&mut state.mode, CalendarMode::FullWeek, "Week");
            ui.selectable_value(&mut state.mode, CalendarMode::WorkWeek, "Work Week");
        });
    });

    ui.add_space(8.0);

    // Start Date -> End Date Filter Strip
    let allowed = filtered_meeting_indices(state, meetings);
    let allowed_sched = filtered_scheduled_indices(state, scheduled);

    egui::Frame::NONE
        .fill(BG_SUBTLE)
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut state.use_date_range, "Filter by date range:");
                ui.label(RichText::new("Start").size(12.0).color(INK_SECONDARY));
                ui.add(
                    egui::TextEdit::singleline(&mut state.range_start_str)
                        .desired_width(92.0)
                        .hint_text("YYYY-MM-DD"),
                );
                ui.label(RichText::new("End").size(12.0).color(INK_SECONDARY));
                ui.add(
                    egui::TextEdit::singleline(&mut state.range_end_str)
                        .desired_width(92.0)
                        .hint_text("YYYY-MM-DD"),
                );

                if state.use_date_range {
                    if let Ok(d) =
                        NaiveDate::parse_from_str(state.range_start_str.trim(), "%Y-%m-%d")
                    {
                        if ui.small_button("Jump to Start").clicked() {
                            state.anchor_date = d;
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} recorded · {} scheduled (.ics)",
                            allowed.len(),
                            allowed_sched.len()
                        ))
                        .size(11.5)
                        .color(INK_SECONDARY),
                    );
                });
            });
        });

    ui.add_space(10.0);

    match state.mode {
        CalendarMode::WorkWeek => {
            render_week_timeline(ui, state.anchor_date, 5, meetings, &allowed, scheduled, &allowed_sched)
        }
        CalendarMode::FullWeek => {
            render_week_timeline(ui, state.anchor_date, 7, meetings, &allowed, scheduled, &allowed_sched)
        }
        CalendarMode::Month => {
            render_month_grid(ui, state.anchor_date, meetings, &allowed, scheduled, &allowed_sched)
        }
    }
}

fn filtered_meeting_indices(state: &CalendarState, meetings: &[Meeting]) -> Vec<usize> {
    if !state.use_date_range {
        return (0..meetings.len()).collect();
    }
    let start = NaiveDate::parse_from_str(state.range_start_str.trim(), "%Y-%m-%d").ok();
    let end = NaiveDate::parse_from_str(state.range_end_str.trim(), "%Y-%m-%d").ok();

    meetings
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let d = m.created_at.date_naive();
            start.map(|s| d >= s).unwrap_or(true) && end.map(|e| d <= e).unwrap_or(true)
        })
        .map(|(i, _)| i)
        .collect()
}

fn filtered_scheduled_indices(state: &CalendarState, events: &[ScheduledEvent]) -> Vec<usize> {
    if !state.use_date_range {
        return (0..events.len()).collect();
    }
    let start = NaiveDate::parse_from_str(state.range_start_str.trim(), "%Y-%m-%d").ok();
    let end = NaiveDate::parse_from_str(state.range_end_str.trim(), "%Y-%m-%d").ok();

    events
        .iter()
        .enumerate()
        .filter(|(_, ev)| {
            let d = ev.start.date_naive();
            start.map(|s| d >= s).unwrap_or(true) && end.map(|e| d <= e).unwrap_or(true)
        })
        .map(|(i, _)| i)
        .collect()
}

fn render_week_timeline(
    ui: &mut egui::Ui,
    anchor_date: NaiveDate,
    days_count: usize,
    meetings: &[Meeting],
    allowed: &[usize],
    scheduled: &[ScheduledEvent],
    allowed_sched: &[usize],
) -> Option<CalendarAction> {
    let monday = start_of_week(anchor_date);
    let today = Local::now().date_naive();
    let now_time = Local::now().time();

    let start_hour: u32 = 7;
    let end_hour: u32 = 21;
    let total_hours = (end_hour - start_hour) as f32;
    let hour_height = 54.0_f32;
    let time_gutter_w = 56.0_f32;

    let mut action: Option<CalendarAction> = None;

    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            let total_w = ui.available_width();
            let col_w = ((total_w - time_gutter_w - 14.0) / days_count as f32).max(100.0);

            // Sticky Day Column Headers
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_w, 46.0), egui::Sense::hover());
            let hp = ui.painter();
            hp.rect_filled(header_rect, CornerRadius::ZERO, BG_SUBTLE);
            hp.line_segment(
                [
                    Pos2::new(header_rect.min.x, header_rect.max.y),
                    Pos2::new(header_rect.max.x, header_rect.max.y),
                ],
                Stroke::new(1.0_f32, BORDER_WARM),
            );

            for d in 0..days_count {
                let day = monday + Duration::days(d as i64);
                let is_today = day == today;
                let x0 = header_rect.min.x + time_gutter_w + d as f32 * col_w;
                let col_rect = Rect::from_min_max(
                    Pos2::new(x0, header_rect.min.y),
                    Pos2::new(x0 + col_w, header_rect.max.y),
                );
                if d > 0 {
                    hp.line_segment(
                        [Pos2::new(x0, col_rect.min.y), Pos2::new(x0, col_rect.max.y)],
                        Stroke::new(1.0_f32, BORDER_WARM),
                    );
                }

                hp.text(
                    Pos2::new(x0 + 10.0, col_rect.min.y + 13.0),
                    Align2::LEFT_CENTER,
                    day.format("%a").to_string().to_uppercase(),
                    FontId::proportional(10.5),
                    if is_today { ACCENT_AMBER } else { INK_SECONDARY },
                );

                let num_center = Pos2::new(x0 + 20.0, col_rect.min.y + 31.0);
                if is_today {
                    hp.circle_filled(num_center, 11.0, ACCENT_AMBER);
                    hp.text(
                        num_center,
                        Align2::CENTER_CENTER,
                        day.day().to_string(),
                        FontId::proportional(12.5),
                        Color32::WHITE,
                    );
                } else {
                    hp.text(
                        Pos2::new(x0 + 10.0, col_rect.min.y + 31.0),
                        Align2::LEFT_CENTER,
                        day.day().to_string(),
                        FontId::proportional(15.0),
                        INK_PRIMARY,
                    );
                }
            }

            // Scrollable Hourly Timeline Grid
            egui::ScrollArea::vertical()
                .id_salt("teams_week_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let grid_h = total_hours * hour_height;
                    let (grid_rect, _) = ui.allocate_exact_size(
                        Vec2::new(time_gutter_w + col_w * days_count as f32, grid_h),
                        egui::Sense::hover(),
                    );
                    let p = ui.painter();

                    // Vertical day dividers + Today tint
                    for d in 0..days_count {
                        let day = monday + Duration::days(d as i64);
                        let x0 = grid_rect.min.x + time_gutter_w + d as f32 * col_w;
                        if day == today {
                            p.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(x0, grid_rect.min.y),
                                    Pos2::new(x0 + col_w, grid_rect.max.y),
                                ),
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(254, 243, 199, 55),
                            );
                        }
                        p.line_segment(
                            [Pos2::new(x0, grid_rect.min.y), Pos2::new(x0, grid_rect.max.y)],
                            Stroke::new(1.0_f32, BORDER_WARM),
                        );
                    }

                    // Horizontal hourly lines & labels
                    for h in 0..=(end_hour - start_hour) {
                        let y = grid_rect.min.y + h as f32 * hour_height;
                        let hour_val = start_hour + h;
                        if h < (end_hour - start_hour) {
                            p.text(
                                Pos2::new(grid_rect.min.x + time_gutter_w - 8.0, y + 7.0),
                                Align2::RIGHT_CENTER,
                                format!("{:02}:00", hour_val),
                                FontId::proportional(10.5),
                                INK_MUTED,
                            );
                        }
                        p.line_segment(
                            [
                                Pos2::new(grid_rect.min.x + time_gutter_w, y),
                                Pos2::new(grid_rect.max.x, y),
                            ],
                            Stroke::new(1.0_f32, Color32::from_rgb(240, 235, 226)),
                        );
                    }

                    // 1. Render Scheduled `.ics` Calendar Events (subtle outline cards)
                    let grid_start_mins = start_hour as f32 * 60.0;
                    let grid_end_mins = end_hour as f32 * 60.0;

                    for &sidx in allowed_sched {
                        let ev = &scheduled[sidx];
                        let day = ev.start.date_naive();
                        let day_offset = (day - monday).num_days();
                        if day_offset < 0 || (day_offset as usize) >= days_count {
                            continue;
                        }

                        let start_mins =
                            ev.start.hour() as f32 * 60.0 + ev.start.minute() as f32;
                        let dur_mins = (ev.end - ev.start).num_minutes().max(20) as f32;
                        let clamped_start = start_mins.clamp(grid_start_mins, grid_end_mins - 20.0);
                        let clamped_end = (clamped_start + dur_mins).min(grid_end_mins);

                        let y0 = grid_rect.min.y
                            + ((clamped_start - grid_start_mins) / 60.0) * hour_height
                            + 1.0;
                        let y1 = (grid_rect.min.y
                            + ((clamped_end - grid_start_mins) / 60.0) * hour_height
                            - 1.0)
                            .max(y0 + 30.0);

                        let x0 = grid_rect.min.x + time_gutter_w + day_offset as f32 * col_w + 4.0;
                        let x1 = x0 + col_w - 8.0;
                        let block_rect = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));

                        let resp = ui.interact(
                            block_rect,
                            egui::Id::new(("ics_event", sidx)),
                            egui::Sense::click(),
                        );

                        let fill = if resp.hovered() {
                            Color32::from_rgb(243, 250, 249)
                        } else {
                            Color32::from_rgb(250, 249, 245)
                        };
                        p.rect_filled(block_rect, CornerRadius::same(6), fill);
                        p.rect_stroke(
                            block_rect,
                            CornerRadius::same(6),
                            Stroke::new(1.2_f32, ACCENT_MATCHA),
                            egui::StrokeKind::Inside,
                        );

                        let clip = p.with_clip_rect(block_rect.shrink(4.0));
                        clip.text(
                            Pos2::new(block_rect.min.x + 8.0, block_rect.min.y + 11.0),
                            Align2::LEFT_CENTER,
                            format!("ICS · {}", truncate_chars(&ev.title, 22)),
                            FontId::proportional(11.5),
                            ACCENT_MATCHA,
                        );
                        clip.text(
                            Pos2::new(block_rect.min.x + 8.0, block_rect.min.y + 24.0),
                            Align2::LEFT_CENTER,
                            format!(
                                "{}–{} · Click to take notes",
                                ev.start.format("%H:%M"),
                                ev.end.format("%H:%M")
                            ),
                            FontId::proportional(10.0),
                            INK_SECONDARY,
                        );

                        let att = if ev.attendees.is_empty() {
                            String::new()
                        } else {
                            format!("\nAttendees: {}", ev.attendees.join(", "))
                        };
                        if resp
                            .on_hover_text(format!(
                                "{}\n{} – {}{}\nClick to start a Waffle note for this meeting",
                                ev.title,
                                ev.start.format("%b %d %H:%M"),
                                ev.end.format("%H:%M"),
                                att
                            ))
                            .clicked()
                        {
                            action = Some(CalendarAction::StartScheduled(ev.clone()));
                        }
                    }

                    // 2. Render Recorded Waffle Meeting Transcript Blocks (solid warm cards)
                    for &idx in allowed {
                        let m = &meetings[idx];
                        let day = m.created_at.date_naive();
                        let day_offset = (day - monday).num_days();
                        if day_offset < 0 || (day_offset as usize) >= days_count {
                            continue;
                        }

                        let start_mins = m.created_at.hour() as f32 * 60.0
                            + m.created_at.minute() as f32;
                        let dur_mins = (m.duration_ms as f32 / 60_000.0).max(15.0);
                        let end_dt = m.created_at
                            + Duration::milliseconds(m.duration_ms.max(60_000) as i64);

                        let clamped_start = start_mins.clamp(grid_start_mins, grid_end_mins - 20.0);
                        let clamped_end = (clamped_start + dur_mins).min(grid_end_mins);

                        let y0 = grid_rect.min.y
                            + ((clamped_start - grid_start_mins) / 60.0) * hour_height
                            + 1.0;
                        let y1 = (grid_rect.min.y
                            + ((clamped_end - grid_start_mins) / 60.0) * hour_height
                            - 1.0)
                            .max(y0 + 34.0);

                        let x0 = grid_rect.min.x + time_gutter_w + day_offset as f32 * col_w + 4.0;
                        let x1 = x0 + col_w - 8.0;
                        let block_rect = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));

                        let resp = ui.interact(
                            block_rect,
                            egui::Id::new(("cal_event", idx)),
                            egui::Sense::click(),
                        );

                        let (bg, stripe, fg) = calendar_block_palette(&m.id);
                        let fill = if resp.hovered() {
                            bg.gamma_multiply(0.95)
                        } else {
                            bg
                        };

                        p.rect_filled(block_rect, CornerRadius::same(6), fill);
                        p.rect_filled(
                            Rect::from_min_max(
                                block_rect.min,
                                Pos2::new(block_rect.min.x + 4.0, block_rect.max.y),
                            ),
                            CornerRadius::same(2),
                            stripe,
                        );
                        if resp.hovered() {
                            p.rect_stroke(
                                block_rect,
                                CornerRadius::same(6),
                                Stroke::new(1.5_f32, stripe),
                                egui::StrokeKind::Inside,
                            );
                        }

                        let text_clip = p.with_clip_rect(block_rect.shrink(4.0));
                        let title = truncate_chars(&m.title, 26);
                        text_clip.text(
                            Pos2::new(block_rect.min.x + 9.0, block_rect.min.y + 11.0),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::proportional(12.0),
                            fg,
                        );

                        let time_range = format!(
                            "{}–{} · {} turns",
                            m.created_at.format("%H:%M"),
                            end_dt.format("%H:%M"),
                            m.segments.len()
                        );
                        text_clip.text(
                            Pos2::new(block_rect.min.x + 9.0, block_rect.min.y + 25.0),
                            Align2::LEFT_CENTER,
                            time_range,
                            FontId::proportional(10.5),
                            INK_SECONDARY,
                        );

                        if block_rect.height() >= 48.0 && !m.segments.is_empty() {
                            let preview = truncate_chars(&m.segments[0].text, 36);
                            text_clip.text(
                                Pos2::new(block_rect.min.x + 9.0, block_rect.min.y + 40.0),
                                Align2::LEFT_CENTER,
                                preview,
                                FontId::proportional(10.0),
                                INK_MUTED,
                            );
                        }

                        let hover_tip = format!(
                            "{}\n{} – {} ({})\n{} transcript turns · Click to open",
                            m.title,
                            m.created_at.format("%b %d %H:%M"),
                            end_dt.format("%H:%M"),
                            format_timestamp(m.duration_ms),
                            m.segments.len()
                        );
                        if resp.on_hover_text(hover_tip).clicked() {
                            action = Some(CalendarAction::OpenMeeting(idx));
                        }
                    }

                    // Berry-Jam current time indicator line on Today's column (always on top)
                    let now_h = now_time.hour() as f32 + now_time.minute() as f32 / 60.0;
                    if now_h >= start_hour as f32 && now_h <= end_hour as f32 {
                        let days_from_mon = (today - monday).num_days();
                        if days_from_mon >= 0 && (days_from_mon as usize) < days_count {
                            let y = grid_rect.min.y + (now_h - start_hour as f32) * hour_height;
                            let x0 = grid_rect.min.x + time_gutter_w + days_from_mon as f32 * col_w;
                            p.circle_filled(Pos2::new(x0, y), 4.0, ACCENT_BERRY);
                            p.line_segment(
                                [Pos2::new(x0, y), Pos2::new(x0 + col_w, y)],
                                Stroke::new(1.8_f32, ACCENT_BERRY),
                            );
                        }
                    }
                });
        });

    action
}

fn render_month_grid(
    ui: &mut egui::Ui,
    anchor_date: NaiveDate,
    meetings: &[Meeting],
    allowed: &[usize],
    scheduled: &[ScheduledEvent],
    allowed_sched: &[usize],
) -> Option<CalendarAction> {
    let first_of_month = NaiveDate::from_ymd_opt(anchor_date.year(), anchor_date.month(), 1)
        .unwrap_or(anchor_date);
    let grid_start = start_of_week(first_of_month);
    let today = Local::now().date_naive();

    let mut action: Option<CalendarAction> = None;

    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            let cell_w = ((ui.available_width() - 28.0) / 7.0).max(95.0);
            let cell_h = ((ui.available_height() - 40.0) / 6.0).max(76.0);

            ui.horizontal(|ui| {
                for name in ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"] {
                    ui.allocate_ui(Vec2::new(cell_w, 20.0), |ui| {
                        ui.label(RichText::new(name).size(11.0).strong().color(INK_SECONDARY));
                    });
                }
            });
            ui.separator();

            for week in 0..6 {
                ui.horizontal(|ui| {
                    for dow in 0..7 {
                        let day = grid_start + Duration::days((week * 7 + dow) as i64);
                        let in_month = day.month() == anchor_date.month();
                        let is_today = day == today;

                        let bg = if is_today {
                            ACCENT_AMBER_LIGHT
                        } else if in_month {
                            BG_CARD
                        } else {
                            BG_SUBTLE
                        };

                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(5))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new(cell_w - 10.0, cell_h - 10.0));
                                ui.set_max_size(Vec2::new(cell_w - 10.0, cell_h - 10.0));

                                ui.label(
                                    RichText::new(day.day().to_string())
                                        .size(11.5)
                                        .strong()
                                        .color(if is_today {
                                            ACCENT_AMBER
                                        } else if in_month {
                                            INK_PRIMARY
                                        } else {
                                            INK_MUTED
                                        }),
                                );

                                for &idx in allowed {
                                    let m = &meetings[idx];
                                    if m.created_at.date_naive() == day {
                                        let (mbg, stripe, fg) = calendar_block_palette(&m.id);
                                        let label = format!(
                                            "{} {}",
                                            m.created_at.format("%H:%M"),
                                            truncate_chars(&m.title, 12)
                                        );
                                        let pill = egui::Button::new(
                                            RichText::new(label).size(10.5).color(fg),
                                        )
                                        .fill(mbg)
                                        .stroke(Stroke::new(1.0_f32, stripe))
                                        .corner_radius(CornerRadius::same(4));
                                        if ui.add(pill).clicked() {
                                            action = Some(CalendarAction::OpenMeeting(idx));
                                        }
                                    }
                                }

                                for &sidx in allowed_sched {
                                    let ev = &scheduled[sidx];
                                    if ev.start.date_naive() == day {
                                        let label = format!(
                                            "{} {}",
                                            ev.start.format("%H:%M"),
                                            truncate_chars(&ev.title, 11)
                                        );
                                        let pill = egui::Button::new(
                                            RichText::new(label).size(10.0).color(ACCENT_MATCHA),
                                        )
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0_f32, ACCENT_MATCHA))
                                        .corner_radius(CornerRadius::same(4));
                                        if ui.add(pill).clicked() {
                                            action = Some(CalendarAction::StartScheduled(ev.clone()));
                                        }
                                    }
                                }
                            });
                    }
                });
                ui.add_space(3.0);
            }
        });

    action
}

fn shift_month(d: NaiveDate, delta_months: i32) -> NaiveDate {
    let total = d.year() * 12 + (d.month() as i32 - 1) + delta_months;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u32;
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(d)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", taken)
    } else {
        taken
    }
}
