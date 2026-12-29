//! Which parts of a page something was painted on, roughly: enough to tell the letters that stand on bare paper with
//! nothing over them where the page cannot be looked at.

use hayro::kurbo::{Point, Rect};

/// Into so many parts the page is divided each way.
const PARTS: usize = 128;

pub struct Ground {
    sheet: Rect,
    /// Whether something other than white was painted there.
    dark: Vec<bool>,
    /// How many letters were there before what was painted last.
    before: Vec<usize>,
}

impl Ground {
    pub fn new(sheet: Rect) -> Self {
        Self {
            sheet,
            dark: vec![false; PARTS * PARTS],
            before: vec![0; PARTS * PARTS],
        }
    }

    /// `area` is painted over after `before` letters, in white where it is `pale`.
    pub fn paints(&mut self, area: Rect, before: usize, pale: bool) {
        let (left, top) = self.part(area.origin());
        let (right, bottom) = self.part(Point::new(area.x1, area.y1));
        for row in top..=bottom {
            let parts = row * PARTS + left..=row * PARTS + right;
            self.before[parts.clone()].fill(before);
            if !pale {
                self.dark[parts].fill(true);
            }
        }
    }

    pub fn is_dark(&self, at: Point) -> bool {
        let (column, row) = self.part(at);
        self.dark[row * PARTS + column]
    }

    /// Whether something was painted near `at` after the letter `number`.
    pub fn is_over(&self, at: Point, number: usize) -> bool {
        let (column, row) = self.part(at);
        self.before[row * PARTS + column] > number
    }

    fn part(&self, at: Point) -> (usize, usize) {
        let part = |far: f64, of: f64| ((far / of * PARTS as f64).max(0.) as usize).min(PARTS - 1);
        (
            part(at.x - self.sheet.x0, self.sheet.width()),
            part(at.y - self.sheet.y0, self.sheet.height()),
        )
    }
}
