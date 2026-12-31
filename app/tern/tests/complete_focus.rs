//! The shell completion popover belongs to the pane that asked: a surface
//! that opens over the pane and takes the keyboard closes it, and keeps the
//! keyboard.

use stencil_harness::{Session, Viewport};
use tern::view::Tern;

/// Runs control line `line`; panics on an error.
fn run(session: &mut Session<Tern>, line: &str) {
	let (result, _) = session.control(line);
	result.unwrap_or_else(|e| panic!("{line}: {e}"));
}

#[test]
fn a_surface_taking_the_keyboard_closes_shell_completions() {
	let dir = tempfile::tempdir().expect("shots");
	let mut session = Session::<Tern>::new(Vec::new()).expect("a GPU and a boot");
	let viewport = Viewport { width: 1280.0, height: 800.0, scale: 1.0 };
	for (surface, field) in [("prefs general", "Settings"), ("palette", "the palette")] {
		session
			.open("complete-focus", dir.path().to_path_buf(), viewport, false, "")
			.expect("tern boots");
		// The account's own shell may be one that only exits.
		if cfg!(unix) {
			session.app().session.settings.shell = String::from("/bin/sh");
		}
		for line in ["ready", r#"feed "goldens/fixtures/complete.txt""#, "completing"] {
			run(&mut session, line);
		}
		let ui = &session.app().ui;
		let list = ui.query_all("#cmp").expect("selector")[0];
		let within = |ui: &stencil_ui::Document| {
			ui.focused()
				.map(|focus| ui.inclusive_ancestors(focus).any(|a| a == list))
		};
		assert_eq!(within(ui), Some(true), "the list filters what is typed");
		run(&mut session, surface);
		run(&mut session, "wait 300");
		let ui = &session.app().ui;
		assert!(ui.node(list).attr("hidden".into()).is_some(), "the list stays over {field}");
		assert_eq!(within(ui), Some(false), "{field} lost the keyboard");
	}
}
