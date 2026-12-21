//! Native Windows System Tray integration for Waffle.
//!
//! Lets Waffle run quietly in the background:
//! - Left-click the tray icon -> pops up the lightweight Mini Recorder bar
//! - Right-click menu -> Toggle Mini Recorder / Start or Stop Recording / Open Full Dashboard / Quit

use crate::brand::{build_window_icon, APP_NAME};
use std::sync::mpsc as std_mpsc;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowMiniPopup,
    ShowFullDashboard,
    ToggleRecording,
    HideToTray,
    Quit,
}

pub struct WaffleTray {
    _tray: TrayIcon,
}

impl WaffleTray {
    /// Create the Windows notification tray icon and spawn zero-CPU event forwarders
    /// that wake the egui viewport immediately even when the window is hidden in the background.
    pub fn init(ctx: egui::Context) -> Option<(Self, std_mpsc::Receiver<TrayCommand>)> {
        let icon_data = build_window_icon();
        let tray_icon_img = Icon::from_rgba(icon_data.rgba, icon_data.width, icon_data.height).ok()?;

        let item_mini = MenuItem::new("Mini Recorder Pop-up", true, None);
        let item_dash = MenuItem::new("Open Full Dashboard", true, None);
        let item_rec = MenuItem::new("Start / Stop Recording", true, None);
        let item_hide = MenuItem::new("Hide to Tray", true, None);
        let item_quit = MenuItem::new("Quit Waffle", true, None);

        let id_mini: MenuId = item_mini.id().clone();
        let id_dash: MenuId = item_dash.id().clone();
        let id_rec: MenuId = item_rec.id().clone();
        let id_hide: MenuId = item_hide.id().clone();
        let id_quit: MenuId = item_quit.id().clone();

        let menu = Menu::new();
        let _ = menu.append(&item_mini);
        let _ = menu.append(&item_dash);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_rec);
        let _ = menu.append(&item_hide);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let tray = TrayIconBuilder::new()
            .with_tooltip(format!("{} — Click for Mini Recorder", APP_NAME))
            .with_icon(tray_icon_img)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let (tx, rx) = std_mpsc::channel();

        // Thread 1: Listen for left-clicks / double-clicks on the Waffle tray icon
        let tx_click = tx.clone();
        let ctx_click = ctx.clone();
        std::thread::spawn(move || {
            let receiver = TrayIconEvent::receiver();
            while let Ok(event) = receiver.recv() {
                match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => {
                        let _ = tx_click.send(TrayCommand::ShowMiniPopup);
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Focus);
                        ctx_click.request_repaint();
                    }
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let _ = tx_click.send(TrayCommand::ShowFullDashboard);
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx_click.send_viewport_cmd(egui::ViewportCommand::Focus);
                        ctx_click.request_repaint();
                    }
                    _ => {}
                }
            }
        });

        // Thread 2: Listen for right-click tray menu actions
        let tx_menu = tx;
        let ctx_menu = ctx;
        std::thread::spawn(move || {
            let receiver = MenuEvent::receiver();
            while let Ok(event) = receiver.recv() {
                let cmd = if event.id == id_mini {
                    Some(TrayCommand::ShowMiniPopup)
                } else if event.id == id_dash {
                    Some(TrayCommand::ShowFullDashboard)
                } else if event.id == id_rec {
                    Some(TrayCommand::ToggleRecording)
                } else if event.id == id_hide {
                    Some(TrayCommand::HideToTray)
                } else if event.id == id_quit {
                    Some(TrayCommand::Quit)
                } else {
                    None
                };

                if let Some(c) = cmd {
                    let _ = tx_menu.send(c);
                    match c {
                        TrayCommand::ShowMiniPopup | TrayCommand::ShowFullDashboard => {
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Focus);
                        }
                        TrayCommand::HideToTray => {
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        }
                        TrayCommand::Quit => {
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        TrayCommand::ToggleRecording => {
                            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        }
                    }
                    ctx_menu.request_repaint();
                }
            }
        });

        Some((Self { _tray: tray }, rx))
    }
}
