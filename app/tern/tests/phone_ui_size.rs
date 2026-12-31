//! Settings › Appearance › UI font sizes the phone shell's chrome (the
//! drawer, the top bar, menus, sheets and Settings) on narrow screens, and
//! zooming the terminal's text leaves it.

#![cfg(desktop)]

use stencil_harness::{Session, Viewport};
use stencil_ui::gfx::Rect;
use tern::view::Tern;

/// A phone `width` wide with a split tab, after the control lines of `setup`.
fn phone(name: &str, width: f32, setup: &[&str]) -> (Session<Tern>, tempfile::TempDir) {
	let dir = tempfile::tempdir().expect("shots");
	let args = vec![String::from("--dir"), dir.path().to_string_lossy().into_owned()];
	let mut session = Session::<Tern>::new(args).expect("a GPU and a boot");
	let viewport = Viewport { width, height: 844.0, scale: 1.0 };
	session
		.open(name, dir.path().to_path_buf(), viewport, false, "")
		.expect("tern boots");
	let boot = ["phone", "home-indicator 34", "ready", "tab new", "ready", "split right", "ready"];
	run(&mut session, &boot);
	run(&mut session, setup);
	(session, dir)
}

fn run(session: &mut Session<Tern>, lines: &[&str]) {
	for line in lines {
		let (result, _) = session.control(line);
		result.unwrap_or_else(|e| panic!("{line}: {e}"));
	}
}

/// The boxes `selector` matches that are laid out, in window px.
fn boxes(session: &mut Session<Tern>, selector: &str) -> Vec<Rect> {
	let ui = &session.app().ui;
	let nodes = ui.query_all(selector).expect("selector");
	let boxes = nodes.into_iter().map(|n| ui.rect_now(n).raw());
	let shown: Vec<_> = boxes.filter(|r| r.w > 0.0 && r.h > 0.0).collect();
	assert!(!shown.is_empty(), "{selector} shows");
	shown
}

/// Every place the interface size reaches: the steps that show it, a line of
/// text there (its box is its line height) and what a finger presses.
const PLACES: [(&[&str], &str, &str); 5] = [
	(&["wait 300"], ".ph-t", "#tn-ph-top button"),
	(&["click .ph-menu", "wait 600"], ".dw-tab .dw-tt", ".dw-tab, .dw-smore, .dw-sadd, .dw-sn"),
	(
		&["click .dw-tab right", "wait 600"],
		"body > .pop[role=menu] .mi",
		"body > .pop[role=menu] .mi",
	),
	(
		&["key Escape", "wait 600", "key Escape", "wait 600", "click .ph-more", "wait 900"],
		".ps-sheet .ps-title",
		".ps-sheet .ps-done, .ps-sheet .ps-row",
	),
	(
		&["click .ps-done", "wait 900", "prefs", "wait 900"],
		".pf.sheet .pf-nav .nav-row .lbl",
		".pf.sheet .pf-nav .nav-row",
	),
];

/// Each place's line height, its targets checked against the screen's sides
/// and a finger's 44 px (a floating sheet draws a little under its size).
fn lines(session: &mut Session<Tern>, width: f32) -> Vec<f32> {
	let mut out = Vec::new();
	for (steps, text, targets) in PLACES {
		run(session, steps);
		out.push(boxes(session, text)[0].h);
		for r in boxes(session, targets) {
			assert!(r.h >= 41.5, "{targets}: a finger's height, not {r:?}");
			assert!(r.x >= -0.5 && r.right() <= width + 0.5, "{targets}: off a {width} screen: {r:?}");
		}
	}
	out
}

#[test]
fn the_ui_font_size_grows_the_phone_shell_on_the_screen() {
	for (width, grown) in [(390.0, 1.25), (320.0, 320.0 / 288.0)] {
		let (mut session, _dir) = phone("phone-ui-size", width, &["locale de", "ui-font-size 13"]);
		let small = lines(&mut session, width);
		let (mut session, _dir) = phone("phone-ui-size", width, &["locale de", "ui-font-size 22"]);
		let large = lines(&mut session, width);
		for ((small, large), (_, text, _)) in small.iter().zip(&large).zip(PLACES) {
			assert!((large / small - grown).abs() < 0.03, "{text} at {width}: {small} to {large}");
		}
	}
}

#[test]
fn a_grown_drawer_row_follows_the_finger_and_rests_on_its_actions() {
	let (mut session, _dir) = phone("phone-ui-swipe", 390.0, &["ui-font-size 22"]);
	run(&mut session, &["click .ph-menu", "wait 600"]);
	let row = |s: &mut Session<Tern>| boxes(s, ".dw-tab.ph-sw-row")[0];
	let at = row(&mut session);
	let (x, y) = (at.x + 250.0, at.y + at.h / 2.0);
	run(&mut session, &[&format!("touch down 1 {x} {y}")]);
	run(&mut session, &[&format!("touch move 1 {} {y} steps 8", x - 100.0), "wait 50"]);
	assert!((row(&mut session).x - (at.x - 100.0)).abs() < 1.0, "1:1 under the finger");
	run(&mut session, &[&format!("touch up 1 {} {y}", x - 100.0), "wait 900"]);
	let actions = boxes(&mut session, ".ph-sw-open > .ph-sw-acts")[0];
	let open = row(&mut session);
	assert!((open.right() - actions.x).abs() < 1.0, "{open:?} rests beside {actions:?}");
}

#[test]
fn zooming_the_terminal_leaves_the_phone_shell() {
	let bar = |s: &mut Session<Tern>| boxes(s, ".ph-t")[0].h;
	let sizes = |s: &mut Session<Tern>| {
		let settings = &s.app().session.settings;
		(settings.font_size, settings.ui_font_size)
	};
	// Never set apart: the shell keeps its drawn size.
	let (mut session, _dir) = phone("phone-ui-zoom", 390.0, &[]);
	let drawn = bar(&mut session);
	run(&mut session, &["pinch 195 420 1.5", "wait 300"]);
	assert!(sizes(&mut session).0 > 13);
	assert_eq!(bar(&mut session), drawn);

	// Set apart: a pinch, the sheet's stepper and its reset size the terminal.
	run(&mut session, &["font 13", "ui-font-size 16", "wait 300"]);
	let set = bar(&mut session);
	assert!(set > drawn);
	run(&mut session, &["pinch 195 420 1.5", "wait 300"]);
	let (font, ui) = sizes(&mut session);
	assert!(font > 13);
	assert_eq!((ui, bar(&mut session)), (Some(16), set));
	run(&mut session, &[
		"click .ph-more",
		"wait 900",
		"click \".ps-step-b:last-child\"",
		"wait 300",
	]);
	assert_eq!(sizes(&mut session), (font + 1, Some(16)));
	tern::view::zoom::step_font(session.app(), None);
	assert_eq!(sizes(&mut session), (13, Some(16)));
}
