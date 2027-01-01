//! Render with the normal messaging UI, without screenshot flags, a forced
//! portrait pose or the example application's continuous repaint loop.
use crate::{MessagingUi, State, design};
use egui::{Context, FullOutput, Mesh, Pos2, RawInput, Rect, Shape, vec2};
use model::Id;

fn dialog() -> State {
	let mut state = test_support::demo_state();
	let _ = state.select(Id(22));
	test_support::load_page(&mut state, None);
	state.demo = false;
	assert!(state.timeline.iter().count() > 20);
	state
}

fn frame(ctx: &Context, view: &mut MessagingUi, state: &mut State, time: f64) -> FullOutput {
	ctx.run_ui(
		RawInput {
			focused: true,
			screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 860.))),
			time: Some(time),
			..Default::default()
		},
		|ui| {
			view.show(ui, state);
		},
	)
}

// Keep only meshes that can paint the conversation, excluding small glyphs,
// buttons and fully transparent geometry. The particular particle tessellation
// is intentionally not hard-coded here.
fn chat_meshes(output: &FullOutput) -> impl Iterator<Item = &Mesh> {
	output.shapes.iter().filter_map(|s| {
		let Shape::Mesh(m) = &s.shape else {
			return None;
		};
		let clip = s.clip_rect;
		(clip.width() > 400.
			&& clip.height() > 250.
			&& m.vertices.len() > 64
			&& m.vertices
				.iter()
				.any(|v| v.color.a() > 32 && clip.contains(v.pos)))
		.then_some(m.as_ref())
	})
}

#[test]
fn selected_chat_effects_move_in_the_normal_client() {
	for (preset, effect, compact) in [
		(13, 6, false),
		(14, 6, false),
		(15, 5, false),
		(12, 2, false),
		(13, 6, true),
	] {
		let ctx = Context::default();
		let mut state = dialog();
		let mut view = MessagingUi::default();
		view.apply_collection(preset, &ctx);
		view.reading_preferences.compact_messages = compact;
		assert_eq!(view.scene.unwrap()[2], effect);
		// Let panels and wrapping settle before comparing geometry.
		for time in [0., 0.2, 0.5] {
			frame(&ctx, &mut view, &mut state, time).drop_without_applying_deltas();
		}
		let first = frame(&ctx, &mut view, &mut state, 0.6);
		let next = frame(&ctx, &mut view, &mut state, 0.65);
		view.scene.as_mut().unwrap()[2] = 0;
		let off = frame(&ctx, &mut view, &mut state, 0.7);
		// A moving wallpaper alone must not pass: the same mesh topology
		// must disappear when only the chat effect is switched off.
		let moved = chat_meshes(&first).any(|a| {
			!chat_meshes(&off).any(|m| m.indices == a.indices)
				&& chat_meshes(&next).any(|b| {
					a.indices == b.indices
						&& a.vertices
							.iter()
							.zip(&b.vertices)
							.any(|(u, v)| u.color.a() > 32 && u.pos.distance(v.pos) > 0.1)
				})
		});
		for out in [first, next, off] {
			out.drop_without_applying_deltas();
		}
		assert!(
			moved,
			"preset {preset}, compact={compact} did not animate its chat effect"
		);
	}
}

fn texture(ctx: &Context, out: FullOutput, name: &str) -> Option<egui::ImageData> {
	let manager = ctx.tex_manager();
	let image = manager
		.read()
		.allocated()
		.filter(|(_, meta)| meta.name == name)
		.find_map(|(id, _)| out.textures_delta.set.get(id)?.last())
		.map(|delta| delta.image.clone());
	out.drop_without_applying_deltas();
	image
}

#[test]
fn opening_mio_advances_the_actual_portrait_texture() {
	let portrait = |ctx: &Context, out| texture(ctx, out, "mio-3d");
	let ctx = Context::default();
	let mut state = dialog();
	let mut view = MessagingUi::default();
	view.apply_collection(14, &ctx);
	view.mio_open = true;
	frame(&ctx, &mut view, &mut state, 0.).drop_without_applying_deltas();
	let start = portrait(&ctx, frame(&ctx, &mut view, &mut state, 0.15)).expect("visible portrait");
	let next = portrait(&ctx, frame(&ctx, &mut view, &mut state, 0.55)).expect("updated portrait");
	assert!(start != next, "Mio stayed on the same frame");
	design::set_reduced_motion(&ctx, true);
	frame(&ctx, &mut view, &mut state, 0.7).drop_without_applying_deltas();
	assert!(portrait(&ctx, frame(&ctx, &mut view, &mut state, 1.1)).is_none());
}

