//! Microsoft Teams-inspired Meeting Transcript Calendar in Pure Rust (`egui`).
//! Theme-aware for both **Warm Paper & Glass (Light)** and **Obsidian Glass (Dark)**.

use crate::design::{segmented_tabs, ThemePalette};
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

fn calendar_block_colors(seed: &str, t: &ThemePalette) -> (Color32, Color32, Color32) {
    let palettes = [
        (t.amber_soft, t.amber, if t.dark { t.text_primary } else { Color32::from_rgb(120, 53, 15) }),
        (t.matcha_soft, t.matcha, if t.dark { t.text_primary } else { Color32::from_rgb(17, 94, 89) }),
        (t.indigo_soft, t.indigo, if t.dark { t.text_primary } else { Color32::from_rgb(49, 46, 129) }),
        (t.berry_soft, t.berry, if t.dark { t.text_primary } else { Color32::from_rgb(136, 19, 55) }),
    ];
    let hash: usize = seed
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    palettes[hash % palettes.len()]
}

pub fn render_teams_calendar(
    ui: &mut egui::Ui,
    state: &mut CalendarState,
    meetings: &[Meeting],
    scheduled: &[ScheduledEvent],
    t: &ThemePalette,
) -> Option<CalendarAction> {
    // Clean Header Row
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Calendar")
                .size(22.0)
                .strong()
                .color(t.text_primary),
        );
        ui.add_space(12.0);

        if ui.button("Today").clicked() {
            state.anchor_date = Local::now().date_naive();
        }
        if ui.button("‹").clicked() {
            state.anchor_date = match state.mode {
                CalendarMode::Month => shift_month(state.anchor_date, -1),
                _ => state.anchor_date - Duration::days(7),
            };
        }
        if ui.button("›").clicked() {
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
        ui.label(
            RichText::new(range_title)
                .size(14.0)
                .strong()
                .color(t.text_primary),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            segmented_tabs(
                ui,
                &mut state.mode,
                &[
                    (CalendarMode::WorkWeek, "Work Week"),
                    (CalendarMode::FullWeek, "Week"),
                    (CalendarMode::Month, "Month"),
                ],
                t,
            );
        });
    });

    ui.add_space(8.0);

    let allowed = filtered_meeting_indices(state, meetings);
    let allowed_sched = filtered_scheduled_indices(state, scheduled);

    // Compact Start–End Date Filter Pill Strip
    egui::Frame::NONE
        .fill(t.surface_subtle)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::design::pill_toggle(ui, &mut state.use_date_range, "Date range", t);
                if state.use_date_range {
                    ui.add_space(6.0);
                    ui.label(RichText::new("From").size(11.5).color(t.text_secondary));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.range_start_str)
                            .desired_width(88.0)
                            .hint_text("YYYY-MM-DD"),
                    );
                    ui.label(RichText::new("To").size(11.5).color(t.text_secondary));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.range_end_str)
                            .desired_width(88.0)
                            .hint_text("YYYY-MM-DD"),
                    );
                    if let Ok(d) =
                        NaiveDate::parse_from_str(state.range_start_str.trim(), "%Y-%m-%d")
                    {
                        if ui.small_button("Jump").clicked() {
                            state.anchor_date = d;
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} recorded · {} scheduled",
                            allowed.len(),
                            allowed_sched.len()
                        ))
                        .size(11.5)
                        .color(t.text_secondary),
                    );
                });
            });
        });

    ui.add_space(10.0);

    match state.mode {
        CalendarMode::WorkWeek => {
            render_week_timeline(ui, state.anchor_date, 5, meetings, &allowed, scheduled, &allowed_sched, t)
        }
        CalendarMode::FullWeek => {
            render_week_timeline(ui, state.anchor_date, 7, meetings, &allowed, scheduled, &allowed_sched, t)
        }
        CalendarMode::Month => {
            render_month_grid(ui, state.anchor_date, meetings, &allowed, scheduled, &allowed_sched, t)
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

#[allow(clippy::too_many_arguments)]
fn render_week_timeline(
    ui: &mut egui::Ui,
    anchor_date: NaiveDate,
    days_count: usize,
    meetings: &[Meeting],
    allowed: &[usize],
    scheduled: &[ScheduledEvent],
    allowed_sched: &[usize],
    t: &ThemePalette,
) -> Option<CalendarAction> {
    let monday = start_of_week(anchor_date);
    let today = Local::now().date_naive();
    let now_time = Local::now().time();

    let start_hour: u32 = 7;
    let end_hour: u32 = 21;
    let total_hours = (end_hour - start_hour) as f32;
    let hour_height = 56.0_f32;
    let time_gutter_w = 56.0_f32;

    let mut action: Option<CalendarAction> = None;

    egui::Frame::NONE
        .fill(t.surface)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            let total_w = ui.available_width();
            let col_w = ((total_w - time_gutter_w - 14.0) / days_count as f32).max(100.0);

            // Sticky Day Headers
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_w, 48.0), egui::Sense::hover());
            let hp = ui.painter();
            hp.rect_filled(header_rect, CornerRadius::ZERO, t.surface_subtle);
            hp.line_segment(
                [
                    Pos2::new(header_rect.min.x, header_rect.max.y),
                    Pos2::new(header_rect.max.x, header_rect.max.y),
                ],
                Stroke::new(1.0_f32, t.border),
            );

            for d in 0..days_count {
                let day = monday + Duration::days(d as i64);
                let is_today = day == today;
                let x0 = header_rect.min.x + time_gutter_w + d as f32 * col_w;
                if d > 0 {
                    hp.line_segment(
                        [
                            Pos2::new(x0, header_rect.min.y),
                            Pos2::new(x0, header_rect.max.y),
                        ],
                        Stroke::new(1.0_f32, t.border),
                    );
                }

                hp.text(
                    Pos2::new(x0 + 12.0, header_rect.min.y + 14.0),
                    Align2::LEFT_CENTER,
                    day.format("%a").to_string().to_uppercase(),
                    FontId::proportional(10.5),
                    if is_today { t.amber } else { t.text_muted },
                );

                let num_center = Pos2::new(x0 + 21.0, header_rect.min.y + 32.0);
                if is_today {
                    hp.circle_filled(num_center, 11.0, t.amber);
                    hp.text(
                        num_center,
                        Align2::CENTER_CENTER,
                        day.day().to_string(),
                        FontId::proportional(12.5),
                        Color32::WHITE,
                    );
                } else {
                    hp.text(
                        Pos2::new(x0 + 12.0, header_rect.min.y + 32.0),
                        Align2::LEFT_CENTER,
                        day.day().to_string(),
                        FontId::proportional(15.0),
                        t.text_primary,
                    );
                }
            }

            // Hourly Timeline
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

                    let today_tint = if t.dark {
                        Color32::from_rgba_unmultiplied(245, 158, 11, 14)
                    } else {
                        Color32::from_rgba_unmultiplied(254, 243, 199, 50)
                    };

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
                                today_tint,
                            );
                        }
                        p.line_segment(
                            [Pos2::new(x0, grid_rect.min.y), Pos2::new(x0, grid_rect.max.y)],
                            Stroke::new(1.0_f32, t.border),
                        );
                    }

                    let faint_hour_line = if t.dark {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                    } else {
                        Color32::from_rgb(242, 238, 231)
                    };
                    for h in 0..=(end_hour - start_hour) {
                        let y = grid_rect.min.y + h as f32 * hour_height;
                        if h < (end_hour - start_hour) {
                            p.text(
                                Pos2::new(grid_rect.min.x + time_gutter_w - 8.0, y + 7.0),
                                Align2::RIGHT_CENTER,
                                format!("{:02}:00", start_hour + h),
                                FontId::proportional(10.5),
                                t.text_muted,
                            );
                        }
                        p.line_segment(
                            [
                                Pos2::new(grid_rect.min.x + time_gutter_w, y),
                                Pos2::new(grid_rect.max.x, y),
                            ],
                            Stroke::new(1.0_f32, faint_hour_line),
                        );
                    }

                    let grid_start_mins = start_hour as f32 * 60.0;
                    let grid_end_mins = end_hour as f32 * 60.0;

                    // 1. Scheduled `.ics` events
                    for &sidx in allowed_sched {
                        let ev = &scheduled[sidx];
                        let day_offset = (ev.start.date_naive() - monday).num_days();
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
                            .max(y0 + 32.0);

                        let x0 = grid_rect.min.x + time_gutter_w + day_offset as f32 * col_w + 5.0;
                        let x1 = x0 + col_w - 10.0;
                        let block = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));
                        let resp = ui.interact(
                            block,
                            egui::Id::new(("ics_event", sidx)),
                            egui::Sense::click(),
                        );

                        p.rect_filled(
                            block,
                            CornerRadius::same(8),
                            if resp.hovered() { t.surface_hover } else { t.surface_subtle },
                        );
                        p.rect_stroke(
                            block,
                            CornerRadius::same(8),
                            Stroke::new(1.2_f32, t.matcha),
                            egui::StrokeKind::Inside,
                        );

                        let clip = p.with_clip_rect(block.shrink(4.0));
                        clip.text(
                            Pos2::new(block.min.x + 8.0, block.min.y + 11.0),
                            Align2::LEFT_CENTER,
                            truncate_chars(&ev.title, 24),
                            FontId::proportional(11.5),
                            t.matcha,
                        );
                        clip.text(
                            Pos2::new(block.min.x + 8.0, block.min.y + 24.0),
                            Align2::LEFT_CENTER,
                            format!("{}–{} · .ics", ev.start.format("%H:%M"), ev.end.format("%H:%M")),
                            FontId::proportional(10.0),
                            t.text_secondary,
                        );

                        if resp
                            .on_hover_text(format!("{} — Click to start notes", ev.title))
                            .clicked()
                        {
                            action = Some(CalendarAction::StartScheduled(ev.clone()));
                        }
                    }

                    // 2. Recorded Waffle Meetings
                    for &idx in allowed {
                        let m = &meetings[idx];
                        let day_offset = (m.created_at.date_naive() - monday).num_days();
                        if day_offset < 0 || (day_offset as usize) >= days_count {
                            continue;
                        }

                        let start_mins =
                            m.created_at.hour() as f32 * 60.0 + m.created_at.minute() as f32;
                        let dur_mins = (m.duration_ms as f32 / 60_000.0).max(18.0);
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
                            .max(y0 + 36.0);

                        let x0 = grid_rect.min.x + time_gutter_w + day_offset as f32 * col_w + 5.0;
                        let x1 = x0 + col_w - 10.0;
                        let block = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));

                        let resp = ui.interact(
                            block,
                            egui::Id::new(("cal_event", idx)),
                            egui::Sense::click(),
                        );

                        let (bg, stripe, fg) = calendar_block_colors(&m.id, t);
                        p.rect_filled(block, CornerRadius::same(8), bg);
                        p.rect_filled(
                            Rect::from_min_max(
                                block.min,
                                Pos2::new(block.min.x + 3.5, block.max.y),
                            ),
                            CornerRadius::same(2),
                            stripe,
                        );
                        if resp.hovered() {
                            p.rect_stroke(
                                block,
                                CornerRadius::same(8),
                                Stroke::new(1.4_f32, stripe),
                                egui::StrokeKind::Inside,
                            );
                        }

                        let clip = p.with_clip_rect(block.shrink(4.0));
                        clip.text(
                            Pos2::new(block.min.x + 9.0, block.min.y + 11.0),
                            Align2::LEFT_CENTER,
                            truncate_chars(&m.title, 26),
                            FontId::proportional(12.0),
                            fg,
                        );
                        clip.text(
                            Pos2::new(block.min.x + 9.0, block.min.y + 25.0),
                            Align2::LEFT_CENTER,
                            format!(
                                "{}–{} · {} turns",
                                m.created_at.format("%H:%M"),
                                end_dt.format("%H:%M"),
                                m.segments.len()
                            ),
                            FontId::proportional(10.5),
                            t.text_secondary,
                        );

                        let tip = format!(
                            "{}\n{} – {} ({}) · {} turns",
                            m.title,
                            m.created_at.format("%b %d %H:%M"),
                            end_dt.format("%H:%M"),
                            format_timestamp(m.duration_ms),
                            m.segments.len()
                        );
                        if resp.on_hover_text(tip).clicked() {
                            action = Some(CalendarAction::OpenMeeting(idx));
                        }
                    }

                    // Live current-time line
                    let now_h = now_time.hour() as f32 + now_time.minute() as f32 / 60.0;
                    if now_h >= start_hour as f32 && now_h <= end_hour as f32 {
                        let days_from_mon = (today - monday).num_days();
                        if days_from_mon >= 0 && (days_from_mon as usize) < days_count {
                            let y = grid_rect.min.y + (now_h - start_hour as f32) * hour_height;
                            let x0 = grid_rect.min.x + time_gutter_w + days_from_mon as f32 * col_w;
                            p.circle_filled(Pos2::new(x0, y), 4.0, t.berry);
                            p.line_segment(
                                [Pos2::new(x0, y), Pos2::new(x0 + col_w, y)],
                                Stroke::new(1.8_f32, t.berry),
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
    t: &ThemePalette,
) -> Option<CalendarAction> {
    let first_of_month = NaiveDate::from_ymd_opt(anchor_date.year(), anchor_date.month(), 1)
        .unwrap_or(anchor_date);
    let grid_start = start_of_week(first_of_month);
    let today = Local::now().date_naive();

    let mut action: Option<CalendarAction> = None;

    egui::Frame::NONE
        .fill(t.surface)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            let cell_w = ((ui.available_width() - 32.0) / 7.0).max(95.0);
            let cell_h = ((ui.available_height() - 44.0) / 6.0).max(74.0);

            ui.horizontal(|ui| {
                for name in ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"] {
                    ui.allocate_ui(Vec2::new(cell_w, 20.0), |ui| {
                        ui.label(RichText::new(name).size(10.5).strong().color(t.text_muted));
                    });
                }
            });
            ui.add_space(4.0);

            for week in 0..6 {
                ui.horizontal(|ui| {
                    for dow in 0..7 {
                        let day = grid_start + Duration::days((week * 7 + dow) as i64);
                        let in_month = day.month() == anchor_date.month();
                        let is_today = day == today;

                        let bg = if is_today {
                            t.amber_soft
                        } else if in_month {
                            t.surface
                        } else {
                            t.surface_subtle
                        };

                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new(cell_w - 10.0, cell_h - 10.0));
                                ui.set_max_size(Vec2::new(cell_w - 10.0, cell_h - 10.0));

                                ui.label(
                                    RichText::new(day.day().to_string())
                                        .size(11.5)
                                        .strong()
                                        .color(if is_today {
                                            t.amber
                                        } else if in_month {
                                            t.text_primary
                                        } else {
                                            t.text_muted
                                        }),
                                );

                                for &idx in allowed {
                                    let m = &meetings[idx];
                                    if m.created_at.date_naive() == day {
                                        let (mbg, stripe, fg) = calendar_block_colors(&m.id, t);
                                        let pill = egui::Button::new(
                                            RichText::new(format!(
                                                "{} {}",
                                                m.created_at.format("%H:%M"),
                                                truncate_chars(&m.title, 12)
                                            ))
                                            .size(10.5)
                                            .color(fg),
                                        )
                                        .fill(mbg)
                                        .stroke(Stroke::new(1.0_f32, stripe))
                                        .corner_radius(CornerRadius::same(5));
                                        if ui.add(pill).clicked() {
                                            action = Some(CalendarAction::OpenMeeting(idx));
                                        }
                                    }
                                }

                                for &sidx in allowed_sched {
                                    let ev = &scheduled[sidx];
                                    if ev.start.date_naive() == day {
                                        let pill = egui::Button::new(
                                            RichText::new(format!(
                                                "{} {}",
                                                ev.start.format("%H:%M"),
                                                truncate_chars(&ev.title, 11)
                                            ))
                                            .size(10.0)
                                            .color(t.matcha),
                                        )
                                        .fill(t.surface)
                                        .stroke(Stroke::new(1.0_f32, t.matcha))
                                        .corner_radius(CornerRadius::same(5));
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
