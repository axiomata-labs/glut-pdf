//! What stands on a page where: its letters, and as much of the rest as tells whether they are all there is to see.

use hayro::RenderCache;
use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::WritingMode;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, Paint, RasterImage, SoftMask, interpret_page,
};
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{Array, Name};
use hayro::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _, Vec2};

use crate::effort::{Effort, With};
use crate::ground::Ground;
use crate::{picture, seen, signs};

/// A glyph's own measure: its em has so many units.
const UNITS: f64 = 1000.;
/// The most letters a page is taken apart into. One with more is no page anybody reads.
const MOST_LETTERS: usize = 60_000;
/// The most looks at whether a letter lies under something. With more of them it is told by the part of the page.
const MOST_LOOKS: usize = 50_000_000;
/// From this width on, in points, a line may hide what it crosses.
const THICK: f64 = 2.;
/// Smaller than this, in points, nobody reads a letter.
const LEAST_SIZE: f64 = 1.5;
/// How near a colour is to white, or to clear, where nobody sees it on paper.
const PALE: f32 = 0.96;
const CLEAR: f32 = 0.05;
/// How far the parts of a colour are from each other where it is more than a grey.
const COLOURED: f32 = 0.15;
/// The share of a page from which on a shape is its ground, and from which on a box is large enough for a bar.
const GROUND: f64 = 0.8;
const BAR: f64 = 0.0005;
/// The most boxes looked at for bars.
const MOST_BARS: usize = 300;

/// A letter, or the few one glyph stands for.
#[derive(Debug, Clone)]
pub struct Letter {
    pub text: String,
    /// Where it begins on its line, from the page's upper left corner.
    pub at: Point,
    /// Which way its line runs, of length one.
    pub along: Vec2,
    /// How far it reaches along its line, and its size.
    pub wide: f64,
    pub size: f64,
    /// Its colour on white paper, where it has one.
    pub ink: Option<[u8; 3]>,
    /// It is dark and on nothing but paper, as far as that is known without a look.
    pub plain: bool,
    /// Nobody sees it who looks at the page.
    pub hidden: bool,
}

/// A page taken apart.
#[derive(Default)]
pub struct Read {
    pub letters: Vec<Letter>,
    /// It has more letters than these.
    pub is_cut: bool,
    /// Glyphs the file does not say the letter of.
    pub nameless: usize,
    /// The share of the page pictures cover, one for all of it; more where they lie over each other.
    pub pictures: f64,
    /// The same for shapes that are no frame and no ground.
    pub shapes: f64,
    /// Bent and slanting lines.
    pub strokes: usize,
    /// Coloured boxes with no letter on them.
    pub bars: usize,
}

/// Reads the pages of a file; what it learns of its typefaces on one it knows on the next.
pub struct Reader<'a> {
    pdf: &'a Pdf,
    cache: InterpreterCache<'a>,
    painted: RenderCache<'a>,
    settings: InterpreterSettings,
}

impl<'a> Reader<'a> {
    pub fn new(pdf: &'a Pdf) -> Self {
        Self {
            pdf,
            cache: InterpreterCache::new(),
            painted: RenderCache::new(),
            settings: InterpreterSettings::default(),
        }
    }

    /// The page at `index`, which is there.
    pub fn page(&self, index: usize) -> Read {
        let page = &self.pdf.pages()[index];
        let (width, height) = page.render_dimensions();
        let sheet = Rect::new(0., 0., width.into(), height.into());
        let [a, b, c, d, e, f] = page.initial_transform(true).as_coeffs();
        let onto = Affine::new([a, b, c, d, e, f]);
        let mut context = Context::new(onto, sheet, &self.cache, self.pdf.xref(), self.settings.clone());
        let long = sheet.width().max(sheet.height());
        let side = seen::side(long);
        let mut seer = Seer {
            sheet,
            clips: Vec::new(),
            groups: Vec::new(),
            covers: Vec::new(),
            boxes: Vec::new(),
            ground: Ground::new(sheet),
            effort: Effort::new(sheet, f64::from(side) / long),
            read: Read::default(),
        };
        interpret_page(page, &mut context, &mut seer);
        seer.hides();
        let mut read = seer.read;
        if read.letters.iter().all(|letter| letter.hidden) {
            return read;
        }
        if seer.effort.is_too_much() {
            // Without a look only what surely is seen counts as seen, or a heavy page would hide anything.
            for (number, letter) in read.letters.iter_mut().enumerate() {
                letter.hidden |= !letter.plain || seer.ground.is_over(middle(letter), number);
            }
            return read;
        }
        let picture = picture::of(page, side, &self.painted);
        let scale = f64::from(picture.width.max(picture.height)) / long;
        seen::check(&mut read.letters, &picture, scale);
        read
    }
}

