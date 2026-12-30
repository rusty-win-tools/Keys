#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod design;
mod effects;
mod output;
mod synth;

use design::{Effect, Profile, Settings};
use effects::Display;
use output::Output;
use pulse_ui::{self as ui, Shell, eframe, egui::*};
use std::time::{Duration, Instant};
use synth::Stroke as Hit;

const PAGES: &[(&str, &str)] = &[
    ("\u{e790}", "Studio"),
    ("\u{e70f}", "Writing pad"),
    ("\u{e8b7}", "Presets"),
];
const FILE: &str = "settings.json";
const PAD: &str = "writing-pad";
const LIMIT: usize = 32_768;

fn main() {
    ui::run("Keys", |cc, shell| App::new(shell, &cc.egui_ctx));
}

enum Dialog {
    Save {
        name: String,
        error: String,
        focus: bool,
    },
    Replace(usize),
    Delete(usize),
    Clear,
    ResetFile,
}

struct App {
    shell: Shell,
    page: usize,
    visuals_tab: bool,
    settings: Settings,
    system_reduced: bool,
    dialog: Option<Dialog>,
    load_error: Option<String>,
    save_error: Option<String>,
    save_due: Option<Instant>,
    pad: String,
    display: Display,
    output: Output,
    audio_error: Option<String>,
}

impl App {
    fn new(shell: Shell, ctx: &Context) -> Self {
        let (settings, load_error) = match Settings::load(&shell.dir.join(FILE)) {
            Ok(settings) => (settings, None),
            Err(e) => (
                Settings {
                    muted: true,
                    ..Default::default()
                },
                Some(e.to_string()),
            ),
        };
        Self {
            shell,
            settings,
            load_error,
            page: 0,
            visuals_tab: false,
            system_reduced: output::animations_disabled(),
            dialog: None,
            save_error: None,
            save_due: None,
            pad: String::new(),
            display: Display::default(),
            output: Output::new(ctx),
            audio_error: None,
        }
    }

    fn persist(&mut self) {
        self.save_due = None;
        if self.load_error.is_none() {
            self.save_error = self
                .settings
                .save(&self.shell.dir.join(FILE))
                .err()
                .map(|e| e.to_string());
        }
    }

    fn save_as(&mut self) {
        self.dialog = Some(Dialog::Save {
            name: String::new(),
            error: String::new(),
            focus: true,
        });
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if self.dialog.is_some() {
            return;
        }
        let ctrl = |key| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
        for (page, key) in [Key::Num1, Key::Num2, Key::Num3].into_iter().enumerate() {
            if ctrl(key) {
                self.page = page;
            }
        }
        if ctrl(Key::M) {
            self.settings.muted = !self.settings.muted;
        }
        if ctrl(Key::L) {
            self.page = 1;
            ctx.memory_mut(|m| m.request_focus(Id::new(PAD)));
        }
        if ctrl(Key::S) {
            self.save_as();
        }
    }

    fn strike(&mut self, ctx: &Context, hit: Hit) {
        let design = self.settings.design;
        if design.effect != Effect::Off {
            self.display.tap();
            ctx.request_repaint();
        }
        if hit.audible(design, self.settings.muted) && self.audio_error.is_none() {
            self.output.hit(design, hit);
        }
    }

    fn heading(&mut self, u: &mut Ui) {
        let t = self.shell.t;
        ui::header(u, PAGES[self.page].1, |u| {
            if ui::primary(u, t, "Save preset")
                .on_hover_text("Ctrl+S")
                .clicked()
            {
                self.save_as();
            }
            if self.system_reduced {
                u.label(ui::small(t, "Windows: reduced motion"));
            } else {
                u.checkbox(&mut self.settings.reduced, "Reduce motion");
            }
            u.checkbox(&mut self.settings.muted, "Mute")
                .on_hover_text("Ctrl+M");
        });
        if let Some(error) = &self.load_error {
            u.horizontal_wrapped(|u| {
                u.colored_label(
                    t.warning,
                    format!("Temporary settings only. Cannot load {FILE}: {error}"),
                );
                if u.button("Enable saving…").clicked() {
                    self.dialog = Some(Dialog::ResetFile);
                }
            });
        }
        if let Some(error) = &self.save_error {
            let message = format!("Changes not saved: {error}");
            u.horizontal_wrapped(|u| {
                u.colored_label(t.warning, message);
                if u.button("Retry save").clicked() {
                    self.persist();
                }
            });
        }
        if let Some(error) = &self.audio_error {
            let message = format!("Check your Windows sound output. {error}");
            u.horizontal_wrapped(|u| {
                u.colored_label(t.warning, message);
                if u.button("Retry on next tap").clicked() {
                    self.audio_error = None;
                }
            });
        }
    }

