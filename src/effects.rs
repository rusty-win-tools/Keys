use crate::design::{Design, Effect};
use pulse_ui::{Palette, egui::*};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Display {
    pulses: Vec<(Instant, f32)>,
    next: f32,
}

impl Display {
    pub fn tap(&mut self) {
        if self.pulses.len() == 12 {
            self.pulses.remove(0);
        }
        self.next = (self.next + 0.618).fract();
        self.pulses.push((Instant::now(), 0.12 + 0.76 * self.next));
    }

    pub fn paint(&mut self, ui: &mut Ui, t: Palette, design: Design, reduced: bool) {
        if design.effect == Effect::Off {
            self.pulses.clear();
            return;
        }
        let span = Duration::from_millis(design.trail as u64);
        let now = Instant::now();
        self.pulses.retain(|(at, _)| now.duration_since(*at) < span);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::hover());
        let p = ui.painter_at(rect);
        let ink = t.series[design.color];
        let power = design.strength as f32 / 100.;
        let y = rect.center().y;
        let x = |part| rect.left() + rect.width() * part;
        p.rect_filled(rect, 10, t.surface);
        if reduced {
            let active = self.pulses.last().map(|(at, _)| now.duration_since(*at));
            let label = if let Some(age) = active {
                ui.ctx().request_repaint_after(span.saturating_sub(age));
                p.rect_filled(
                    rect.shrink(4.),
                    8,
                    t.surface.lerp_to_gamma(ink, 0.25 * power),
                );
                "Input"
            } else {
                "Ready"
            };
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                pulse_ui::bold(16.),
                ink,
            );
            return;
        }
        let pulses = || {
            self.pulses.iter().map(|(at, center)| {
                (
                    now.duration_since(*at).as_secs_f32() / span.as_secs_f32(),
                    *center,
                )
            })
        };
        match design.effect {
            Effect::Rings => {
                for i in 0..25 {
                    p.circle_filled(pos2(x((i as f32 + 1.) / 26.), y), 1.8, t.line);
                }
                for (age, at) in pulses() {
                    let center = pos2(x(at), y);
                    let color = ink.gamma_multiply(power * (1. - age));
                    p.circle_filled(center, 8. - age * 6., color);
                    p.circle_stroke(center, 10. + age * 34., Stroke::new(2_f32, color));
                    p.circle_stroke(center, 8. + age * 18., Stroke::new(1_f32, color));
                }
            }
            Effect::Bars => {
                let count = (rect.width() / 11.).max(1.) as usize;
                for index in 0..count {
                    let pos = (index as f32 + 0.5) / count as f32;
                    let level = pulses()
                        .map(|(age, at)| {
                            let distance = ((pos - at).abs() - 0.25 * age).abs();
                            (-15. * distance).exp() * (1. - age)
                        })
                        .fold(0., f32::max);
                    let size = vec2(6., 6. + 76. * level * power);
                    let color = t.line.lerp_to_gamma(ink, 0.25 + 0.75 * level);
                    p.rect_filled(Rect::from_center_size(pos2(x(pos), y), size), 3, color);
                }
            }
            Effect::Ribbon => {
                for phase in [-1., 1.] {
                    let line = (0..=128)
                        .map(|i| {
                            let pos = i as f32 / 128.;
                            let wave = pulses()
                                .map(|(age, at)| {
                                    let distance = (pos - at).abs();
                                    (distance * 42. - age * 8.).cos()
                                        * (-4. * distance).exp()
                                        * (1. - age)
                                })
                                .sum::<f32>();
                            let offset = 5. * (pos * 12.).sin() + wave.tanh() * power * 38.;
                            pos2(x(pos), y + phase * offset)
                        })
                        .collect();
                    let color = if phase > 0. {
                        ink
                    } else {
                        ink.gamma_multiply(0.45)
                    };
                    p.add(Shape::line(line, Stroke::new(2_f32, color)));
                }
            }
            Effect::Off => {}
        }
        if !self.pulses.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
    }
}
