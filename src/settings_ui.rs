//! Shared, on-demand settings window. No embedded browser or network resources.
use super::{HOURS, LANGS, Preferences, label, signed, system_language};
use eframe::egui::{self, *};
use std::io::{self, Read};

const STARTUP_LABEL: &str = if cfg!(windows) { "loginWindows" } else { "login" };

pub(super) fn logo() -> IconData {
    // The 256px resource is the PNG entry of the same ICO used by the installer.
    let bytes = include_bytes!("../packaging/olzi.ico");
    let entry = bytes[6..].chunks_exact(16).take(usize::from(u16::from_le_bytes([bytes[4], bytes[5]])))
        .find(|entry| entry[0] == 0 && entry[1] == 0).expect("256px toolbox icon");
    let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
    eframe::icon_data::from_png_bytes(&bytes[offset..]).expect("embedded toolbox icon")
}

fn texture(ctx: &Context, name: &str, icon: IconData) -> TextureHandle {
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied([icon.width as _, icon.height as _], &icon.rgba),
        TextureOptions::LINEAR,
    )
}

// Render the small circular marks once at triple resolution, including an
// antialiased edge. A flag never replaces the translated language name.
fn flag(index: usize) -> IconData {
    let mut rgba = Vec::with_capacity(48 * 48 * 4);
    let red = [222, 43, 59];
    let white = [255, 255, 255];
    let blue = [27, 62, 151];
    let gold = [255, 205, 0];
    for y in 0..48i32 {
        for x in 0..48i32 {
            let color = match index {
                2 | 5 => {
                    if x < 16 {
                        if index == 2 { blue } else { [0, 146, 83] }
                    } else if x < 32 {
                        white
                    } else {
                        red
                    }
                }
                3 => {
                    if !(12..36).contains(&y) || ((13..20).contains(&x) && (20..30).contains(&y)) {
                        red
                    } else {
                        gold
                    }
                }
                4 => {
                    if (x - 20).pow(2) + (y - 24).pow(2) < 60 {
                        if (x - 20).abs() < 4 && (y - 24).abs() < 5 {
                            white
                        } else {
                            gold
                        }
                    } else if x < 20 {
                        [0, 118, 0]
                    } else {
                        red
                    }
                }
                6 => {
                    if y < 16 {
                        [25, 25, 25]
                    } else if y < 32 {
                        red
                    } else {
                        gold
                    }
                }
                7 => {
                    if y < 24 {
                        red
                    } else {
                        white
                    }
                }
                _ => {
                    if x < 24 && y < 26 {
                        if x % 6 < 2 && y % 6 < 2 { white } else { blue }
                    } else if (y * 13 / 48) % 2 == 0 {
                        red
                    } else {
                        white
                    }
                }
            };
            let r = (x as f32 - 23.5).hypot(y as f32 - 23.5);
            rgba.extend(color);
            rgba.push((255.0 * (24.0 - r).clamp(0.0, 1.0)) as u8);
        }
    }
    IconData {
        rgba,
        width: 48,
        height: 48,
    }
}

struct WindowState {
    preview: bool,
    draft: Preferences,
    logo: TextureHandle,
    flags: Vec<TextureHandle>,
    failed: bool,
}
fn title(lang: usize) -> String {
    format!("olzi Media Helper · {}", label(lang, "settings"))
}

pub fn show(preview: bool, from_tray: bool) -> io::Result<()> {
    let mut draft = Preferences::load(preview);
    draft.updates.automatic &= signed(preview);
    let name = title(draft.language);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([520.0, 464.0])
            .with_min_inner_size([375.0, 350.0])
            .with_icon(logo())
            .with_active(true),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        &name,
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            ctx.set_theme(ThemePreference::System);
            if from_tray {
                let focus = ctx.clone();
                std::thread::spawn(move || {
                    let mut input = io::stdin().lock();
                    let mut command = [0];
                    while input.read_exact(&mut command).is_ok() {
                        if command == [b'F'] {
                            focus.send_viewport_cmd(ViewportCommand::Minimized(false));
                            focus.send_viewport_cmd(ViewportCommand::Focus);
                        }
                    }
                });
            }
            Ok(Box::new(WindowState {
                preview,
                draft,
                failed: false,
                logo: texture(&ctx, "logo", logo()),
                flags: (0..LANGS.len())
                    .map(|i| {
                        texture(
                            &ctx,
                            LANGS[i],
                            flag(if i == 0 { system_language() } else { i }),
                        )
                    })
                    .collect(),
            }))
        }),
    )
    .map_err(|e| io::Error::other(e.to_string()))
}

fn colors(dark: bool) -> [Color32; 5] {
    if dark {
        [0x1a1c21, 0x2b2e36, 0xf5f6f9, 0xbdbfcb, 0xafbbf3]
    } else {
        [0xf8f8fa, 0xffffff, 0x22202a, 0x585a6a, 0x614e99]
    }
    .map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
}

