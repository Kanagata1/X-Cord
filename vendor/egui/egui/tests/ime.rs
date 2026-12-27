use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, TextEdit, Vec2, pos2, vec2};

fn pass(ctx: &Context, text: &mut String, events: Vec<Event>) -> bool {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
            events,
            focused: true,
            ..Default::default()
        },
        |ui| {
            ui.add(TextEdit::singleline(text));
        },
    );
    output.textures_delta.clear(); // no renderer here to consume the font atlas
    output
        .platform_output
        .ime
        .is_some_and(|ime| ime.should_interrupt_composition)
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

#[test]
fn ime_is_interrupted_by_clicks_but_not_by_dragging() {
    let ctx = Context::default();
    let mut text = "hello world".to_owned();
    let inside = pos2(30.0, 15.0);
    let elsewhere = pos2(70.0, 15.0);

    pass(&ctx, &mut text, vec![]);

    assert!(
        pass(
            &ctx,
            &mut text,
            vec![
                Event::PointerMoved(inside),
                press(inside, true),
                press(inside, false),
            ],
        ),
        "focusing the TextEdit should interrupt IME composition"
    );

    assert!(
        pass(
            &ctx,
            &mut text,
            vec![
                Event::PointerMoved(elsewhere),
                press(elsewhere, true),
                press(elsewhere, false),
            ],
        ),
        "a new click inside the focused TextEdit moves the caret and should interrupt"
    );

    // Press (a new press may interrupt), then drag to select without releasing.
    pass(
        &ctx,
        &mut text,
        vec![Event::PointerMoved(inside), press(inside, true)],
    );
    let mut interrupted = false;
    for dx in 1..6 {
        let to = inside + Vec2::new(dx as f32 * 8.0, 0.0);
        interrupted |= pass(&ctx, &mut text, vec![Event::PointerMoved(to)]);
    }
    assert!(
        !interrupted,
        "IME composition was interrupted while dragging inside the focused TextEdit"
    );
    pass(
        &ctx,
        &mut text,
        vec![press(inside + Vec2::new(40.0, 0.0), false)],
    );
}
