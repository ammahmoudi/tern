//! Starting a local program away from its terminal's owner.
//!
//! Opening and starting a program takes as long as the system likes: a virus
//! scanner reads the file first, a network share answers late. A window
//! cannot wait for that, so its terminals exist before their programs do
//! ([`Starting`], [`super::Terminal::start`]) and keep what the program is to
//! hear until it runs.

use std::{io, path::PathBuf};

use stencil_thread::{Qos, Wake, blocking};

use super::{Local, Spawn, TermError, env::Env};

/// A program ready to start: a [`Spawn`] that can move to another thread.
pub(super) struct Program {
	/// The program: a path, or a name looked up in `PATH`.
	pub(super) name: String,
	/// Its arguments, without the program itself.
	pub(super) args: Vec<String>,
	/// The working directory.
	pub(super) cwd:  PathBuf,
	/// The whole environment.
	pub(super) env:  Env,
	/// The initial width in cells.
	pub(super) cols: u16,
	/// The initial height in cells.
	pub(super) rows: u16,
}

impl Program {
	/// Starts it on a fresh pseudoterminal, waiting until it runs.
	///
	/// # Errors
	/// As [`Local::spawn`].
	pub(super) fn start(&self, wake: Wake) -> Result<Local, TermError> {
		let spawn = Spawn {
			program: &self.name,
			args:    &self.args,
			cwd:     &self.cwd,
			env:     self.env.entries(),
			cols:    self.cols,
			rows:    self.rows,
		};
		Local::spawn(&spawn, wake)
	}
}

/// A program starting on a thread of its own. Dropped before the program
/// runs, it leaves that thread to end the program as it comes up.
pub(super) struct Starting {
	/// Brings the program; `None` once it brought it or why there is none.
	ready: Option<flume::Receiver<Result<Local, TermError>>>,
	/// Wakes the terminal's owner.
	wake:  Wake,
	/// What was written to the program meanwhile.
	input: Vec<u8>,
	/// The last size it was given meanwhile: cells, then pixels.
	size:  Option<(u16, u16, u16, u16)>,
	/// Why it could not start, until the owner takes it.
	error: Option<TermError>,
}

impl Starting {
	/// Runs `start` on a thread of its own, then `wake`.
	///
	/// # Errors
	/// When the thread cannot start.
	pub(super) fn new(
		wake: Wake,
		start: impl FnOnce(Wake) -> Result<Local, TermError> + Send + 'static,
	) -> Result<Self, TermError> {
		let (report, ready) = flume::bounded(1);
		let done = wake.clone();
		blocking::run_long("term-pty-start", Qos::User, move || {
			// Refused when the terminal is gone: the program ends here.
			let _ = report.send(start(done.clone()));
			done.wake();
		})?;
		Ok(Self { ready: Some(ready), wake, input: Vec::new(), size: None, error: None })
	}

	/// The program once it runs, told the size and the input it missed;
	/// `None` until then, and when it could not start
	/// ([`Self::take_error`]).
	pub(super) fn poll(&mut self) -> Option<Local> {
		let started = match self.ready.as_ref()?.try_recv() {
			Ok(started) => started,
			Err(flume::TryRecvError::Empty) => return None,
			Err(flume::TryRecvError::Disconnected) => {
				Err(TermError::Thread(io::Error::other("the thread starting the program ended")))
			},
		};
		self.ready = None;
		match started {
			Ok(local) => {
				if let Some((cols, rows, width, height)) = self.size {
					local.resize(cols, rows, width, height);
				}
				if !self.input.is_empty() {
					local.send(&self.input);
				}
				Some(local)
			},
			Err(error) => {
				self.error = Some(error);
				None
			},
		}
	}

	/// Why the program could not start, told once.
	pub(super) const fn take_error(&mut self) -> Option<TermError> {
		self.error.take()
	}

	/// What wakes the terminal's owner.
	pub(super) const fn waker(&self) -> &Wake {
		&self.wake
	}

	/// Keeps `bytes` for the program, after what it was sent before.
	pub(super) fn send(&mut self, bytes: &[u8]) {
		self.input.extend_from_slice(bytes);
	}

	/// Keeps the size the program is to have.
	pub(super) const fn resize(&mut self, cols: u16, rows: u16, width: u16, height: u16) {
		self.size = Some((cols, rows, width, height));
	}
}
