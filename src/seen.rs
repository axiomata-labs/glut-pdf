//! Which letters of a page a person sees who looks at it. The drawing can hide them in more ways than can be listed —
//! under a bar, in the colour of the ground, behind a mask, cut away — so the page is painted, small, and looked at
//! where each letter should be.

use hayro::kurbo::{Point, Vec2};

use crate::file::Picture;
use crate::page::Letter;

/// White paper.
pub const PAPER: [u8; 3] = [u8::MAX; 3];
/// The longer side of the picture looked at: a letter of common size is about ten points high on it. On a very long
/// page it is longer, as far as that goes.
const SIDE: (f64, f64) = (1000., 3000.);
/// How much of a point of the page a point of the picture may be at the least.
const LEAST_SCALE: f64 = 0.15;
/// Two shades nearer than this, of 255, nobody tells apart.
const ALIKE: u8 = 20;
/// The share of what is around a letter that has another shade than its ink where it is seen.
const GROUND: f64 = 0.45;
/// The same for its lower half, where small letters are: a dark line over them and one under them would do otherwise.
const LOW_GROUND: f64 = 0.2;
/// How wide its surroundings are looked at, in its size, where it is narrower itself.
const AROUND: f64 = 0.5;
/// How far a letter's place reaches below its line and above it, in its size.
const BELOW: f64 = 0.2;
const ABOVE: f64 = 0.8;
/// The most points of a letter's place looked at, each way.
const MOST_STEPS: f64 = 24.;

/// How long the longer side of the picture of a page is that is `long`.
pub fn side(long: f64) -> u32 {
    (long * LEAST_SCALE).clamp(SIDE.0, SIDE.1) as u32
}

/// Marks the letters as hidden that are not to be seen on `picture`, on which a point of the page is `scale` wide.
pub fn check(letters: &mut [Letter], picture: &Picture, scale: f64) {
    let mut before = false;
    for letter in letters.iter_mut().filter(|letter| !letter.hidden) {
        // A dash or a dot is too little to be found on so small a picture: it is as hidden as the letter before it.
        if letter.text.contains(char::is_alphanumeric) {
            before = !is_seen(letter, picture, scale);
        }
        letter.hidden = before;
    }
}

fn is_seen(letter: &Letter, picture: &Picture, scale: f64) -> bool {
    let up = Vec2::new(letter.along.y, -letter.along.x);
    let around = letter.wide.max(letter.size * AROUND);
    let before = (around - letter.wide) / 2.;
    // Twice for each point, or the thin lines of small letters fall between.
    let steps = |long: f64| (long * scale * 2.).ceil().clamp(3., MOST_STEPS) as u32;
    let (across, high) = (steps(around), steps(letter.size * (BELOW + ABOVE)));
    let (mut least, mut most) = ([u8::MAX; 3], [0; 3]);
    let (mut all, mut low) = (Share::default(), Share::default());
    for step in 0..across * high {
        let share = |at: u32, of: u32| (f64::from(at) + 0.5) / f64::from(of);
        let (right, height) = (share(step % across, across), share(step / across, high));
        let right = around * right - before;
        let height = height * (BELOW + ABOVE) - BELOW;
        let at = letter.at + letter.along * right + up * (letter.size * height);
        let Some(shade) = shade(picture, at, scale) else {
            continue;
        };
        // Its neighbours may be seen where it is not.
        if before <= 0. || (0. ..=letter.wide).contains(&right) || letter.wide < letter.size * 0.1 {
            for part in 0..3 {
                least[part] = least[part].min(shade[part]);
                most[part] = most[part].max(shade[part]);
            }
        }
        let is_other = letter.ink.is_none_or(|ink| !is_alike(ink, shade));
        all.count(is_other);
        if (0. ..ABOVE / 2.).contains(&height) {
            low.count(is_other);
        }
    }
    // One even shade shows nothing; and a letter in the shade of its ground is not what is seen there.
    let shows = least[0] <= most[0] && !is_alike(least, most);
    shows && all.is(GROUND) && low.is(LOW_GROUND)
}

/// How many of the points looked at have another shade than the letter's.
#[derive(Default)]
struct Share {
    of: u32,
    other: u32,
}

impl Share {
    fn count(&mut self, is_other: bool) {
        self.of += 1;
        self.other += u32::from(is_other);
    }

    fn is(&self, least: f64) -> bool {
        f64::from(self.other) >= f64::from(self.of) * least
    }
}

pub fn is_alike(one: [u8; 3], other: [u8; 3]) -> bool {
    one.iter().zip(other).all(|(one, other)| one.abs_diff(other) < ALIKE)
}

fn shade(picture: &Picture, at: Point, scale: f64) -> Option<[u8; 3]> {
    let (x, y) = (at.x * scale, at.y * scale);
    let is_on = x >= 0. && y >= 0. && x < f64::from(picture.width) && y < f64::from(picture.height);
    let from = (y as usize * picture.width as usize + x as usize) * 3;
    let shade = picture.points.get(from..from + 3).filter(|_| is_on)?;
    Some([shade[0], shade[1], shade[2]])
}
