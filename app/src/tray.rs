//! System tray icon (Windows). Closing the window hides it here; the app keeps running so colours and EQ stay applied.
//! On other systems this is a stub: `create()` returns None and closing the window quits.

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayEvent { Open, Quit }

#[cfg(windows)]
mod imp {
    use super::TrayEvent;
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        _icon: TrayIcon, // must stay alive or the icon disappears
        open: MenuId,
        quit: MenuId,
    }

    /// 32x32 ring-and-dot icon drawn in code, so no image file is needed.
    fn icon() -> Option<Icon> {
        let n = 32usize;
        let mut px = vec![0u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
                let r = (dx * dx + dy * dy).sqrt();
                let c: Option<[u8; 4]> = if r <= 15.0 && r >= 11.0 { Some([235, 235, 235, 255]) }
                    else if r <= 6.0 { Some([235, 235, 235, 255]) }
                    else if r < 11.0 { Some([28, 28, 28, 255]) } else { None };
                if let Some(c) = c { px[(y * n + x) * 4..(y * n + x) * 4 + 4].copy_from_slice(&c); }
            }
        }
        Icon::from_rgba(px, n as u32, n as u32).ok()
    }

    pub fn create() -> Option<Tray> {
        let menu = Menu::new();
        let open = MenuItem::new("Open Taccvis", true, None);
        let quit = MenuItem::new("Quit", true, None);
        menu.append(&open).ok()?;
        menu.append(&quit).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Taccvis")
            .with_icon(icon()?)
            .build()
            .ok()?;
        Some(Tray { _icon: tray, open: open.id().clone(), quit: quit.id().clone() })
    }

    impl Tray {
        /// Events since the last call (call from a timer on the UI thread).
        pub fn poll(&self) -> Vec<TrayEvent> {
            let mut out = Vec::new();
            while let Ok(e) = MenuEvent::receiver().try_recv() {
                if e.id == self.open { out.push(TrayEvent::Open); }
                else if e.id == self.quit { out.push(TrayEvent::Quit); }
            }
            while let Ok(e) = TrayIconEvent::receiver().try_recv() {
                match e {
                    TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                    | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => out.push(TrayEvent::Open),
                    _ => {}
                }
            }
            out
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayEvent;
    pub struct Tray;
    pub fn create() -> Option<Tray> { None }
    impl Tray { pub fn poll(&self) -> Vec<TrayEvent> { Vec::new() } }
}

#[allow(unused_imports)]
pub use imp::{create, Tray};