fn switch(ui: &mut Ui, value: &mut bool, name: &str, hint: &str, enabled: bool) {
    let [_, field, text, muted, accent] = colors(ui.visuals().dark_mode);
    let width = ui.available_width();
    ui.allocate_ui_with_layout(vec2(width, 61.0), Layout::left_to_right(Align::Min), |ui| {
        ui.set_min_height(66.0);
        ui.allocate_ui_with_layout(
            vec2(width - 44.0, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(width - 44.0);
                ui.label(
                    RichText::new(name)
                        .color(if enabled { text } else { muted })
                        .size(14.0),
                );
                ui.add_space(3.0);
                ui.label(RichText::new(hint).color(muted).size(12.5));
            },
        );
        ui.add_enabled_ui(enabled, |ui| {
            let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
            if response.clicked() {
                *value = !*value;
                response.mark_changed();
            }
            response
                .widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, enabled, *value, name));
            let on = *value;
            let border = if response.has_focus() || response.hovered() || on {
                accent
            } else {
                muted.gamma_multiply(0.5)
            };
            ui.painter().rect(
                rect,
                10.0,
                if on { accent } else { field },
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            let x = if on {
                rect.right() - 10.0
            } else {
                rect.left() + 10.0
            };
            ui.painter().circle_filled(
                pos2(x, rect.center().y),
                6.5,
                if on {
                    if ui.visuals().dark_mode {
                        field
                    } else {
                        Color32::WHITE
                    }
                } else {
                    muted
                },
            );
        });
    });
}

fn releases_link(ui: &mut Ui, beta: bool, accent: Color32) {
    let url = if beta {
        "https://github.com/OlziYT/olzi-media-helper/releases"
    } else {
        "https://github.com/OlziYT/olzi-media-helper/releases/latest"
    };
    // Keep the text and vector arrow in one keyboard and pointer target.
    let (rect, response) = ui.allocate_exact_size(vec2(76.0, 37.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Link, true, "GitHub"));
    let painter = ui.painter();
    let text = painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        "GitHub",
        FontId::proportional(14.0),
        accent,
    );
    let tip = text.right_center() + vec2(15.0, -4.5);
    let stroke = Stroke::new(1.5, accent);
    painter.line_segment([tip + vec2(-9.0, 9.0), tip], stroke);
    painter.add(Shape::line(
        vec![tip - vec2(8.0, 0.0), tip, tip + vec2(0.0, 8.0)],
        stroke,
    ));
    if response.hovered() || response.has_focus() {
        painter.hline(text.x_range(), text.bottom() + 1.0, (1.0, accent));
    }
    if response.clicked() {
        let _ = crate::open_browser(url);
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(url);
}

