//! Scrollback geometry shared by the widget's face and card. The storage
//! limit still counts retained grid rows, not the height of command views.

use stencil_term::Screen;
use stencil_termview::{BlockScrollback, Grid};

/// The view and its history in grid rows, or in row heights with blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Overview {
	/// Actual retained terminal rows, for the storage gauge.
	pub(super) kept:   usize,
	rows:              usize,
	back:              usize,
	/// Laid-out view metrics for a shell transcript containing command views.
	pub(super) blocks: Option<BlockScrollback>,
}

impl Overview {
	/// Reads the terminal and the geometry last drawn for it.
	pub(super) fn read(screen: &Screen, grid: Option<&Grid>) -> Self {
		Self {
			kept:   screen.history_len(),
			rows:   usize::from(screen.rows()),
			back:   screen.display_offset(),
			blocks: grid.and_then(Grid::block_scrollback),
		}
	}

	/// Whether a later grid draw changed the map or the viewport.
	pub(super) fn changed(self, grid: &Grid) -> bool {
		let blocks = grid.block_scrollback();
		blocks != self.blocks || (blocks.is_none() && grid.drawn_offset() != self.back)
	}

	/// How many lines, or terminal row heights, lie above the live view.
	pub(super) fn lines(self) -> usize {
		self.blocks.map_or(self.kept, |b| b.lines)
	}

	/// How far the viewport sits above the live end.
	pub(super) fn offset(self) -> usize {
		self.blocks.map_or(self.back, |b| b.offset)
	}

	/// Whether the scrollable view is all the way up.
	pub(super) fn at_top(self) -> bool {
		self
			.blocks
			.map_or(self.back >= self.kept, |b| b.start == 0.0)
	}

	/// The viewport's start and extent as fractions of the scrollback map.
	pub(super) fn window(self) -> (f64, f64) {
		self.blocks.map_or_else(
			|| {
				let total = (self.kept + self.rows).max(1) as f64;
				(self.kept.saturating_sub(self.back) as f64 / total, self.rows as f64 / total)
			},
			|b| (b.start, b.extent),
		)
	}

	/// Where a prompt's range row falls on the map.
	pub(super) fn mark(self, grid: Option<&Grid>, row: i64) -> f64 {
		if let (Some(blocks), Some(grid)) = (self.blocks, grid) {
			return grid.scrollback_fraction(blocks, row);
		}
		let total = (self.kept + self.rows).max(1) as f64;
		((self.kept as f64 + row as f64) / total).clamp(0.0, 1.0)
	}
}
