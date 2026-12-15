//! The user chooses where to register the helper. Discovery and copying never write files.
use super::super::{
    clients::{self, Outcome, Server, Target},
    label,
};
use eframe::egui::*;

pub(super) enum Action {
    Stay,
    Back,
    Save,
    Close,
}

struct Row {
    target: Target,
    selected: bool,
    outcome: Option<Outcome>,
}

pub(super) struct Setup {
    rows: Vec<Row>,
    manual: bool,
    current: usize,
    server: Option<Server>,
    clipboard: Option<arboard::Clipboard>,
    copied: Option<bool>,
    saved: bool,
}

impl Setup {
    pub fn new(preview: bool, manual: bool) -> Self {
        Self::with_targets(Server::current(preview), clients::detect(), manual)
    }

    fn with_targets(server: Option<Server>, targets: Vec<Target>, manual: bool) -> Self {
        let current = targets
            .iter()
            .position(|t| t.detected)
            .unwrap_or(targets.len() - 1);
        let rows = targets
            .into_iter()
            .map(|target| Row {
                target,
                selected: false,
                outcome: None,
            })
            .collect();
        Self {
            rows,
            current,
            server,
            manual,
            clipboard: None,
            copied: None,
            saved: false,
        }
    }

    pub fn pending(&self) -> bool {
        self.rows.iter().any(|r| r.selected)
    }

    pub fn install(&mut self) {
        let Some(server) = self.server.as_ref() else {
            return;
        };
        for row in &mut self.rows {
            if row.selected {
                row.outcome = Some(row.target.install(server));
                row.selected = false;
            }
        }
        self.saved = true;
        self.manual = false;
    }

    fn copy(&mut self, text: &str) -> bool {
        // Keep ownership on X11. egui's copy_text does not report OS errors.
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        let Some(clipboard) = &mut self.clipboard else {
            return false;
        };
        if clipboard.set_text(text).is_err()
            || !clipboard
                .get_text()
                .is_ok_and(|s| s.replace("\r\n", "\n") == text)
        {
            self.clipboard = None;
            return false;
        }
        true
    }