impl WindowState {
    fn body(&mut self, ui: &mut Ui) {
        let language = self.draft.language;
        let tr = |key| label(language, key);
        let [_, field, text, muted, accent] = colors(ui.visuals().dark_mode);
        let signed = signed(self.preview);
        ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
        ui.spacing_mut().button_padding = vec2(10.0, 7.0);
        ui.style_mut().visuals.override_text_color = Some(text);
        ui.style_mut().visuals.widgets.inactive.weak_bg_fill = field;
        ui.horizontal(|ui| {
            ui.add(Image::new(&self.logo).fit_to_exact_size(Vec2::splat(35.0)));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("olzi Media Helper").size(18.0).strong());
                ui.label(
                    RichText::new(env!("CARGO_PKG_VERSION"))
                        .color(muted)
                        .size(12.0),
                );
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.set_min_height(31.0);
            let description = ui.label(tr("language"));
            let width = ui.available_width().min(300.0);
            ui.add_space((ui.available_width() - width).max(0.0));
            let item = |i: usize| {
                let name = if i == 0 {
                    format!("{} · {}", tr("system"), label(0, "name"))
                } else {
                    label(i, "name").to_owned()
                };
                (
                    Image::new(&self.flags[i]).fit_to_exact_size(Vec2::splat(17.0)),
                    name,
                )
            };
            ComboBox::from_id_salt("language")
                .width(width)
                .height(315.0)
                .selected_text(item(language))
                .show_ui(ui, |ui| {
                    for i in 0..LANGS.len() {
                        if ui.selectable_label(language == i, item(i)).clicked() {
                            self.draft.language = i;
                            ui.ctx().send_viewport_cmd(ViewportCommand::Title(title(i)));
                        }
                    }
                })
                .response
                .labelled_by(description.id);
        });
        ui.add_space(14.0);
        switch(
            ui,
            &mut self.draft.login,
            tr(STARTUP_LABEL),
            tr("loginHint"),
            true,
        );
        let updates = &mut self.draft.updates;
        switch(
            ui,
            &mut updates.automatic,
            tr("update"),
            tr(if signed { "updateHint" } else { "unavailable" }),
            signed,
        );
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 66.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_min_height(66.0);
                ui.horizontal(|ui| {
                    ui.set_min_height(31.0);
                    let description = ui.label(tr("channel"));
                    let width = ui.available_width().min(185.0);
                    ui.add_space((ui.available_width() - width).max(0.0));
                    ComboBox::from_id_salt("update_channel")
                        .width(width)
                        .selected_text(tr(if updates.beta { "beta" } else { "stable" }))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut updates.beta, false, tr("stable"));
                            ui.selectable_value(&mut updates.beta, true, tr("beta"));
                        })
                        .response
                        .labelled_by(description.id);
                });
                let hint = if updates.beta { "betaHint" } else { "stableHint" };
                ui.label(RichText::new(tr(hint)).color(muted).size(12.5));
            },
        );
        ui.horizontal(|ui| {
            ui.set_min_height(31.0);
            let description = ui.label(tr("frequency"));
            let width = ui.available_width().min(185.0);
            ui.add_space((ui.available_width() - width).max(0.0));
            ui.add_enabled_ui(signed && updates.automatic, |ui| {
                let names = [tr("six"), tr("daily"), tr("weekly")];
                let idx = HOURS.iter().position(|v| *v == updates.hours).unwrap_or(1);
                ComboBox::from_id_salt("frequency")
                    .width(width)
                    .selected_text(names[idx])
                    .show_ui(ui, |ui| {
                        for (value, name) in HOURS.into_iter().zip(names) {
                            ui.selectable_value(&mut updates.hours, value, name);
                        }
                    })
                    .response
                    .labelled_by(description.id);
            });
        });
        ui.add_space(13.0);
        if self.failed {
            ui.colored_label(ui.visuals().error_fg_color, tr("failed"));
        }
        ui.horizontal(|ui| {
            let compact = ui.available_width() < 420.0;
            let size = vec2(if compact { 98.0 } else { 120.0 }, 37.0);
            releases_link(ui, self.draft.updates.beta, accent);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ink = if ui.visuals().dark_mode {
                    Color32::from_rgb(27, 30, 44)
                } else {
                    Color32::WHITE
                };
                if ui
                    .add_sized(
                        size,
                        Button::new(RichText::new(tr("save")).color(ink))
                            .fill(accent)
                            .corner_radius(6),
                    )
                    .clicked()
                {
                    self.failed = self.draft.save(self.preview).is_err();
                    if !self.failed {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                if ui
                    .add_sized(size, Button::new(tr("cancel")).corner_radius(6))
                    .clicked()
                {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            });
        });
    }
}
impl eframe::App for WindowState {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        let bg = colors(ui.visuals().dark_mode)[0];
        CentralPanel::default()
            .frame(Frame::new().fill(bg).inner_margin(22))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.body(ui));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_all_languages_and_themes_without_opening_a_window() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            check_layout(scale);
        }
    }

    fn check_layout(scale: f32) {
        let ctx = Context::default();
        for theme in [Theme::Light, Theme::Dark] {
            ctx.set_theme(theme);
            for language in 0..LANGS.len() {
                let draft = Preferences {
                    language,
                    login: false,
                    updates: super::super::Updates {
                        automatic: false,
                        beta: theme == Theme::Dark,
                        hours: 24,
                    },
                };
                let mut state = WindowState {
                    preview: true,
                    draft,
                    failed: false,
                    logo: texture(&ctx, "logo", logo()),
                    flags: (0..LANGS.len())
                        .map(|i| texture(&ctx, LANGS[i], flag(i)))
                        .collect(),
                };
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(520., 464.));
                let mut input = RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let output = ctx.run_ui(
                    input,
                    |ui| {
                        CentralPanel::default()
                            .frame(Frame::new().inner_margin(22))
                            .show(ui, |ui| {
                                state.body(ui);
                                assert!(
                                    ui.min_rect().right() <= screen.right(),
                                    "overflow: {}",
                                    LANGS[language]
                                );
                                assert!(
                                    ui.min_rect().bottom() <= screen.bottom() - 22.0,
                                    "height: {}",
                                    LANGS[language]
                                );
                            });
                    },
                );
                assert_eq!(output.pixels_per_point, scale);
                // Compare the same control anchors in logical points on every OS.
                use Align2 as A;
                for (caption, anchor, expected) in [
                    ("olzi Media Helper", A::LEFT_CENTER, pos2(69., 32.)),
                    (label(language, "language"), A::LEFT_CENTER, pos2(22., 96.)),
                    (label(language, STARTUP_LABEL), A::LEFT_CENTER, pos2(22., 139.)),
                    (label(language, "update"), A::LEFT_CENTER, pos2(22., 210.)),
                    (label(language, "channel"), A::LEFT_CENTER, pos2(22., 288.)),
                    (label(language, "frequency"), A::LEFT_CENTER, pos2(22., 359.)),
                    ("GitHub", A::LEFT_CENTER, pos2(22., 411.)),
                    (label(language, "cancel"), A::CENTER_CENTER, pos2(310., 411.)),
                    (label(language, "save"), A::CENTER_CENTER, pos2(438., 411.)),
                ] {
                    let bounds = output
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            Shape::Text(t) if t.galley.text() == caption => {
                                Some(Rect::from_min_size(t.pos, t.galley.size()))
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| panic!("missing {caption}"));
                    let actual = anchor.pos_in_rect(&bounds);
                    assert!(
                        actual.distance(expected) < 2.0,
                        "{caption} at {scale}x: {actual:?}, expected {expected:?}"
                    );
                }
                output.drop_without_applying_deltas();
                assert_eq!(state.draft, draft);
            }
        }
    }
}
