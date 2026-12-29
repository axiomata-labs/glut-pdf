//! How long a page would take to paint, told from what stands on it. Painting cannot be stopped halfway, and Glut ends
//! a call after two seconds: a page that is too much is not painted, and its words are read all the same.

use hayro::kurbo::Rect;

/// The longest a page may take, in the milliseconds of the machine the figures below were measured on, a quick one of
/// 2025: one a third as fast still ends in time.
const MOST: f64 = 550.;
/// Each point of an image, and of one packed as JPEG 2000.
const POINT: f64 = 1.2e-5;
const SLOW_POINT: f64 = 2.6e-5;
/// Each step of a shape, and each point of the picture it runs along.
const STEP: f64 = 1e-3;
const LENGTH: f64 = 1e-4;
/// All of the page painted over in one colour, in one that shows through, and in a pattern or an image.
const COLOUR: f64 = 0.1;
const CLEAR: f64 = 1.2;
const SHADES: f64 = 3.;
/// What is painted together first, and through a mask.
const GROUP: f64 = 0.7;
const MASK: f64 = 3.;
/// A letter.
const LETTER: f64 = 2e-3;

/// What an area is painted with.
#[derive(Clone, Copy)]
pub enum With {
    Colour,
    /// A colour that shows through.
    Clear,
    /// A shade for each point.
    Shades,
}

impl With {
    fn whole_page(self) -> f64 {
        match self {
            Self::Colour => COLOUR,
            Self::Clear => CLEAR,
            Self::Shades => SHADES,
        }
    }
}

pub struct Effort {
    sheet: f64,
    /// How wide a point of the page is on the picture.
    scale: f64,
    spent: f64,
}

impl Effort {
    pub fn new(sheet: Rect, scale: f64) -> Self {
        Self {
            sheet: sheet.area(),
            scale,
            spent: 0.,
        }
    }

    pub fn is_too_much(&self) -> bool {
        // What is no number is no page either.
        self.spent.is_nan() || self.spent > MOST
    }

    /// One step of a shape, `long` on the page.
    pub fn draws(&mut self, long: f64) {
        self.spent += STEP + long * self.scale * LENGTH;
    }

    pub fn covers(&mut self, area: Rect, with: With) {
        self.spent += area.area() / self.sheet * with.whole_page();
    }

    /// A letter on an area of `size`.
    pub fn writes(&mut self, size: f64, with: With) {
        self.spent += LETTER + size / self.sheet * with.whole_page();
    }

    /// An image of so many `points`, `slow` where it is packed as JPEG 2000.
    pub fn unpacks(&mut self, points: f64, slow: bool) {
        self.spent += points * if slow { SLOW_POINT } else { POINT };
    }

    pub fn groups(&mut self, is_masked: bool) {
        self.spent += if is_masked { MASK } else { GROUP };
    }
}
