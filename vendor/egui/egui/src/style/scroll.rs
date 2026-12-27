
use crate::{
    Margin, Ui,
    emath::Rangef,
    widgets::{DragValue, Widget as _},
};

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct ScrollStyle {
    pub floating: bool,

    pub content_margin: Margin,

    pub bar_width: f32,

    pub handle_min_length: f32,

    pub bar_inner_margin: f32,

    pub bar_outer_margin: f32,

    pub floating_width: f32,

    pub floating_allocated_width: f32,

    pub foreground_color: bool,

    pub dormant_background_opacity: f32,

    pub active_background_opacity: f32,

    pub interact_background_opacity: f32,

    pub dormant_handle_opacity: f32,

    pub active_handle_opacity: f32,

    pub interact_handle_opacity: f32,

    pub fade: ScrollFadeStyle,

    pub kinetic: KineticScrollStyle,
}

impl Default for ScrollStyle {
    fn default() -> Self {
        Self::floating()
    }
}

impl ScrollStyle {
    pub fn solid() -> Self {
        Self {
            floating: false,
            content_margin: Margin::ZERO,
            bar_width: 6.0,
            handle_min_length: 12.0,
            bar_inner_margin: 4.0,
            bar_outer_margin: 0.0,
            floating_width: 2.0,
            floating_allocated_width: 0.0,

            foreground_color: false,

            dormant_background_opacity: 0.0,
            active_background_opacity: 0.4,
            interact_background_opacity: 0.7,

            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.6,
            interact_handle_opacity: 1.0,

            fade: Default::default(),
            kinetic: Default::default(),
        }
    }

    pub fn thin() -> Self {
        Self {
            floating: true,
            bar_width: 10.0,
            floating_allocated_width: 6.0,
            foreground_color: false,

            dormant_background_opacity: 1.0,
            dormant_handle_opacity: 1.0,

            active_background_opacity: 1.0,
            active_handle_opacity: 1.0,

            // Be translucent when expanded so we can see the content
            interact_background_opacity: 0.6,
            interact_handle_opacity: 0.6,

            ..Self::solid()
        }
    }

    pub fn floating() -> Self {
        Self {
            floating: true,
            bar_width: 10.0,
            foreground_color: true,
            floating_allocated_width: 0.0,
            dormant_background_opacity: 0.0,
            dormant_handle_opacity: 0.0,
            ..Self::solid()
        }
    }

    pub fn allocated_width(&self) -> f32 {
        if self.floating {
            self.floating_allocated_width
        } else {
            self.bar_inner_margin + self.bar_width + self.bar_outer_margin
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Presets:");
            ui.selectable_value(self, Self::solid(), "Solid");
            ui.selectable_value(self, Self::thin(), "Thin");
            ui.selectable_value(self, Self::floating(), "Floating");
        });

        ui.collapsing("Details", |ui| {
            self.details_ui(ui);
        });
    }

    pub fn details_ui(&mut self, ui: &mut Ui) {
        let Self {
            floating,

            content_margin,

            bar_width,
            handle_min_length,
            bar_inner_margin,
            bar_outer_margin,
            floating_width,
            floating_allocated_width,

            foreground_color,

            dormant_background_opacity,
            active_background_opacity,
            interact_background_opacity,
            dormant_handle_opacity,
            active_handle_opacity,
            interact_handle_opacity,

            fade,
            kinetic,
        } = self;

        ui.horizontal(|ui| {
            ui.label("Type:");
            ui.selectable_value(floating, false, "Solid");
            ui.selectable_value(floating, true, "Floating");
        });

        ui.horizontal(|ui| {
            ui.label("Content margin:");
            content_margin.ui(ui);
        });

        ui.horizontal(|ui| {
            ui.add(DragValue::new(bar_width).range(0.0..=32.0));
            ui.label("Full bar width");
        });
        if *floating {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(floating_width).range(0.0..=32.0));
                ui.label("Thin bar width");
            });
            ui.horizontal(|ui| {
                ui.add(DragValue::new(floating_allocated_width).range(0.0..=32.0));
                ui.label("Allocated width");
            });
        }

        ui.horizontal(|ui| {
            ui.add(DragValue::new(handle_min_length).range(0.0..=32.0));
            ui.label("Minimum handle length");
        });
        ui.horizontal(|ui| {
            ui.add(DragValue::new(bar_outer_margin).range(0.0..=32.0));
            ui.label("Outer margin");
        });

        ui.horizontal(|ui| {
            ui.label("Color:");
            ui.selectable_value(foreground_color, false, "Background");
            ui.selectable_value(foreground_color, true, "Foreground");
        });

        if *floating {
            crate::Grid::new("opacity").show(ui, |ui| {
                fn opacity_ui(ui: &mut Ui, opacity: &mut f32) {
                    ui.add(DragValue::new(opacity).speed(0.01).range(0.0..=1.0));
                }

                ui.label("Opacity");
                ui.label("Dormant");
                ui.label("Active");
                ui.label("Interacting");
                ui.end_row();

                ui.label("Background:");
                opacity_ui(ui, dormant_background_opacity);
                opacity_ui(ui, active_background_opacity);
                opacity_ui(ui, interact_background_opacity);
                ui.end_row();

                ui.label("Handle:");
                opacity_ui(ui, dormant_handle_opacity);
                opacity_ui(ui, active_handle_opacity);
                opacity_ui(ui, interact_handle_opacity);
                ui.end_row();
            });
        } else {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(bar_inner_margin).range(0.0..=32.0));
                ui.label("Inner margin");
            });
        }

        ui.separator();
        fade.ui(ui);

        ui.separator();
        kinetic.ui(ui);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct ScrollFadeStyle {
    pub strength: f32,

    pub size: f32,
}

