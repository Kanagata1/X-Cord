use emath::{Rect, Vec2, vec2};

use crate::{InputOptions, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};

const SCROLL_ACTION_TIMEOUT: f64 = 0.150;

const RESTING_FINGER_TIMEOUT: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Static,

    Smoothing,

    InTouch,
}

#[derive(Clone, Debug)]
pub struct WheelState {
    pub status: Status,

    pub source: MouseWheelSource,

    pub modifiers: Modifiers,

    pub last_wheel_event: f64,

    pub unprocessed_wheel_delta: Vec2,

    pub smooth_wheel_delta: Vec2,
}

impl Default for WheelState {
    fn default() -> Self {
        Self {
            status: Status::Static,
            source: MouseWheelSource::Unknown,
            modifiers: Default::default(),
            last_wheel_event: f64::NEG_INFINITY,
            unprocessed_wheel_delta: Vec2::ZERO,
            smooth_wheel_delta: Vec2::ZERO,
        }
    }
}

impl WheelState {
    #[expect(clippy::too_many_arguments)]
    pub fn on_wheel_event(
        &mut self,
        viewport_rect: Rect,
        options: &InputOptions,
        time: f64,
        unit: MouseWheelUnit,
        delta: Vec2,
        phase: TouchPhase,
        source: MouseWheelSource,
        latest_modifiers: Modifiers,
    ) {
        if self.is_scroll_action_over(time) {
            // `after_events` only sees the timeout if a pass runs after it,
            // which is not the case if the app has been idle since the last scroll event.
            // Without this, an `InTouch` that never got its `TouchPhase::End`
            // would latch the modifiers of that old scroll action onto this new one.
            self.end_scroll_action();
        }

        self.last_wheel_event = time;
        self.source = source;
        match phase {
            crate::TouchPhase::Start => {
                self.status = Status::InTouch;
                self.modifiers = latest_modifiers;
            }
            crate::TouchPhase::Move => {
                match self.status {
                    Status::Static | Status::Smoothing => {
                        self.modifiers = latest_modifiers;
                        self.status = Status::Smoothing;
                    }
                    Status::InTouch => {
                        // If the user lets go of a modifier - ignore it.
                        // More kinematic scrolling may arrive.
                        // But if the users presses down new modifiers - heed it!
                        self.modifiers |= latest_modifiers;
                    }
                }

                let mut delta = match unit {
                    MouseWheelUnit::Point => delta,
                    MouseWheelUnit::Line => {
                        // A single wheel event never scrolls more than a page:
                        // a free-spinning wheel on macOS can report hundreds of lines in one
                        // event, sometimes against the spin.
                        let page = viewport_rect.size();
                        (options.line_scroll_speed * delta).clamp(-page, page)
                    }
                    MouseWheelUnit::Page => viewport_rect.height() * delta,
                };

                let is_horizontal = self
                    .modifiers
                    .matches_any(options.horizontal_scroll_modifier);
                let is_vertical = self.modifiers.matches_any(options.vertical_scroll_modifier);

                if is_horizontal && !is_vertical {
                    // Treat all scrolling as horizontal scrolling.
                    // Note: on Mac we already get horizontal scroll events when shift is down.
                    delta = vec2(delta.x + delta.y, 0.0);
                }
                if !is_horizontal && is_vertical {
                    // Treat all scrolling as vertical scrolling.
                    delta = vec2(0.0, delta.x + delta.y);
                }

                // Mouse wheels often go very large steps.
                // A single notch on a logitech mouse wheel connected to a Macbook returns 14.0 raw scroll delta.
                // So we smooth it out over several frames for a nicer user experience when scrolling in egui.
                // BUT: if the user is using a nice smooth mac trackpad, we don't add smoothing,
                // because it adds latency.
                // Nor for a wheel that reports points: that's a mouse with smooth scrolling in
                // its driver (e.g. Logitech Options+ on macOS), which already eased the delta.
                // Easing it again lags and, for big deltas, stutters.
                let is_smooth = self.status == Status::InTouch
                    || match unit {
                        MouseWheelUnit::Point => {
                            source == MouseWheelSource::Wheel || delta.length() < 8.0 // a bit arbitrary here
                        }
                        MouseWheelUnit::Line | MouseWheelUnit::Page => false,
                    };

                if is_smooth {
                    self.smooth_wheel_delta += delta;
                } else {
                    self.unprocessed_wheel_delta += delta;
                }
            }
            crate::TouchPhase::End | crate::TouchPhase::Cancel => {
                self.status = Status::Static;
                self.modifiers = Default::default();
                self.unprocessed_wheel_delta = Default::default();
                self.smooth_wheel_delta = Default::default();
            }
        }
    }