struct Seer {
    sheet: Rect,
    /// What is seen of the drawing, and whether that is exact.
    clips: Vec<(Rect, bool)>,
    groups: Vec<Group>,
    /// Boxes under which nothing is seen any more, with the number of letters painted before them.
    covers: Vec<(Rect, usize)>,
    /// Coloured boxes that may be bars.
    boxes: Vec<Rect>,
    ground: Ground,
    effort: Effort,
    read: Read,
}

/// Things painted together.
struct Group {
    /// Too faint to be seen.
    faint: bool,
    /// Just as they would be painted alone.
    plain: bool,
}

impl Seer {
    fn clip(&self) -> (Rect, bool) {
        self.clips.last().copied().unwrap_or((self.sheet, true))
    }

    fn clips_to(&mut self, area: Rect, exact: bool) {
        let (clip, was_exact) = self.clip();
        self.clips.push((clip.intersect(area), exact && was_exact));
    }

    fn is_faint(&self) -> bool {
        self.groups.iter().any(|group| group.faint)
    }

    fn is_plain(&self) -> bool {
        self.groups.iter().all(|group| group.plain)
    }

    /// Takes note of `area` painted over, `whole` where that is its very shape and nothing shows through.
    fn paints(&mut self, area: Rect, whole: bool, look: Look) {
        let (clip, clip_exact) = self.clip();
        let at = area.intersect(clip);
        if at.is_zero_area() || self.is_faint() {
            return;
        }
        let before = self.read.letters.len();
        self.ground.paints(at, before, look.pale);
        if whole && clip_exact && self.is_plain() && before > 0 {
            self.covers.push((at, before));
        }
        let share = at.area() / self.sheet.area();
        if look.coloured && (BAR..GROUND).contains(&share) && self.boxes.len() < MOST_BARS {
            self.boxes.push(at);
        }
    }

    /// Tells the letters hidden under what was painted after them: other words may stand there now, so a look at the
    /// page would not tell. And the bars, which are boxes without words.
    fn hides(&mut self) {
        let letters = &mut self.read.letters;
        if self.covers.iter().map(|(_, before)| before).sum::<usize>() <= MOST_LOOKS {
            for (at, before) in &self.covers {
                for letter in &mut letters[..*before] {
                    letter.hidden |= at.contains(middle(letter));
                }
            }
        } else {
            for (number, letter) in letters.iter_mut().enumerate() {
                letter.hidden |= self.ground.is_over(middle(letter), number);
            }
        }
        let is_empty = |at: &&Rect| !letters.iter().any(|letter| at.contains(middle(letter)));
        self.read.bars = self.boxes.iter().filter(is_empty).count();
    }
}

