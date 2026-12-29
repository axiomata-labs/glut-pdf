//! A page as it looks.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::page::Page;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use crate::file::Picture;

/// `page` on white, its longer side of `side` points. `cache` keeps what is known of the file's typefaces.
pub fn of<'a>(page: &'a Page<'a>, side: u32, cache: &RenderCache<'a>) -> Picture {
    let (width, height) = page.render_dimensions();
    let scale = side as f32 / width.max(height);
    // Never less than a point wide: a page may be a mere line.
    let settings = PixmapSettings {
        x_scale: scale.max(1.0 / width),
        y_scale: scale.max(1.0 / height),
        bg_color: WHITE,
    };
    let looks = RenderSettings::default();
    let painted = render(page, cache, &InterpreterSettings::default(), &looks, &settings);
    let points = painted
        .data()
        .iter()
        .flat_map(|point| [point.r, point.g, point.b])
        .collect();
    Picture {
        width: painted.width().into(),
        height: painted.height().into(),
        points,
    }
}