    pub fn show(&mut self, ui: &mut Ui, language: usize) -> Action {
        let tr = |key| label(language, key);
        let mut action = Action::Stay;
        ui.spacing_mut().item_spacing = vec2(8., 7.);
        ui.spacing_mut().button_padding = vec2(10., 7.);
        ui.heading(tr("mcpApps"));
        ui.monospace(crate::mcp::SERVER_NAME);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.manual, false, tr("detected"));
            ui.selectable_value(&mut self.manual, true, tr("manual"));
        });
        ui.separator();
        if self.server.is_none() {
            ui.colored_label(ui.visuals().error_fg_color, tr("failed"));
        } else if self.manual {
            self.manual_ui(ui, language);
        } else {
            ui.label(tr("pickClients"));
            let mut found = false;
            for row in self
                .rows
                .iter_mut()
                .filter(|r| r.target.detected && (!self.saved || r.outcome.is_some()))
            {
                found = true;
                ui.group(|ui| {
                    ui.set_min_width(ui.available_width());
                    let name = RichText::new(row.target.client.name()).strong();
                    if self.saved {
                        ui.label(name);
                    } else {
                        ui.checkbox(&mut row.selected, name);
                    }
                    if let Some(path) = &row.target.path {
                        let path = path.to_string_lossy();
                        ui.add(
                            Label::new(RichText::new(path.as_ref()).small().weak())
                                .wrap()
                                .selectable(true),
                        );
                    }
                    if let Some(result) = row.outcome {
                        let (ok, key) = match result {
                            Outcome::Present => (true, "present"),
                            Outcome::Added => (true, "added"),
                            Outcome::Renamed => (true, "renamed"),
                            Outcome::Conflict => (false, "conflict"),
                            Outcome::Invalid => (false, "invalidConfig"),
                            Outcome::Failed => (false, "writeError"),
                        };
                        if ok {
                            ui.strong(tr(key));
                        } else {
                            ui.colored_label(ui.visuals().error_fg_color, tr(key));
                        }
                    }
                });
            }
            if !found {
                ui.label(tr("noClients"));
            }
            if self.saved
                && self.rows.iter().any(|r| {
                    matches!(
                        r.outcome,
                        Some(Outcome::Added | Outcome::Renamed | Outcome::Present)
                    )
                })
            {
                ui.label(tr("restartClient"));
            }
        }
        ui.separator();
        if self.saved {
            if ui.button(tr("close")).clicked() {
                action = Action::Close;
            }
        } else {
            let count = self.rows.iter().filter(|r| r.selected).count();
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("back")).clicked() {
                    action = Action::Back;
                }
                let review = self.manual && count > 0;
                let text = if review {
                    format!("{} ({count})", tr("detected"))
                } else if count > 0 {
                    format!("{} ({count})", tr("saveAdd"))
                } else {
                    tr("save").to_owned()
                };
                let fill = super::colors(ui.visuals().dark_mode)[4];
                let ink = if ui.visuals().dark_mode {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                if ui
                    .add(Button::new(RichText::new(text).color(ink)).fill(fill))
                    .clicked()
                {
                    if review {
                        self.manual = false;
                    } else {
                        action = Action::Save;
                    }
                }
            });
        }
        action
    }

    fn manual_ui(&mut self, ui: &mut Ui, language: usize) {
        let tr = |key| label(language, key);
        ui.label(tr("copyHint"));
        let previous = self.current;
        ComboBox::from_id_salt("mcp-format")
            .width(ui.available_width().min(310.))
            .selected_text(self.rows[self.current].target.client.name())
            .show_ui(ui, |ui| {
                for (i, row) in self.rows.iter().enumerate() {
                    ui.selectable_value(&mut self.current, i, row.target.client.name());
                }
            });
        if self.current != previous {
            self.copied = None;
        }
        let target = &self.rows[self.current].target;
        if let Some(path) = &target.path {
            ui.add(
                Label::new(RichText::new(path.to_string_lossy().as_ref()).small())
                    .wrap()
                    .selectable(true),
            );
        }
        let text = self.server.as_ref().unwrap().snippet(target.client);
        Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(
                Label::new(RichText::new(&text).monospace().size(12.))
                    .wrap()
                    .selectable(true),
            );
        });
        if ui.button(tr("copyMcp")).clicked() {
            self.copied = Some(self.copy(&text));
        }
        match self.copied {
            Some(true) => {
                ui.strong(tr("copied"));
            }
            Some(false) => {
                ui.colored_label(ui.visuals().error_fg_color, tr("copyError"));
            }
            None => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clients::Client::*;
    use std::fs;

    #[test]
    fn setup_only_writes_checked_profiles_on_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let targets = [Codex, Claude, Cursor, Copilot, CodeLocal]
            .into_iter()
            .enumerate()
            .map(|(i, client)| Target {
                client,
                path: Some(dir.path().join(i.to_string())),
                detected: true,
            })
            .collect();
        let mut setup = Setup::with_targets(Server::current(true), targets, false);
        assert!(!setup.pending());
        setup.rows[0].selected = true;
        setup.rows[2].selected = true;
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
        setup.install();
        assert_eq!(dir.path().read_dir().unwrap().count(), 2);
        assert!(
            fs::read_to_string(dir.path().join("0"))
                .unwrap()
                .contains("--mcp-preview")
        );
        assert!(
            fs::read_to_string(dir.path().join("2"))
                .unwrap()
                .contains("mcpServers")
        );
        assert_eq!(setup.rows[1].outcome, None);
        assert!(!setup.pending());
    }

    #[test]
    fn both_setup_views_fit_the_narrow_window_in_every_language() {
        let ctx = Context::default();
        let targets = [Codex, Claude, Cursor, Copilot, CodeLocal, Generic]
            .into_iter()
            .map(|client| Target {
                client,
                path: Some("very-long-name".repeat(12).into()),
                detected: client != Generic,
            })
            .collect();
        let mut setup = Setup::with_targets(Server::current(false), targets, false);
        for theme in [Theme::Light, Theme::Dark] {
            ctx.set_theme(theme);
            for language in 1..super::super::super::LANGS.len() {
                for manual in [true, false] {
                    setup.manual = manual;
                    setup.current = if theme == Theme::Light { 0 } else { 3 };
                    setup.copied = Some(theme == Theme::Light);
                    setup.rows[0].selected = !manual;
                    let screen = Rect::from_min_size(Pos2::ZERO, vec2(375., 350.));
                    let input = RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    let output = ctx.run_ui(input, |ui| {
                        let frame = Frame::new().inner_margin(22);
                        CentralPanel::default().frame(frame).show(ui, |ui| {
                            ScrollArea::vertical().show(ui, |ui| {
                                let width = ui.available_width();
                                let _ = setup.show(ui, language);
                                let used = ui.min_rect().width();
                                assert!(
                                    used <= width + 1.0,
                                    "language {language}, manual {manual}, width {used} > {width}"
                                );
                            });
                        });
                    });
                    output.drop_without_applying_deltas();
                }
            }
        }
    }
}