impl Default for ScrollFadeStyle {
    fn default() -> Self {
        Self {
            strength: 0.5,
            size: 20.0,
        }
    }
}

impl ScrollFadeStyle {
    pub fn ui(&mut self, ui: &mut Ui) {
        let Self { strength, size } = self;

        ui.horizontal(|ui| {
            ui.add(DragValue::new(strength).speed(0.01).range(0.0..=1.0));
            ui.label("Fade strength");
        });

        if 0.0 < *strength {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(size).range(0.0..=64.0));
                ui.label("Fade size");
            });
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct KineticScrollStyle {
    pub decay_time: f32,

    pub stop_distance: f32,

    pub rubber_band: bool,
}

impl Default for KineticScrollStyle {
    fn default() -> Self {
        Self {
            decay_time: 0.5,
            stop_distance: 0.5,
            rubber_band: true,
        }
    }
}

impl KineticScrollStyle {
    pub fn coast_step(&self, velocity: &mut f32, dt: f32) -> Option<f32> {
        let remaining_distance = velocity.abs() * self.decay_time;
        if remaining_distance < self.stop_distance || !remaining_distance.is_finite() {
            *velocity = 0.0;
            return None;
        }

        let previous = *velocity;
        *velocity *= (-dt / self.decay_time).exp();
        // Integrate over the frame so the coast distance is independent of frame rate.
        Some(self.decay_time * (previous - *velocity))
    }

    pub fn decay_time_from_deceleration_rate_per_ms(rate: f32) -> f32 {
        -1.0 / (1000.0 * rate.ln())
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let Self {
            decay_time,
            stop_distance,
            rubber_band,
        } = self;

        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(decay_time)
                    .speed(0.01)
                    .range(0.0..=5.0)
                    .suffix(" s"),
            );
            ui.label("Kinetic scroll decay time")
                .on_hover_text("Velocity decays by a factor e every this many seconds.\nCoast distance = release velocity × decay time.");
        });

        if 0.0 < *decay_time {
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(stop_distance)
                        .speed(0.1)
                        .range(0.0..=16.0)
                        .suffix(" pt"),
                );
                ui.label("Kinetic scroll stop distance")
                    .on_hover_text("Stop when the remaining coast distance is shorter than this.");
            });
        }

        ui.checkbox(rubber_band, "Rubber-band past the edge")
            .on_hover_text("Let the user drag past the edge of the content, then spring back.");
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct ScrollAnimation {
    pub points_per_second: f32,

    pub duration: Rangef,
}

impl Default for ScrollAnimation {
    fn default() -> Self {
        Self {
            points_per_second: 1000.0,
            duration: Rangef::new(0.1, 0.3),
        }
    }
}

impl ScrollAnimation {
    pub fn new(points_per_second: f32, duration: Rangef) -> Self {
        Self {
            points_per_second,
            duration,
        }
    }

    pub fn none() -> Self {
        Self {
            points_per_second: f32::INFINITY,
            duration: Rangef::new(0.0, 0.0),
        }
    }

    pub fn duration(t: f32) -> Self {
        Self {
            points_per_second: f32::INFINITY,
            duration: Rangef::new(t, t),
        }
    }

    pub fn ui(&mut self, ui: &mut crate::Ui) {
        crate::Grid::new("scroll_animation").show(ui, |ui| {
            ui.label("Scroll animation:");
            ui.add(
                DragValue::new(&mut self.points_per_second)
                    .speed(100.0)
                    .range(0.0..=5000.0),
            );
            ui.label("points/second");
            ui.end_row();

            ui.label("Min duration:");
            ui.add(
                DragValue::new(&mut self.duration.min)
                    .speed(0.01)
                    .range(0.0..=self.duration.max),
            );
            ui.label("seconds");
            ui.end_row();

            ui.label("Max duration:");
            ui.add(
                DragValue::new(&mut self.duration.max)
                    .speed(0.01)
                    .range(0.0..=1.0),
            );
            ui.label("seconds");
            ui.end_row();
        });
    }
}