    fn pad(&mut self, u: &mut Ui, height: f32) {
        let t = self.shell.t;
        let design = self.settings.design;
        ui::panel(u, t, |u| {
            u.horizontal(|u| {
                u.label(ui::section(if self.page == 0 {
                    "Test pad"
                } else {
                    design.profile.name()
                }));
                let level = if self.settings.muted {
                    "Muted".into()
                } else {
                    format!("{}%", design.volume)
                };
                ui::badge(u, t, &level);
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    if u.add_enabled(!self.pad.is_empty(), Button::new("Clear…"))
                        .clicked()
                    {
                        self.dialog = Some(Dialog::Clear);
                    }
                });
            });
            self.display
                .paint(u, t, design, self.settings.reduced || self.system_reduced);
            let text_height = height.max(146.);
            Frame::NONE
                .fill(t.base)
                .corner_radius(8)
                .inner_margin(12)
                .show(u, |u| {
                    ScrollArea::vertical()
                        .id_salt(PAD)
                        .min_scrolled_height(text_height)
                        .max_height(text_height)
                        .auto_shrink([false, false])
                        .show(u, |u| {
                            let edit = u.add(
                                TextEdit::multiline(&mut self.pad)
                                    .id(Id::new(PAD))
                                    .hint_text("Type here to try your design…")
                                    .font(FontId::proportional(18.))
                                    .frame(false)
                                    .char_limit(LIMIT)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(1)
                                    .min_size(vec2(u.available_width(), text_height)),
                            );
                            if edit.changed() && edit.has_focus() && self.dialog.is_none() {
                                let hits = u.input(|i| pad_hits(i.focused, &i.events));
                                for hit in hits {
                                    self.strike(u.ctx(), hit);
                                }
                            }
                        });
                });
            let chars = self.pad.chars().count();
            u.horizontal_wrapped(|u| {
                u.label(ui::small(t, "Not saved • Copy before closing."));
                if chars == LIMIT {
                    u.colored_label(t.warning, "Character limit reached");
                } else {
                    u.label(ui::small(t, format!("{chars} / {LIMIT}")));
                }
            });
            if self.page == 0 {
                u.separator();
                u.horizontal_wrapped(|u| {
                    for (label, hit) in [
                        ("Tap", Hit::Tap),
                        ("Space", Hit::Space),
                        ("Enter", Hit::Return),
                        ("Erase", Hit::Erase),
                    ] {
                        if u.button(label)
                            .on_hover_text("Try without changing the pad")
                            .clicked()
                        {
                            self.strike(u.ctx(), hit);
                        }
                    }
                });
            }
        });
    }

    fn controls(&mut self, u: &mut Ui) {
        let t = self.shell.t;
        ui::panel(u, t, |u| {
            u.spacing_mut().slider_width = u.available_width() - 88.;
            u.horizontal(|u| {
                u.selectable_value(&mut self.visuals_tab, false, "Sound");
                u.selectable_value(&mut self.visuals_tab, true, "Visuals");
            });
            u.separator();
            let d = &mut self.settings.design;
            if !self.visuals_tab {
                u.label(ui::section("Voice"));
                ComboBox::from_id_salt("voice")
                    .width(u.available_width())
                    .selected_text(d.profile.name())
                    .show_ui(u, |u| {
                        for p in Profile::ALL {
                            u.selectable_value(&mut d.profile, p, p.name());
                        }
                    });
                u.label(ui::small(t, d.profile.character()));
                u.label("Master volume");
                u.add(Slider::new(&mut d.volume, 0..=100).suffix("%"));
                u.label("Space, Enter & erase level");
                u.add(Slider::new(&mut d.accents, 0..=100).suffix("%"));
                u.label("Pitch");
                u.add(Slider::new(&mut d.pitch, -8..=8).suffix(" st"));
                u.label("Release");
                u.add(Slider::new(&mut d.release, 40..=180).suffix("%"));
            } else {
                u.label(ui::section("Stroke effect"));
                ComboBox::from_id_salt("visual")
                    .width(u.available_width())
                    .selected_text(d.effect.name())
                    .show_ui(u, |u| {
                        for e in [Effect::Rings, Effect::Bars, Effect::Ribbon, Effect::Off] {
                            u.selectable_value(&mut d.effect, e, e.name());
                        }
                    });
                u.add_enabled_ui(d.effect != Effect::Off, |u| {
                    u.label("Color");
                    u.horizontal_wrapped(|u| {
                        u.spacing_mut().item_spacing.x = 5.;
                        u.spacing_mut().interact_size.x = 28.;
                        for (i, name) in ["Jade", "Iris", "Sky", "Amber", "Rose", "Teal"]
                            .iter()
                            .enumerate()
                        {
                            let current = d.color == i;
                            let swatch = Button::new(if current {
                                RichText::new("•").color(t.contrast)
                            } else {
                                RichText::new("")
                            })
                            .fill(t.series[i])
                            .stroke(Stroke::new(if current { 2_f32 } else { 0_f32 }, t.ink));
                            if u.add_sized([30., 30.], swatch)
                                .on_hover_text(*name)
                                .clicked()
                            {
                                d.color = i;
                            }
                        }
                    });
                    u.label("Intensity");
                    u.add(Slider::new(&mut d.strength, 10..=100).suffix("%"));
                    u.label("Trail length");
                    u.add(
                        Slider::new(&mut d.trail, 180..=1200)
                            .suffix(" ms")
                            .step_by(10.),
                    );
                });
                u.label(ui::small(
                    t,
                    "Reduced motion swaps all animations for a stationary input indicator.",
                ));
            }
        });
    }

    fn presets(&mut self, u: &mut Ui) {
        let t = self.shell.t;
        u.label(ui::small(t, "Presets include sound and visual controls. Applying one never changes Mute or Reduce motion."));
        if self.settings.presets.is_empty() {
            ui::empty(
                u,
                t,
                "\u{e8b7}",
                "Keep a design",
                "Adjust Studio, then use Save preset (Ctrl+S). Pad text is never included.",
            );
        }
        for (index, preset) in self.settings.presets.iter().enumerate() {
            u.push_id(index, |u| {
                ui::panel(u, t, |u| {
                    let d = preset.design;
                    u.add(Label::new(ui::section(&preset.name)).truncate())
                        .on_hover_text(&preset.name);
                    u.horizontal_wrapped(|u| {
                        u.label(ui::small(
                            t,
                            format!(
                                "{}  •  {}%  •  {}",
                                d.profile.name(),
                                d.volume,
                                d.effect.name()
                            ),
                        ));
                        if d == self.settings.design {
                            ui::badge(u, t, "Current");
                        }
                        if ui::primary(u, t, "Apply").clicked() {
                            self.settings.design = d;
                            self.display = Display::default();
                            self.output.hush();
                            self.page = 0;
                        }
                        if u.button("Replace…").clicked() {
                            self.dialog = Some(Dialog::Replace(index));
                        }
                        if u.button("Delete…").clicked() {
                            self.dialog = Some(Dialog::Delete(index));
                        }
                    });
                })
            });
        }
    }

    fn dialog(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let (title, confirm) = match dialog {
            Dialog::Clear => ("Clear writing pad?", "Clear"),
            Dialog::Save { .. } => ("Save preset", "Save"),
            Dialog::Replace(_) => ("Replace preset?", "Replace"),
            Dialog::Delete(_) => ("Delete preset?", "Delete"),
            Dialog::ResetFile => ("Replace settings file?", "Replace"),
        };
        let t = self.shell.t;
        let close = ui::dialog(ctx, t, title, |u| {
            let mut submit = false;
            match &mut dialog {
                Dialog::Save { name, error, focus } => {
                    let edit = u.add(
                        TextEdit::singleline(name)
                            .char_limit(40)
                            .hint_text("Preset name")
                            .desired_width(f32::INFINITY),
                    );
                    if std::mem::take(focus) {
                        edit.request_focus();
                    }
                    submit = edit.lost_focus() && u.input(|i| i.key_pressed(Key::Enter));
                    if !error.is_empty() {
                        u.colored_label(t.warning, &*error);
                    }
                    u.label(ui::small(t, "Saves this design only, not your writing."));
                }
                Dialog::Clear => {
                    u.label("This removes the text and the pad’s undo history.");
                }
                Dialog::Replace(i) => {
                    u.label(format!(
                        "Save the current design over “{}”?",
                        self.settings.presets[*i].name
                    ));
                }
                Dialog::Delete(i) => {
                    u.label(format!(
                        "Remove “{}”? Your current design will not change.",
                        self.settings.presets[*i].name
                    ));
                }
                Dialog::ResetFile => {
                    u.label("This replaces the unreadable file with this session’s settings. Back up the existing file first if you need it.");
                }
            }
            let cancel = u
                .horizontal(|u| {
                    submit |= ui::primary(u, t, confirm).clicked();
                    u.button("Cancel").clicked()
                })
                .inner;
            if !submit {
                return cancel;
            }
            match &mut dialog {
                Dialog::Clear => {
                    self.pad = String::new();
                    text_edit::TextEditState::default().store(ctx, Id::new(PAD));
                    self.display = Display::default();
                    return true;
                }
                Dialog::Save { name, error, .. } => {
                    if let Err(e) = self.settings.add(name) {
                        *error = e.to_string();
                        return false;
                    }
                }
                Dialog::Replace(i) => self.settings.presets[*i].design = self.settings.design,
                Dialog::Delete(i) => {
                    self.settings.presets.remove(*i);
                }
                Dialog::ResetFile => self.load_error = None,
            }
            self.persist();
            true
        });
        if !close {
            self.dialog = Some(dialog)
        }
    }
}

