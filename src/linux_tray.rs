//! StatusNotifierItem over the user's session bus. No GTK event loop.
use crate::{Shared, settings};
use ksni::TrayMethods;

pub struct Tray {
    app: Shared,
    url: String,
}

impl Tray {
    fn preferences(&self) {
        let app = self.app.clone();
        tokio::task::spawn_blocking(move || settings::open(&app, || {}));
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "olzi-media-helper".into()
    }
    fn title(&self) -> String {
        "olzi Media Helper".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let icon = settings::icon();
        let mut data = icon.rgba;
        for pixel in data.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        vec![ksni::Icon {
            width: icon.width as i32,
            height: icon.height as i32,
            data,
        }]
    }
    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.preferences();
    }
    // Rebuild labels when the desktop opens the menu after a language change.
    fn menu_about_to_show(&mut self) {}
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, StandardItem};
        let lang = settings::language(self.app.local_desktop);
        let label = |key| settings::label(lang, key).to_owned();
        let can_exit = self.app.work.try_lock().is_ok_and(|w| w.can_exit());
        vec![
            StandardItem {
                label: label("settings"),
                activate: Box::new(|this: &mut Self, _| this.preferences()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: label("open"),
                activate: Box::new(|this: &mut Self, _| {
                    let _ = crate::open_browser(&this.url);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: label("quit"),
                enabled: can_exit,
                activate: Box::new(|this: &mut Self, _| {
                    let app = this.app.clone();
                    tokio::spawn(async move {
                        let _ = crate::quit(axum::extract::State(app), Default::default()).await;
                    });
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub async fn start(app: Shared, url: String) -> Option<ksni::Handle<Tray>> {
    match (Tray { app, url }).spawn().await {
        Ok(tray) => Some(tray),
        Err(_) => {
            // Some desktops (e.g. GNOME without an indicator) offer no tray.
            eprintln!("No status notifier host. Use --settings to open preferences.");
            None
        }
    }
}
