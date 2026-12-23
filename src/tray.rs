//! Native Windows System Tray integration wired directly to `tao::event_loop::EventLoopProxy`.

use crate::brand::{build_waffle_icon_rgba, APP_NAME};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    /// Open the window as it was last used (bar or full).
    Show,
    ShowMiniPopup,
    ShowFullDashboard,
    ToggleRecording,
    HideToTray,
    Quit,
}

pub struct WaffleTray {
    _tray: TrayIcon,
    items: [MenuItem; 5],
}

/// Bar, window, record, hide, quit.
fn menu_labels(language: &str) -> [&'static str; 5] {
    match language {
        "es" => ["Barra de grabación", "Abrir Waffle", "Iniciar o detener grabación", "Ocultar en la bandeja", "Salir de Waffle"],
        "pt" => ["Barra de gravação", "Abrir o Waffle", "Iniciar ou parar gravação", "Ocultar na bandeja", "Sair do Waffle"],
        "fr" => ["Barre d’enregistrement", "Ouvrir Waffle", "Démarrer ou arrêter l’enregistrement", "Masquer dans la zone de notification", "Quitter Waffle"],
        _ => ["Recorder bar", "Open Waffle", "Start or stop recording", "Hide to tray", "Quit Waffle"],
    }
}

impl WaffleTray {
    pub fn init<F>(on_command: F) -> Option<Self>
    where
        F: Fn(TrayCommand) + Send + Sync + 'static,
    {
        let (rgba, w, h) = build_waffle_icon_rgba();
        let tray_icon_img = Icon::from_rgba(rgba, w, h).ok()?;

        let items = menu_labels("").map(|label| MenuItem::new(label, true, None));
        let [item_mini, item_dash, item_rec, item_hide, item_quit] = &items;

        let id_mini: MenuId = item_mini.id().clone();
        let id_dash: MenuId = item_dash.id().clone();
        let id_rec: MenuId = item_rec.id().clone();
        let id_hide: MenuId = item_hide.id().clone();
        let id_quit: MenuId = item_quit.id().clone();

        let menu = Menu::new();
        let _ = menu.append(item_mini);
        let _ = menu.append(item_dash);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(item_rec);
        let _ = menu.append(item_hide);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(item_quit);

        let tray = TrayIconBuilder::new()
            .with_tooltip(format!("{} — click to open", APP_NAME))
            .with_icon(tray_icon_img)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let cb = std::sync::Arc::new(on_command);

        let cb_click = cb.clone();
        std::thread::spawn(move || {
            let receiver = TrayIconEvent::receiver();
            while let Ok(event) = receiver.recv() {
                match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => cb_click(TrayCommand::Show),
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => cb_click(TrayCommand::ShowFullDashboard),
                    _ => {}
                }
            }
        });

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
                    cb(c);
                }
            }
        });

        Some(Self { _tray: tray, items })
    }

    pub fn set_language(&self, language: &str) {
        for (item, label) in self.items.iter().zip(menu_labels(language)) {
            item.set_text(label);
        }
    }
}