/// Whether an image is packed as JPEG 2000, which takes longer to unpack than any other.
fn is_wavelet(image: &RasterImage<'_>) -> bool {
    let says = image.stream().dict();
    let is_it = |filter: Name<'_>| filter.as_ref() == b"JPXDecode";
    let one = says.get::<Name<'_>>(b"Filter").is_some_and(is_it);
    one || says
        .get::<Array<'_>>(b"Filter")
        .is_some_and(|several| several.iter::<Name<'_>>().any(is_it))
}

/// The middle of a letter, about as high as a small one is.
fn middle(letter: &Letter) -> Point {
    let up = Vec2::new(letter.along.y, -letter.along.x);
    letter.at + letter.along * (letter.wide / 2.) + up * (letter.size * 0.25)
}

/// Whether what is level stays so: a rectangle is one still.
fn is_level(onto: Affine) -> bool {
    let [a, b, c, d, _, _] = onto.as_coeffs();
    (b == 0. && c == 0.) || (a == 0. && d == 0.)
}

/// How a paint looks.
#[derive(Clone, Copy, Default)]
struct Look {
    /// As pale as paper.
    pale: bool,
    /// Nothing shows through it.
    opaque: bool,
    /// More than a grey.
    coloured: bool,
}

fn looks(paint: &Paint<'_>) -> Look {
    match paint {
        Paint::Color(color) => {
            let [red, green, blue, alpha] = color.to_rgba().premultiplied();
            let share = |part: f32| part / alpha.max(f32::EPSILON);
            let parts = [red, green, blue].map(share);
            let (least, most) = (
                parts.iter().copied().fold(1., f32::min),
                parts.iter().copied().fold(0., f32::max),
            );
            Look {
                pale: least > PALE || alpha < CLEAR,
                opaque: alpha > PALE,
                coloured: most - least > COLOURED && alpha >= CLEAR,
            }
        }
        Paint::Pattern(_) => Look::default(),
    }
}

/// The colour a paint that has one leaves on white paper.
fn ink(paint: &Paint<'_>) -> Option<[u8; 3]> {
    let Paint::Color(color) = paint else {
        return None;
    };
    let [red, green, blue, alpha] = color.to_rgba().premultiplied();
    Some([red, green, blue].map(|part| ((part + 1. - alpha) * 255.).round() as u8))
}

fn is_clear(paint: &Paint<'_>) -> bool {
    matches!(paint, Paint::Color(color) if color.to_rgba().premultiplied()[3] < CLEAR)
}

/// What painting with it takes.
fn takes(paint: &Paint<'_>) -> With {
    match paint {
        Paint::Pattern(_) => With::Shades,
        Paint::Color(_) if looks(paint).opaque => With::Colour,
        Paint::Color(_) => With::Clear,
    }
}

impl<'a> Device<'a> for Seer {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        let look = looks(&props.paint);
        let onto = props.transform;
        let thick = match mode {
            DrawMode::Stroke(line) | DrawMode::FillAndStroke(_, line) => {
                f64::from(line.line_width) * onto.determinant().abs().sqrt()
            }
            _ => 0.,
        };
        let may_hide = matches!(mode, DrawMode::Stroke(_)) && (look.pale || thick >= THICK);
        // A table's lines and a frame are straight and level; what bends or slants is drawn.
        let mut from = Point::ZERO;
        let mut strokes = 0;
        for step in path.elements() {
            let way: &[Point] = match step {
                PathEl::MoveTo(to) => {
                    from = *to;
                    continue;
                }
                PathEl::LineTo(to) => &[*to],
                PathEl::QuadTo(over, to) => &[*over, *to],
                PathEl::CurveTo(over, then, to) => &[*over, *then, *to],
                PathEl::ClosePath => continue,
            };
            let begun = from;
            let mut place = Rect::from_points(onto * from, onto * from);
            for to in way {
                self.effort.draws((onto * *to - onto * from).hypot());
                place = place.union_pt(onto * *to);
                from = *to;
            }
            let ahead = from - begun;
            strokes += usize::from(way.len() > 1 || (ahead.x.abs() > 1. && ahead.y.abs() > 1.));
            if may_hide {
                self.paints(
                    place.inflate(thick / 2., thick / 2.),
                    false,
                    Look {
                        coloured: false,
                        ..look
                    },
                );
            }
        }
        let area = onto.transform_rect_bbox(path.bounding_box());
        let seen = area.intersect(self.clip().0);
        self.effort.covers(seen, takes(&props.paint));
        if !look.pale && !seen.is_zero_area() && !self.is_faint() {
            let share = seen.area() / self.sheet.area();
            self.read.strokes += strokes;
            self.read.shapes += if strokes > 0 && share < GROUND { share } else { 0. };
        }
        if matches!(mode, DrawMode::Fill(_) | DrawMode::FillAndStroke(..)) {
            self.paints(
                area,
                false,
                Look {
                    coloured: false,
                    ..look
                },
            );
        }
    }

    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, mode: &DrawMode) {
        if !matches!(mode, DrawMode::Fill(_) | DrawMode::FillAndStroke(..)) {
            return;
        }
        let look = looks(&props.paint);
        let level = is_level(props.transform);
        let plain = matches!(props.blend_mode, BlendMode::Normal) && props.soft_mask.is_none();
        let area = props.transform.transform_rect_bbox(*rect);
        self.effort.covers(area.intersect(self.clip().0), takes(&props.paint));
        self.paints(area, look.opaque && level && plain, look);
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        self.clips_to(clip.path.bounding_box(), false);
    }

    fn push_clip_rect(&mut self, rect: &Rect) {
        self.clips_to(*rect, true);
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend: BlendMode,
        _: bool,
        _: bool,
    ) {
        self.effort.groups(mask.is_some());
        self.groups.push(Group {
            faint: opacity < CLEAR,
            plain: opacity > PALE && mask.is_none() && matches!(blend, BlendMode::Normal),
        });
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let upright = run.writing_mode() == WritingMode::Vertical;
        let ink = ink(&props.paint);
        let unseen = matches!(mode, DrawMode::Invisible) || is_clear(&props.paint) || self.is_faint();
        let (clip, clip_exact) = self.clip();
        let plain = matches!(props.blend_mode, BlendMode::Normal)
            && props.soft_mask.is_none()
            && clip_exact
            && self.is_plain()
            && ink.is_some_and(|ink| !seen::is_alike(ink, seen::PAPER));
        for glyph in run.glyphs() {
            if self.read.letters.len() >= MOST_LETTERS {
                self.read.is_cut = true;
                return;
            }
            let wide = match &**glyph {
                Glyph::Outline(outline) => outline.advance_width(),
                Glyph::Type3(drawn) => drawn.advance_width(),
            };
            let onto = props.transform * glyph.transform();
            let at = onto * Point::ZERO;
            let up = onto * Point::new(0., UNITS) - at;
            let size = up.hypot();
            let (ahead, wide) = if upright {
                (onto * Point::new(0., -UNITS) - at, UNITS)
            } else {
                (onto * Point::new(UNITS, 0.) - at, wide.unwrap_or(500.).max(0.).into())
            };
            let stretch = ahead.hypot();
            if !(stretch.is_finite() && at.is_finite() && size.is_finite()) || stretch < 1e-6 {
                continue;
            }
            let Some(text) = glyph.as_unicode().map(|text| signs::plain(&text)) else {
                self.read.nameless += 1;
                continue;
            };
            if text.is_empty() {
                continue;
            }
            // Squeezed or leaning flat it is as small as it is narrow.
            let aside = if upright { onto * Point::new(UNITS, 0.) - at } else { up };
            let narrow = stretch.min(ahead.cross(aside).abs() / stretch);
            let mut letter = Letter {
                text,
                at,
                along: ahead / stretch,
                wide: stretch * wide / UNITS,
                size,
                ink,
                plain,
                hidden: unseen || size.min(narrow) < LEAST_SIZE,
            };
            let middle = middle(&letter);
            letter.hidden |= !clip.contains(middle);
            letter.plain &= !self.ground.is_dark(middle);
            self.effort.writes(size * letter.wide, takes(&props.paint));
            self.read.letters.push(letter);
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let points = Rect::new(0., 0., image.width().into(), image.height().into());
        let at = props.transform.transform_rect_bbox(points);
        let seen = at.intersect(self.clip().0);
        if !seen.is_zero_area() && !self.is_faint() {
            self.read.pictures += seen.area() / self.sheet.area();
        }
        self.effort.covers(seen, With::Shades);
        let slow = matches!(&image, Image::Raster(image) if is_wavelet(image));
        self.effort.unpacks(points.area(), slow);
        let plain = matches!(props.blend_mode, BlendMode::Normal) && props.soft_mask.is_none();
        let shows_through = |image: &RasterImage<'_>| {
            let says = image.stream().dict();
            let masks: [&[u8]; 3] = [b"SMask", b"Mask", b"SMaskInData"];
            masks.into_iter().any(|mask| says.contains_key(mask))
        };
        let whole =
            matches!(&image, Image::Raster(image) if !shows_through(image)) && plain && is_level(props.transform);
        self.paints(at, whole, Look::default());
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn pop_transparency_group(&mut self) {
        self.groups.pop();
    }
}
