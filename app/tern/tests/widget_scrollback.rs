//! Scrollback tracks the focused terminal, including where its viewport sits
//! inside a command view that hasn't pushed any rows into grid history.

use std::{fmt::Write as _, path::Path};

use stencil_harness::{Session, Viewport};
use tern::view::Tern;

fn run(session: &mut Session<Tern>, line: &str) {
	session
		.control(line)
		.0
		.unwrap_or_else(|err| panic!("{line}: {err}"));
}

fn feed(session: &mut Session<Tern>, file: &Path, text: &str) {
	std::fs::write(file, text).unwrap();
	run(session, &format!("feed {:?}", file.to_str().unwrap()));
}

fn visible_count(app: &Tern, selector: &str) -> Option<usize> {
	let node = *app.ui.query_all(selector).unwrap().first()?;
	app.ui
		.rendered(node)
		.then(|| app.ui.text_content(node).parse().unwrap())
}

#[test]
fn scrollback_tracks_command_view_output_and_focus() {
	let dir = tempfile::tempdir().unwrap();
	let mut session = Session::<Tern>::new(Vec::new()).unwrap();
	let viewport = Viewport { width: 1100.0, height: 640.0, scale: 1.0 };
	session
		.open("widget-scrollback", dir.path().join("shots"), viewport, false, "")
		.unwrap();
	for command in ["ready", "widgets set lines@rail", "split right", "ready"] {
		run(&mut session, command);
	}
	let file = dir.path().join("output.txt");
	let mut bytes = String::new();
	for n in 1..=80 {
		writeln!(bytes, "{n}").unwrap();
	}
	feed(&mut session, &file, &bytes);
	let count = ".wg-lines-n";
	let plain = visible_count(session.app(), count).expect("ordinary output fills scrollback");
	run(&mut session, "click 100 200");
	let mut bytes = String::from("\\e]133;C;cmdline_url=eza%20-alh\\a");
	for file in 1..=80 {
		writeln!(bytes, ".rw-r--r--@ 0 me 30 Sep 00:53 item-{file:03}").unwrap();
	}
	bytes.push_str("\\e]133;D;0\\a\\e]133;A\\a$ \\e]133;B\\a");
	feed(&mut session, &file, &bytes);
	run(&mut session, "state");
	let term = session
		.app()
		.session
		.focused()
		.unwrap()
		.term
		.as_ref()
		.unwrap();
	assert_eq!(term.screen().history_len(), 0, "the native listing did not print to the grid");
	let lens = visible_count(session.app(), count).expect("scrollable command view has a reading");
	assert!(lens > 0);

	run(&mut session, "widgets card lines");
	assert_eq!(visible_count(session.app(), ".wgc-lines .wgc-num"), Some(lens));
	let thumb = |app: &Tern| {
		let node = app.ui.query_all(".wgc-lines-win").unwrap()[0];
		app.ui.rect_now(node).raw().x
	};
	let end = thumb(session.app());
	run(&mut session, "scroll 10");
	run(&mut session, "wait 300");
	let back = thumb(session.app());
	assert!(back < end, "the viewport marker moves inside the block");
	run(&mut session, "click \".wgc-lines-acts .wgc-btn:nth-child(2)\"");
	run(&mut session, "wait 300");
	let top = thumb(session.app());
	assert!(top < back, "Top moves past the first scroll into the listing");
	let map = {
		let app = session.app();
		app.ui
			.rect_now(app.ui.query_all(".wgc-lines-map").unwrap()[0])
			.raw()
	};
	run(&mut session, &format!("click {} {}", map.x + map.w / 2.0, map.y + map.h / 2.0));
	run(&mut session, "wait 300");
	let at = thumb(session.app());
	assert!(top < at && at < end, "the map scrubs inside the block: {top} < {at} < {end}");
	run(&mut session, "click \".wgc-lines-acts .wgc-btn:nth-child(3)\"");
	run(&mut session, "wait 300");
	assert_eq!(thumb(session.app()), end);

	run(&mut session, "widgets card");
	run(&mut session, "click 900 200");
	assert_eq!(visible_count(session.app(), count), Some(plain));
}