#[test]
fn docked_mio_uses_distinct_frames_without_preview_flags() {
	let ctx = Context::default();
	let mut view = MessagingUi::default();
	let mut dock = |time| {
		let output = ctx.run_ui(
			RawInput {
				focused: true,
				time: Some(time),
				..Default::default()
			},
			|ui| {
				let (_, rect) = ui.allocate_space(vec2(48., 48.));
				view.mio_button(ui, rect);
			},
		);
		texture(&ctx, output, "mio-button")
	};
	let first = dock(0.1).expect("first dock frame");
	let next = dock(1.3).expect("updated dock frame");
	assert!(first != next);
	design::set_reduced_motion(&ctx, true);
	assert!(dock(1.5).is_some());
	assert!(dock(1.9).is_none());
}

#[test]
fn legacy_vitrail_can_enable_motion_and_keep_the_same_wallpaper() {
	let ctx = Context::default();
	let mut view = MessagingUi::default();
	view.scene = Some([13, 93, 0, 52, 44, 1, 1, 24, 1, 1, 1]);
	view.mio_settings = Some([1, 100, 7, 1, 0]);
	view.reduce_motion = model::ReduceMotion::System;
	view.sync_motion(&ctx, true);
	assert!(crate::motion::reduced(&ctx));
	view.enable_live_motion(&ctx);
	view.sync_motion(&ctx, true);
	assert!(!crate::motion::reduced(&ctx));
	assert_eq!(view.scene, Some([13, 93, 6, 52, 44, 1, 1, 24, 1, 1, 1]));
	assert_eq!(view.mio_settings, Some([1, 100, 7, 1, 1]));
	view.apply_collection(15, &ctx);
	assert_eq!(view.scene.unwrap()[2..5], [6, 52, 44]);
	view.scene.as_mut().unwrap()[2] = 0;
	view.apply_collection(14, &ctx);
	assert_eq!(view.scene.unwrap()[2], 0);
}

#[test]
fn preset_weather_only_tracks_collection_until_personalized() {
	let ctx = Context::default();
	let mut view = MessagingUi::default();
	view.apply_collection(13, &ctx);
	assert_eq!(view.scene.unwrap()[2], 6);
	view.apply_collection(15, &ctx);
	assert_eq!(view.scene.unwrap()[2], 5);
	view.custom_weather = None;
	view.scene = Some([13, 93, 6, 52, 44, 1, 1, 24, 1, 1, 1]);
	view.apply_collection(15, &ctx);
	assert_eq!(view.scene.unwrap()[2], 6);
	assert_eq!(view.custom_weather, Some(true));
}

#[test]
fn visible_wallpapers_move_without_focus_and_respect_reduced_motion() {
	for preset in [13, 14, 15] {
		let ctx = Context::default();
		let mut view = MessagingUi::default();
		view.apply_collection(preset, &ctx);
		view.scene.as_mut().unwrap()[2] = 0;
		view.sync_backdrop();
		let draw = |time| {
			let output = ctx.run_ui(
				RawInput {
					focused: false,
					time: Some(time),
					screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 480.))),
					..Default::default()
				},
				|ui| {
					crate::scene::begin();
					crate::scene::wall(ui, ui.max_rect());
				},
			);
			let mut geometry = Vec::new();
			for shape in &output.shapes {
				if let Shape::Mesh(mesh) = &shape.shape {
					geometry.extend(mesh.vertices.iter().map(|v| (v.pos, v.uv, v.color)));
				}
			}
			output.drop_without_applying_deltas();
			geometry
		};
		let first = draw(0.2);
		assert!(!first.is_empty());
		assert!(first != draw(0.9), "stationary wallpaper {preset}");
		design::set_reduced_motion(&ctx, true);
		assert!(draw(1.2) == draw(1.9), "motion despite opt-out {preset}");
		design::set_reduced_motion(&ctx, false);
		let mut palette = crate::spectrum::get();
		palette.flow = 0;
		crate::spectrum::sync(palette);
		assert!(draw(2.2) == draw(2.9), "motion at zero speed {preset}");
	}
}
