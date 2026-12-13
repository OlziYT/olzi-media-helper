//! AppKit must own the main thread. A dormant winit loop wakes for menu events
//! and for server shutdown. The media worker uses its own Tokio runtime.
use crate::{Shared, settings};
use std::sync::Arc;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS},
    window::WindowId,
};

pub type Proxy = EventLoopProxy<Event>;
pub enum Event {
    Ready(Shared, String),
    Command(MenuEvent),
    Refresh,
    Done,
}

struct Tray {
    proxy: Proxy,
    items: [MenuItem; 3],
    state: Option<(Shared, String, TrayIcon)>,
}

impl Tray {
    fn translate(&self, app: &Shared) {
        let lang = settings::language(app.local_desktop);
        for (item, key) in self.items.iter().zip(["settings", "open", "quit"]) {
            item.set_text(settings::label(lang, key));
        }
    }

    fn build(&self, app: &Shared) -> Result<TrayIcon, Box<dyn std::error::Error>> {
        self.translate(app);
        let menu = Menu::new();
        menu.append_items(&[
            &self.items[0],
            &self.items[1],
            &PredefinedMenuItem::separator(),
            &self.items[2],
        ])?;
        let image = settings::icon();
        let icon = Icon::from_rgba(image.rgba, image.width, image.height)?;
        Ok(TrayIconBuilder::new()
            .with_tooltip("olzi Media Helper")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .build()?)
    }
}

impl ApplicationHandler<Event> for Tray {
    fn resumed(&mut self, _: &ActiveEventLoop) {}
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        match event {
            Event::Ready(app, url) => match self.build(&app) {
                Ok(icon) => self.state = Some((app, url, icon)),
                Err(_) => {
                    eprintln!("Could not open menu bar item");
                    app.stop.notify_one();
                }
            },
            Event::Done => events.exit(),
            Event::Refresh => {
                if let Some((app, _, _)) = &self.state {
                    self.translate(app);
                }
            }
            Event::Command(cmd) => {
                let Some((app, url, _)) = &self.state else {
                    return;
                };
                if cmd.id() == self.items[0].id() {
                    let proxy = self.proxy.clone();
                    settings::open(app, move || {
                        let _ = proxy.send_event(Event::Refresh);
                    });
                } else if cmd.id() == self.items[1].id() {
                    let _ = crate::open_browser(url);
                } else if cmd.id() == self.items[2].id() {
                    let mut work = app.work.blocking_lock();
                    if work.settings_open {
                        settings::focus();
                    } else if work.can_exit() {
                        work.stopping = true;
                        app.stop.notify_one();
                    }
                }
            }
        }
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let events = EventLoop::<Event>::with_user_event()
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_default_menu(false)
        .build()?;
    let commands = events.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let _ = commands.send_event(Event::Command(event));
    })));
    let mut tray = Tray {
        proxy: events.create_proxy(),
        state: None,
        items: ["Settings", "Open toolbox", "Quit"].map(|text| MenuItem::new(text, true, None)),
    };
    let proxy = events.create_proxy();
    let worker = std::thread::Builder::new()
        .name("media".into())
        .spawn(move || {
            let result = crate::serve(Some(proxy.clone())).map_err(|e| e.to_string());
            let _ = proxy.send_event(Event::Done);
            result
        })?;
    events.run_app(&mut tray)?;
    if let Some((app, _, _)) = &tray.state {
        app.stop.notify_one();
    }
    worker.join().map_err(|_| "Media worker stopped")??;
    Ok(())
}
