//! The release check belongs to the short-lived settings process. It never
//! changes the background scheduler's timestamp or downloads an installer.
use super::super::{Preferences, label};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver};

type Check = Result<Option<String>, ()>;

enum Status {
    Local,
    Checking(Receiver<Check>),
    Current,
    Available(String),
    Failed,
    #[cfg(windows)]
    Installing,
}

pub(super) struct Notice {
    status: Status,
    beta: bool,
    #[cfg(windows)]
    reply: Option<Receiver<u8>>,
    error: Option<&'static str>,
}

impl Notice {
    pub fn new(beta: bool, _reply: Option<Receiver<u8>>) -> Self {
        Self {
            status: Status::Local,
            beta,
            #[cfg(windows)]
            reply: _reply,
            error: None,
        }
    }

    pub fn check(&mut self, ctx: &Context, preview: bool, beta: bool) {
        self.beta = beta;
        self.error = None;
        #[cfg(windows)]
        let supported = crate::update::key(preview).is_some();
        #[cfg(not(windows))]
        let supported = !preview && env!("CARGO_PKG_VERSION_PRE").is_empty();
        if !supported {
            self.status = Status::Local;
            return;
        }
        let (send, recv) = mpsc::channel();
        let wake = ctx.clone();
        let started = std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                #[cfg(windows)]
                let result = crate::update::check(preview, beta);
                #[cfg(not(windows))]
                let result = crate::releases::check(beta);
                if send.send(result).is_ok() {
                    wake.request_repaint();
                }
            });
        self.status = if started.is_ok() {
            Status::Checking(recv)
        } else {
            Status::Failed
        };
    }

    fn poll(&mut self) {
        if let Status::Checking(recv) = &self.status {
            self.status = match recv.try_recv() {
                Ok(Ok(Some(v))) => Status::Available(v),
                Ok(Ok(None)) => Status::Current,
                Err(mpsc::TryRecvError::Empty) => return,
                _ => Status::Failed,
            };
        }
        #[cfg(windows)]
        if matches!(self.status, Status::Installing)
            && let Some(reply) = &self.reply
        {
            match reply.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Ok(crate::update::MCP_OPEN) => self.error = Some("updateMcp"),
                Ok(crate::update::BUSY) => self.error = Some("updateBusy"),
                _ => self.error = Some("updateFailed"),
            }
            self.status = Status::Failed;
        }
    }

    fn apply(&mut self, preview: bool, draft: &Preferences, version: &str) {
        #[cfg(windows)]
        if self.reply.is_some() {
            use std::io::Write;
            // Do not install a different channel or discard unsaved changes.
            if !Preferences::load(preview).is_ok_and(|prefs| prefs == *draft) {
                self.error = Some("updateSave");
                return;
            }
            let mut out = std::io::stdout().lock();
            self.status = if writeln!(out, "UPDATE {version}")
                .and_then(|_| out.flush())
                .is_ok()
            {
                Status::Installing
            } else {
                Status::Failed
            };
            self.error = None;
            return;
        }
        #[cfg(not(windows))]
        let _ = draft;
        if preview
            || !crate::releases::page(version).is_some_and(|url| crate::open_browser(&url).is_ok())
        {
            self.error = Some("updateFailed");
        }
    }

    pub fn show(&mut self, ui: &mut Ui, preview: bool, draft: &Preferences) {
        let tr = |key| label(draft.language, key);
        if draft.updates.beta != self.beta {
            self.check(ui.ctx(), preview, draft.updates.beta);
        }
        self.poll();
        let accent = super::colors(ui.visuals().dark_mode)[4];
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(31.);
            match &self.status {
                Status::Local => {
                    ui.weak(tr("updateLocal"));
                }
                Status::Checking(_) => {
                    ui.spinner();
                    ui.weak(tr("updateChecking"));
                }
                Status::Current | Status::Failed => {
                    if matches!(self.status, Status::Current) {
                        ui.label(tr("upToDate"));
                    } else if self.error.is_none() {
                        ui.label(tr("updateUnavailable"));
                    }
                    if ui.button(tr("checkNow")).clicked() {
                        self.check(ui.ctx(), preview, draft.updates.beta);
                    }
                }
                Status::Available(version) => {
                    let version = version.clone();
                    ui.label(
                        RichText::new(format!("{} · {version}", tr("newVersion")))
                            .color(accent)
                            .strong(),
                    );
                    let ink = if ui.visuals().dark_mode {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    };
                    if ui
                        .add(Button::new(RichText::new(tr("updateNow")).color(ink)).fill(accent))
                        .clicked()
                    {
                        self.apply(preview, draft, &version);
                        ui.ctx().request_repaint();
                    }
                }
                #[cfg(windows)]
                Status::Installing => {
                    ui.spinner();
                    ui.label(tr("updating"));
                }
            }
        });
        if let Some(key) = self.error {
            ui.colored_label(ui.visuals().error_fg_color, tr(key));
        }
        #[cfg(windows)]
        if matches!(self.status, Status::Installing) {
            ui.disable();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_current_unavailable_and_newer_releases() {
        let mut notice = Notice::new(false, None);
        for result in [Ok(None), Err(()), Ok(Some("2.0.0".to_owned()))] {
            let (send, recv) = mpsc::channel();
            notice.status = Status::Checking(recv);
            send.send(result.clone()).unwrap();
            notice.poll();
            match result {
                Ok(None) => assert!(matches!(notice.status, Status::Current)),
                Err(()) => assert!(matches!(notice.status, Status::Failed)),
                Ok(Some(v)) => {
                    assert!(matches!(&notice.status, Status::Available(version) if v == *version))
                }
            }
        }
    }

    #[test]
    fn update_and_check_controls_are_visible_in_a_narrow_window() {
        let ctx = Context::default();
        let mut notice = Notice::new(false, None);
        for theme in [Theme::Light, Theme::Dark] {
            ctx.set_theme(theme);
            for language in 1..crate::settings::LANGS.len() {
                let draft = Preferences {
                    language,
                    login: false,
                    mcp: false,
                    folder: String::new(),
                    updates: crate::settings::Updates {
                        automatic: false,
                        beta: false,
                        hours: 24,
                    },
                };
                for (status, button) in [
                    (Status::Current, "checkNow"),
                    (Status::Failed, "checkNow"),
                    (Status::Available("2.0.0-beta.12".into()), "updateNow"),
                ] {
                    notice.status = status;
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(375., 350.))),
                        ..Default::default()
                    };
                    let output = ctx.run_ui(input, |ui| {
                        CentralPanel::default()
                            .frame(Frame::new().inner_margin(22))
                            .show(ui, |ui| {
                                ui.spacing_mut().button_padding = vec2(10., 7.);
                                notice.show(ui, true, &draft);
                                assert!(ui.min_rect().right() <= 354.);
                            });
                    });
                    assert!(output.shapes.iter().any(|s| {
                        matches!(&s.shape, Shape::Text(t) if t.galley.text() == label(language, button))
                    }));
                    output.drop_without_applying_deltas();
                }
            }
        }
    }
}
