use std::sync::mpsc::{self, Receiver};

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    Scan,
    Clean,
    Quit,
}

pub struct TrayHandle {
    rx: Receiver<TrayCommand>,
    available: bool,
    error: Option<String>,
    #[cfg(windows)]
    ids: Option<TrayMenuIds>,
    #[cfg(windows)]
    _icon: Option<tray_icon::TrayIcon>,
}

#[cfg(windows)]
struct TrayMenuIds {
    show: tray_icon::menu::MenuId,
    scan: tray_icon::menu::MenuId,
    clean: tray_icon::menu::MenuId,
    quit: tray_icon::menu::MenuId,
}

impl TrayHandle {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        #[cfg(windows)]
        {
            match create_windows_tray(tx) {
                Ok((icon, ids)) => Self {
                    rx,
                    available: true,
                    error: None,
                    ids: Some(ids),
                    _icon: Some(icon),
                },
                Err(err) => {
                    bga_clutterly::diagnostics::log_error(&format!("tray icon unavailable: {err}"));
                    Self {
                        rx,
                        available: false,
                        error: Some(err),
                        ids: None,
                        _icon: None,
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = tx;
            Self {
                rx,
                available: false,
                error: None,
            }
        }
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn retry(&mut self) {
        if self.available {
            return;
        }
        *self = Self::new();
    }

    pub fn poll(&self) -> Vec<TrayCommand> {
        let mut cmds = Vec::new();
        #[cfg(windows)]
        {
            if let Some(ids) = &self.ids {
                while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                    let cmd = if event.id == ids.show {
                        Some(TrayCommand::Show)
                    } else if event.id == ids.scan {
                        Some(TrayCommand::Scan)
                    } else if event.id == ids.clean {
                        Some(TrayCommand::Clean)
                    } else if event.id == ids.quit {
                        Some(TrayCommand::Quit)
                    } else {
                        None
                    };
                    if let Some(cmd) = cmd {
                        cmds.push(cmd);
                    }
                }
                while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                    if matches!(
                        event,
                        tray_icon::TrayIconEvent::DoubleClick { .. }
                            | tray_icon::TrayIconEvent::Click {
                                button: tray_icon::MouseButton::Left,
                                button_state: tray_icon::MouseButtonState::Up,
                                ..
                            }
                    ) {
                        cmds.push(TrayCommand::Show);
                    }
                }
            }
        }
        while let Ok(cmd) = self.rx.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }
}

#[cfg(windows)]
fn create_windows_tray(
    _tx: mpsc::Sender<TrayCommand>,
) -> Result<(tray_icon::TrayIcon, TrayMenuIds), String> {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let (rgba, w, h) = bga_clutterly::icon::rgba_resized(Some(32));
    if rgba.len() != (w as usize).saturating_mul(h as usize).saturating_mul(4) {
        return Err("Tray icon pixels were invalid.".into());
    }
    let icon = Icon::from_rgba(rgba, w, h).map_err(|e| format!("Could not decode tray icon: {e}"))?;

    let show = MenuItem::new("Open BGA-Clutterly", true, None);
    let scan = MenuItem::new("Scan now", true, None);
    let clean = MenuItem::new("Clean now", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append(&show)
        .map_err(|e| format!("Could not build tray menu: {e}"))?;
    menu.append(&scan)
        .map_err(|e| format!("Could not build tray menu: {e}"))?;
    menu.append(&clean)
        .map_err(|e| format!("Could not build tray menu: {e}"))?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| format!("Could not build tray menu: {e}"))?;
    menu.append(&quit)
        .map_err(|e| format!("Could not build tray menu: {e}"))?;

    let ids = TrayMenuIds {
        show: show.id().clone(),
        scan: scan.id().clone(),
        clean: clean.id().clone(),
        quit: quit.id().clone(),
    };

    // tray-icon on Windows owns a hidden HWND. Create and poll it on the UI thread
    // so the eframe/winit message loop can dispatch its messages.
    let icon = TrayIconBuilder::new()
        .with_tooltip("BGA-Clutterly")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .map_err(|e| format!("Could not create the system tray icon: {e}"))?;
    Ok((icon, ids))
}