fn pad_hits(active: bool, events: &[Event]) -> Vec<Hit> {
    if !active {
        return Vec::new();
    }
    events
        .iter()
        .filter_map(|event| match event {
            Event::Text(text) | Event::Ime(ImeEvent::Commit(text)) if !text.is_empty() => {
                Some(if text == " " { Hit::Space } else { Hit::Tap })
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => match key {
                Key::Enter => Some(Hit::Return),
                Key::Delete | Key::Backspace => Some(Hit::Erase),
                _ => None,
            },
            _ => None,
        })
        .take(8)
        .collect()
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(status) = self.output.status() {
            self.audio_error = status.err();
        }
        let previous = (
            self.settings.design,
            self.settings.muted,
            self.settings.reduced,
        );
        self.shortcuts(ctx);
        self.shell.nav(
            ctx,
            &mut self.page,
            PAGES,
            "Ctrl+L   Focus pad\nCtrl+M   Mute\nCtrl+S    Save preset",
        );
        ui::body(self.shell.t).show(ctx, |u| {
            self.heading(u);
            let height = u.available_height();
            let display_height = if self.settings.design.effect == Effect::Off {
                0.
            } else {
                104.
            };
            ScrollArea::vertical()
                .id_salt(("page", self.page))
                .show(u, |u| match self.page {
                    0 => {
                        let width = u.available_width();
                        let controls = (width * 0.38).clamp(280., 368.);
                        u.horizontal_top(|u| {
                            u.allocate_ui_with_layout(
                                vec2(width - controls - 12., 0.),
                                Layout::top_down(Align::Min),
                                |u| {
                                    self.pad(u, height - display_height - 228.);
                                },
                            );
                            u.allocate_ui_with_layout(
                                vec2(controls, 0.),
                                Layout::top_down(Align::Min),
                                |u| self.controls(u),
                            );
                        });
                    }
                    1 => self.pad(u, height - display_height - 156.),
                    _ => self.presets(u),
                });
        });
        self.dialog(ctx);
        if previous
            != (
                self.settings.design,
                self.settings.muted,
                self.settings.reduced,
            )
        {
            if self.settings.muted || self.settings.design.volume == 0 {
                self.output.hush();
            }
            self.save_due = Some(Instant::now() + Duration::from_millis(400));
        }
        if let Some(due) = self.save_due {
            let wait = due.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                self.persist();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        self.shell.finish(ctx);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.output.hush();
        if self.save_due.is_some() {
            self.persist();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_edits_produce_abstract_hits_not_paste_shortcuts_or_double_keys() {
        let key = |key, modifiers| Event::Key {
            key,
            modifiers,
            physical_key: None,
            pressed: true,
            repeat: false,
        };
        let events = [
            key(Key::Space, Modifiers::NONE),
            Event::Text(" ".into()),
            Event::Text("ñ".into()),
            Event::Paste("paste".into()),
            Event::Ime(ImeEvent::Commit("文".into())),
            key(Key::Backspace, Modifiers::CTRL),
            key(Key::Enter, Modifiers::NONE),
            key(Key::ArrowUp, Modifiers::NONE),
        ];
        assert!(pad_hits(false, &events).is_empty());
        assert_eq!(
            pad_hits(true, &events),
            [Hit::Space, Hit::Tap, Hit::Tap, Hit::Return]
        );
    }
}