    pub fn after_events(&mut self, time: f64, dt: f32) {
        let t = crate::emath::exponential_smooth_factor(0.90, 0.1, dt); // reach _% in _ seconds. TODO(emilk): parameterize

        if self.unprocessed_wheel_delta != Vec2::ZERO {
            for d in 0..2 {
                if self.unprocessed_wheel_delta[d].abs() < 1.0 {
                    self.smooth_wheel_delta[d] += self.unprocessed_wheel_delta[d];
                    self.unprocessed_wheel_delta[d] = 0.0;
                } else {
                    let applied = t * self.unprocessed_wheel_delta[d];
                    self.smooth_wheel_delta[d] += applied;
                    self.unprocessed_wheel_delta[d] -= applied;
                }
            }
        }

        if self.smooth_wheel_delta == Vec2::ZERO && self.is_scroll_action_over(time) {
            self.end_scroll_action();
        }
    }

    fn is_scroll_action_over(&self, time: f64) -> bool {
        let timeout = if self.status == Status::InTouch && self.source == MouseWheelSource::Trackpad
        {
            RESTING_FINGER_TIMEOUT
        } else {
            SCROLL_ACTION_TIMEOUT
        };
        self.status != Status::Static && timeout < time - self.last_wheel_event
    }

    fn end_scroll_action(&mut self) {
        self.status = Status::Static;
        self.modifiers = Default::default();
    }

    pub fn is_scrolling(&self) -> bool {
        self.status != Status::Static
    }

    pub fn ui(&self, ui: &mut crate::Ui) {
        let Self {
            status,
            source,
            modifiers,
            last_wheel_event,
            unprocessed_wheel_delta,
            smooth_wheel_delta,
        } = self;

        let time = ui.input(|i| i.time);

        crate::Grid::new("ScrollState")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("status");
                ui.monospace(format!("{status:?}"));
                ui.end_row();

                ui.label("source");
                ui.monospace(format!("{source:?}"));
                ui.end_row();

                ui.label("modifiers");
                ui.monospace(format!("{modifiers:?}"));
                ui.end_row();

                ui.label("last_wheel_event");
                ui.monospace(format!("{:.1}s ago", time - *last_wheel_event));
                ui.end_row();

                ui.label("unprocessed_wheel_delta");
                ui.monospace(unprocessed_wheel_delta.to_string());
                ui.end_row();

                ui.label("smooth_wheel_delta");
                ui.monospace(smooth_wheel_delta.to_string());
                ui.end_row();
            });
    }
}

#[cfg(test)]
mod tests {
    use emath::{Pos2, Rect, Vec2, vec2};

    use crate::{
        Context, Event, Modifiers, MouseWheelSource, MouseWheelUnit, RawInput, TouchPhase,
    };

    fn wheel(phase: TouchPhase, modifiers: Modifiers) -> Event {
        wheel_from(phase, MouseWheelSource::Unknown, modifiers)
    }

    fn wheel_from(phase: TouchPhase, source: MouseWheelSource, modifiers: Modifiers) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -5.0),
            phase,
            source,
            modifiers,
        }
    }

    fn run_frame(ctx: &Context, time: f64, events: Vec<Event>) -> (Vec2, f32, bool) {
        run_frame_in(ctx, time, None, events)
    }

    fn run_frame_in(
        ctx: &Context,
        time: f64,
        screen_rect: Option<Rect>,
        events: Vec<Event>,
    ) -> (Vec2, f32, bool) {
        let input = RawInput {
            time: Some(time),
            screen_rect,
            events,
            ..Default::default()
        };
        let mut result = None;
        let output = ctx.run_ui(input, |ui| {
            // Only the first pass sees the events:
            if result.is_none() {
                result =
                    Some(ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.is_scrolling())));
            }
        });
        output.drop_without_applying_deltas();
        result.unwrap_or_default()
    }

    #[test]
    fn modifiers_should_not_stick_when_touch_phase_end_never_arrives() {
        let ctx = Context::default();

        let (scroll, zoom, _) = run_frame(
            &ctx,
            0.0,
            vec![
                wheel(TouchPhase::Start, Modifiers::COMMAND),
                wheel(TouchPhase::Move, Modifiers::COMMAND),
            ],
        );
        assert_eq!(scroll, Vec2::ZERO, "ctrl+scroll should not scroll");
        assert!(zoom != 1.0, "ctrl+scroll should zoom");

        // Let go of ctrl, and scroll again a while later.
        // No frame runs in-between, like in a reactive app that has been idle:
        let (scroll, zoom, _) =
            run_frame(&ctx, 1.0, vec![wheel(TouchPhase::Move, Modifiers::NONE)]);
        assert_eq!(zoom, 1.0, "scrolling without ctrl should not zoom");
        assert_eq!(
            scroll,
            vec2(0.0, -5.0),
            "scrolling without ctrl should scroll"
        );
    }

    #[test]
    fn scroll_action_should_end_when_touch_phase_end_never_arrives() {
        let ctx = Context::default();

        let (_, _, is_scrolling) = run_frame(
            &ctx,
            0.0,
            vec![
                wheel(TouchPhase::Start, Modifiers::NONE),
                wheel(TouchPhase::Move, Modifiers::NONE),
            ],
        );
        assert!(is_scrolling, "we just scrolled");

        // `is_scrolling` hides tooltips, so it must not stay `true` forever:
        let (_, _, is_scrolling) = run_frame(&ctx, 1.0, vec![]);
        assert!(
            !is_scrolling,
            "no scroll events for a second: the scroll action is over"
        );
    }

    #[test]
    fn modifiers_should_stick_until_touch_phase_end() {
        let ctx = Context::default();

        let (scroll, _, _) = run_frame(
            &ctx,
            0.0,
            vec![
                wheel(TouchPhase::Start, Modifiers::SHIFT),
                wheel(TouchPhase::Move, Modifiers::SHIFT),
            ],
        );
        assert_eq!(
            scroll,
            vec2(-5.0, 0.0),
            "shift+scroll should scroll horizontally"
        );

        // Let go of shift while the scroll events keep coming:
        let (scroll, _, is_scrolling) =
            run_frame(&ctx, 0.05, vec![wheel(TouchPhase::Move, Modifiers::NONE)]);
        assert_eq!(scroll, vec2(-5.0, 0.0), "should still scroll horizontally");
        assert!(is_scrolling, "the scroll action is still going");

        let (_, _, is_scrolling) =
            run_frame(&ctx, 0.1, vec![wheel(TouchPhase::End, Modifiers::NONE)]);
        assert!(!is_scrolling, "the scroll action ended");

        let (scroll, _, _) = run_frame(
            &ctx,
            0.2,
            vec![
                wheel(TouchPhase::Start, Modifiers::NONE),
                wheel(TouchPhase::Move, Modifiers::NONE),
            ],
        );
        assert_eq!(
            scroll,
            vec2(0.0, -5.0),
            "a new scroll action without shift is vertical"
        );
    }

    #[test]
    fn resting_fingers_keep_the_scroll_action_alive() {
        let ctx = Context::default();
        let finger = MouseWheelSource::Trackpad;

        run_frame(
            &ctx,
            0.0,
            vec![
                wheel_from(TouchPhase::Start, finger, Modifiers::NONE),
                wheel_from(TouchPhase::Move, finger, Modifiers::NONE),
            ],
        );

        let (_, _, is_scrolling) = run_frame(&ctx, 0.5, vec![]);
        assert!(is_scrolling, "fingers are resting on the trackpad");

        let (_, _, is_scrolling) = run_frame(&ctx, 1.5, vec![]);
        assert!(
            !is_scrolling,
            "but we give up eventually, in case the end got lost"
        );

        // Without a known finger source, the short timeout applies:
        run_frame(&ctx, 2.0, vec![wheel(TouchPhase::Start, Modifiers::NONE)]);
        let (_, _, is_scrolling) = run_frame(&ctx, 2.5, vec![]);
        assert!(!is_scrolling);
    }

    fn wheel_event(unit: MouseWheelUnit, delta: Vec2, source: MouseWheelSource) -> Event {
        Event::MouseWheel {
            unit,
            delta,
            phase: TouchPhase::Move,
            source,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn points_from_a_wheel_are_not_eased_again() {
        let delta = vec2(0.0, -300.0);

        let ctx = Context::default();
        let (scroll, _, _) = run_frame(
            &ctx,
            0.0,
            vec![wheel_event(
                MouseWheelUnit::Point,
                delta,
                MouseWheelSource::Wheel,
            )],
        );
        assert_eq!(scroll, delta, "all of it, at once");

        // A big point delta from an unknown source is still eased over a few frames:
        let ctx = Context::default();
        let (scroll, _, _) = run_frame(
            &ctx,
            0.0,
            vec![wheel_event(
                MouseWheelUnit::Point,
                delta,
                MouseWheelSource::Unknown,
            )],
        );
        assert!(
            delta.y < scroll.y && scroll.y < 0.0,
            "only part of it this frame: {scroll:?}"
        );
    }

    #[test]
    fn a_line_event_scrolls_at_most_a_page() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));

        // Scrolls `delta` lines in the first frame, and returns how far it scrolled in total.
        let scroll_lines = |delta: Vec2| {
            let ctx = Context::default();
            let mut total = Vec2::ZERO;
            for frame in 0..120 {
                let events = if frame == 0 {
                    vec![wheel_event(
                        MouseWheelUnit::Line,
                        delta,
                        MouseWheelSource::Wheel,
                    )]
                } else {
                    vec![]
                };
                total += run_frame_in(&ctx, f64::from(frame) / 60.0, Some(screen), events).0;
            }
            total
        };

        let total = scroll_lines(vec2(0.0, 1200.0));
        assert!(
            (total.y - 600.0).abs() < 1.0,
            "at most a screen height: {total:?}"
        );

        let total = scroll_lines(vec2(-1200.0, 0.0));
        assert!(
            (total.x + 800.0).abs() < 1.0,
            "at most a screen width: {total:?}"
        );

        let total = scroll_lines(vec2(0.0, -3.0));
        assert!(
            (total.y + 120.0).abs() < 1.0,
            "a normal notch is not capped: {total:?}"
        );
    }
}
