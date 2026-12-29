//! The words of a page in the order they are read: letters to words, words to rows, rows to columns. How a row is
//! written is told in `lines.rs`.
//!
//! A PDF says where each letter stands and nothing of words, lines or columns. So this goes by the gaps, measured in
//! the size of the letters around them.

use std::collections::HashMap;
use std::ops::Range;

use hayro::kurbo::Vec2;

use crate::lines::{self, gaps};
use crate::order::is_from_right;
use crate::page::{Letter, Read};
use crate::signs;

/// A gap from here on parts two words, and one from here on two cells of a table.
pub const WORD_GAP: f64 = 0.17;
pub const CELL_GAP: f64 = 1.2;
/// A space that leaves less than this between two letters was put there to move them together, not to part them.
const KERNED: f64 = 0.1;
/// A letter so many times as large as those beside it is of no row of theirs.
const LARGE: f64 = 2.2;
/// How many rows back one may stand that a word still belongs to: a large word lies between two rows of small ones.
const NEAR_ROWS: usize = 6;
/// The least width of the gap between two columns, the least rows the longer and the shorter one has, and the share of
/// its width the middling row fills.
const GUTTER: f64 = 0.8;
const COLUMN_ROWS: usize = 4;
const LAST_ROWS: usize = 2;
const COLUMN_FILL: f64 = 0.75;
/// The characters of a column's middling row. A few rows are sooner a table's than a narrow column's.
const COLUMN_CHARS: usize = 18;
const FEW_ROWS: usize = 8;
const FEW_ROWS_CHARS: usize = 30;
/// How often a column is looked through for columns, and how many gaps of a page are tried for one.
const MOST_DEPTH: usize = 6;
const MOST_TRIES: usize = 400;
/// Two rows farther apart than the others by so much are two paragraphs.
pub const PARAGRAPH: f64 = 1.4;
/// A row alone over two columns or under them is no part of them where neither side is wider than this share of its
/// column, and one stands at its outer edge: a page's header has a name on the left and a number on the right, while the
/// headings of both columns begin where these do. So many are looked at.
const HEADER_FILL: f64 = 0.6;
const MOST_HEADERS: usize = 2;
/// With fewer characters a page has hardly any words.
const FEW_CHARS: usize = 30;
/// How many letters around one are looked through for the same once more.
const MOST_NEAR: usize = 64;
/// The share of a page pictures and shapes cover, and the number of strokes, from which on they are more than a mark or
/// a frame.
const PICTURED: f64 = 0.04;
const STROKES: usize = 60;
/// So many bars without a word on them are a chart.
const BARS: usize = 3;

/// The words of a page.
#[derive(Debug)]
pub struct Laid {
    pub text: String,
    pub scanned: bool,
    pub drawn: bool,
    /// Its characters nobody sees, without the space between them.
    pub hidden: u32,
}

/// Letters one after the other with no gap between them, measured along their line and down from it.
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub from: f64,
    pub to: f64,
    pub base: f64,
    pub size: f64,
    /// How wide each of its letters is, where all are as wide as each other.
    pub pitch: Option<f64>,
    /// The file has a space before it, or after it.
    pub parted_before: bool,
    pub parted_after: bool,
}

impl Word {
    /// How far down its middle is.
    fn middle(&self) -> f64 {
        self.base - self.size * 0.25
    }
}

/// Words side by side, from the left.
pub struct Row {
    pub words: Vec<Word>,
    middle: f64,
    pub base: f64,
    pub size: f64,
}

pub fn text(mut read: Read) -> Laid {
    let letters = marked(once(std::mem::take(&mut read.letters)));
    let mut turned: Vec<(i32, Vec<Letter>)> = Vec::new();
    for letter in letters {
        let turn = turn(letter.along);
        match turned.iter_mut().find(|(of, _)| *of == turn) {
            Some((_, group)) => group.push(letter),
            None => turned.push((turn, vec![letter])),
        }
    }
    // What stands level first, then what is written up a margin or across the page.
    turned.sort_by_key(|(turn, _)| *turn != 0);
    let mut out = String::new();
    let mut hidden = 0;
    for (turn, group) in turned {
        let unseen = group.iter().filter(|letter| letter.hidden);
        let is_word = |letter: &char| !letter.is_whitespace();
        hidden += unseen
            .map(|letter| letter.text.chars().filter(is_word).count())
            .sum::<usize>();
        let words = words(&group, turn);
        if words.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        let count = |is: fn(char) -> bool| {
            let letters = words.iter().flat_map(|word| word.text.chars());
            letters.filter(|letter| is(*letter)).count()
        };
        let way = Way {
            from_right: count(is_from_right) * 2 > count(char::is_alphabetic),
        };
        way.columns(words, 0, &mut out);
    }
    if read.is_cut {
        out.push_str("…\n");
    }
    let chars = out.chars().filter(|letter| !letter.is_whitespace()).count();
    let shows = read.pictures + read.shapes >= PICTURED || read.strokes >= STROKES || read.bars >= BARS;
    // Words of letters the file does not name are none either.
    let scanned = (chars < FEW_CHARS && (shows || read.nameless > 0)) || read.nameless > chars;
    Laid {
        text: out,
        scanned,
        drawn: shows && !scanned,
        hidden: u32::try_from(hidden).unwrap_or(u32::MAX),
    }
}

/// As much of `text` as fits into `most` characters, to the end of a line or a word where one is near.
pub fn beginning(text: &str, most: usize) -> &str {
    let Some((end, _)) = text.char_indices().nth(most) else {
        return text;
    };
    let whole = &text[..end];
    let near = |at: usize| at > end / 2;
    let line = whole.rfind('\n').map(|at| at + 1).filter(|at| near(*at));
    let word = || whole.rfind(' ').map(|at| at + 1).filter(|at| near(*at));
    &text[..line.or_else(word).unwrap_or(end)]
}

/// The letters without those printed over themselves to look bold, to throw a shadow or to have an outline.
fn once(letters: Vec<Letter>) -> Vec<Letter> {
    let cell = |at: f64| (at / 2.).floor() as i64;
    let mut stands: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut kept: Vec<Letter> = Vec::with_capacity(letters.len());
    for letter in letters {
        let (across, down) = (cell(letter.at.x), cell(letter.at.y));
        let is_same = |other: &Letter| {
            (other.at - letter.at).hypot() < letter.size * 0.12
                && other.text == letter.text
                && (other.size - letter.size).abs() < letter.size * 0.1
        };
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (across + x, down + y)));
        let near = near
            .filter_map(|cell| stands.get(&cell))
            .flatten()
            .take(MOST_NEAR)
            .copied();
        if let Some(same) = near.into_iter().find(|other| is_same(&kept[*other])) {
            kept[same].hidden &= letter.hidden;
            continue;
        }
        stands.entry((across, down)).or_default().push(kept.len());
        kept.push(letter);
    }
    kept
}

/// The letters with the marks on them that the file paints as letters of their own.
fn marked(letters: Vec<Letter>) -> Vec<Letter> {
    let mut out: Vec<Letter> = Vec::with_capacity(letters.len());
    let mut marks: Vec<Letter> = Vec::new();
    for mut letter in letters {
        if signs::is_mark(&letter.text) {
            marks.push(letter);
            continue;
        }
        for mark in marks.drain(..) {
            put(mark, &mut out, Some(&mut letter));
        }
        out.push(letter);
    }
    for mark in marks {
        put(mark, &mut out, None);
    }
    out
}

/// Puts `mark` onto the letter it is painted on, the last or the `next` one; one on neither stands for itself.
fn put(mark: Letter, letters: &mut Vec<Letter>, next: Option<&mut Letter>) {
    let near = [letters.last_mut(), next].into_iter().flatten();
    let near = near.filter_map(|letter| Some((off(letter, &mark)?, letter)));
    match near.min_by(|(one, _), (other, _)| one.total_cmp(other)) {
        Some((_, letter)) => letter.text = signs::with(&letter.text, &mark.text),
        None => letters.push(mark),
    }
}

/// How far `mark` is from the middle of `letter`; `None` where it is not painted onto it.
fn off(letter: &Letter, mark: &Letter) -> Option<f64> {
    let way = mark.at - letter.at;
    let off = (way.dot(letter.along) + (mark.wide - letter.wide) / 2.).abs();
    let is_letter = letter.text.chars().any(char::is_alphabetic);
    let is_on = off < letter.wide / 2. + letter.size * 0.05 && way.cross(letter.along).abs() < letter.size;
    (is_letter && is_on).then_some(off)
}

/// Which way letters run, in degrees: to the quarter turn where they are near it, else roughly.
fn turn(along: Vec2) -> i32 {
    let degrees = along.atan2().to_degrees();
    let quarter = (degrees / 90.).round() * 90.;
    let turn = if (degrees - quarter).abs() < 5. {
        quarter
    } else {
        (degrees / 15.).round() * 15.
    };
    if turn <= -180. { 180 } else { turn as i32 }
}

/// The words of letters that all run about the way of `turn`, in degrees.
fn words(letters: &[Letter], turn: i32) -> Vec<Word> {
    // A page laid askew into a scanner has all its lines askew: they are followed as they run.
    let askew = letters.iter().map(|letter| {
        let off = letter.along.atan2().to_degrees() - f64::from(turn);
        off - (off / 360.).round() * 360.
    });
    let turn = (f64::from(turn) + middling(askew.collect()).unwrap_or(0.)).to_radians();
    let along = Vec2::new(turn.cos(), turn.sin());
    let down = Vec2::new(-along.y, along.x);
    let mut words: Vec<Word> = Vec::new();
    let mut parted = false;
    for letter in letters {
        let text = &letter.text;
        if text.trim().is_empty() {
            parted = true;
            if let Some(last) = words.last_mut() {
                last.parted_after = true;
            }
            continue;
        }
        let at = letter.at.to_vec2();
        let (from, base) = (at.dot(along), at.dot(down));
        // Read from the right, the letters of one glyph stand the other way round until the row is put in order.
        let written = if text.chars().any(is_from_right) {
            text.trim().chars().rev().collect()
        } else {
            text.trim().to_owned()
        };
        let word = Word {
            from,
            to: from + letter.wide,
            base,
            size: letter.size,
            pitch: (text.chars().count() == 1).then_some(letter.wide),
            parted_before: std::mem::take(&mut parted) || text.starts_with(' '),
            parted_after: text.ends_with(' '),
            text: written,
        };
        match words.last_mut() {
            Some(last) if goes_on(last, &word) => {
                last.text.push_str(&word.text);
                last.to = last.to.max(word.to);
                let is_alike = |pitch: &f64| word.pitch.is_some_and(|other| is_pitch(*pitch, other));
                last.pitch = last.pitch.filter(is_alike);
                last.parted_after = word.parted_after;
            }
            _ => words.push(word),
        }
    }
    words
}

fn goes_on(last: &Word, next: &Word) -> bool {
    let gap = (next.from - last.to) / last.size;
    let is_level = (next.base - last.base).abs() < last.size * 0.05;
    let is_alike = (next.size - last.size).abs() < last.size * 0.05;
    let is_near = if next.parted_before || last.parted_after {
        let is_word = last.text.ends_with(char::is_alphabetic) && next.text.starts_with(char::is_alphabetic);
        is_word && gap.abs() < KERNED
    } else {
        (-0.3..WORD_GAP).contains(&gap)
    };
    is_level && is_alike && is_near
}

/// Whether letters of these two widths may be of one typeface that gives each the same.
pub fn is_pitch(one: f64, other: f64) -> bool {
    (one - other).abs() < one * 0.02
}

impl Row {
    /// How far `word` is from the middle of the row; `None` where it is of another.
    fn distance(&self, word: &Word) -> Option<f64> {
        let (large, small) = (self.size.max(word.size), self.size.min(word.size));
        let distance = (word.middle() - self.middle).abs();
        // One line of a large letter's height is several of a small one's.
        (distance < large * 0.4 && large < small * LARGE).then_some(distance)
    }
}

/// Puts words into rows, from the top; each word from the left.
fn rows(mut words: Vec<Word>) -> Vec<Row> {
    words.sort_by(|one, other| one.middle().total_cmp(&other.middle()));
    let mut rows: Vec<Row> = Vec::new();
    for word in words {
        let (middle, base, size) = (word.middle(), word.base, word.size);
        let near = rows.iter_mut().rev().take(NEAR_ROWS);
        let near = near.filter_map(|row| Some((row.distance(&word)?, row)));
        match near.min_by(|(one, _), (other, _)| one.total_cmp(other)) {
            Some((_, row)) => {
                // The largest says where the row stands: a small sign beside it may stand high or low.
                if size > row.size {
                    (row.middle, row.base, row.size) = (middle, base, size);
                }
                row.words.push(word);
            }
            None => rows.push(Row {
                words: vec![word],
                middle,
                base,
                size,
            }),
        }
    }
    for row in &mut rows {
        row.words.sort_by(|one, other| one.from.total_cmp(&other.from));
    }
    beside_large(&mut rows);
    rows
}

/// Finds the place of large words among the rows beside them: small print on a heading's line belongs to its row, but
/// a letter as high as several rows, or a name beside an address, is read before the first of them.
fn beside_large(rows: &mut Vec<Row>) {
    let mut at = 0;
    while at < rows.len() {
        let top = rows[at].base - rows[at].size * 0.7;
        let first = rows[..at]
            .iter()
            .rposition(|row| row.base <= top)
            .map_or(0, |above| above + 1);
        let is_large = |row: &Row| rows[at].size >= row.size * LARGE;
        let is_level = |row: &Row| is_large(row) && (row.base - rows[at].base).abs() < row.size * 0.2;
        if first < at && is_large(&rows[first]) {
            rows[first..=at].rotate_right(1);
        } else if first == at && rows.get(at + 1).is_some_and(is_level) {
            let level = rows.remove(at + 1);
            rows[at].words.extend(level.words);
            rows[at].words.sort_by(|one, other| one.from.total_cmp(&other.from));
        }
        at += 1;
    }
}

/// The middling of `of`, `None` of none.
pub fn middling(mut of: Vec<f64>) -> Option<f64> {
    let at = of.len() / 2;
    (!of.is_empty()).then(|| *of.select_nth_unstable_by(at, f64::total_cmp).1)
}

/// Columns side by side: the rows they stand in, and where the gap between them is.
struct Split {
    rows: Range<usize>,
    at: f64,
}

/// Which way the lines of a page are read, and with them its columns and the cells of its tables.
#[derive(Clone, Copy)]
struct Way {
    from_right: bool,
}

impl Way {
    /// Writes `words` as they are read: columns one after the other, else row by row.
    fn columns(self, words: Vec<Word>, depth: usize, out: &mut String) {
        let mut rows = rows(words);
        let split = (depth < MOST_DEPTH).then(|| split(&rows)).flatten();
        let Some(split) = split else {
            return lines::write(&rows, self.from_right, out);
        };
        let below = rows.split_off(split.rows.end);
        let beside = rows.split_off(split.rows.start);
        let words = |rows: Vec<Row>| rows.into_iter().flat_map(|row| row.words).collect::<Vec<Word>>();
        let (mut one, mut other) = words(beside).into_iter().partition(|word: &Word| word.to <= split.at);
        if self.from_right {
            std::mem::swap(&mut one, &mut other);
        }
        for part in [words(rows), one, other, words(below)] {
            if part.is_empty() {
                continue;
            }
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            self.columns(part, depth + 1, out);
        }
    }
}

/// The longest stretch of rows with a gap down through all of them and running text on either side. Short words on one
/// side are a table's cells, and those are read across.
fn split(rows: &[Row]) -> Option<Split> {
    let sizes = rows.iter().flat_map(|row| row.words.iter().map(|word| word.size));
    let least = middling(sizes.collect())? * GUTTER;
    // The rows of two columns need not stand level, so the gap is looked for in two rows at a time.
    let found: Vec<(usize, (f64, f64))> = (0..rows.len())
        .flat_map(|at| {
            let pair = &rows[at..rows.len().min(at + 2)];
            let one = free(pair[..1].iter(), least);
            let two = free(pair.iter(), least);
            one.into_iter().chain(two).map(move |gap| (at, gap))
        })
        .collect();
    let every = found.len().div_ceil(MOST_TRIES).max(1);
    let splits = found.iter().step_by(every).filter_map(|(at, gap)| {
        let mut gap = *gap;
        let mut end = *at;
        while end < rows.len() && narrows(&mut gap, &rows[end], least) {
            end += 1;
        }
        let mut start = *at;
        while start > 0 && narrows(&mut gap, &rows[start - 1], least) {
            start -= 1;
        }
        let at = (gap.0 + gap.1) / 2.;
        let rows_of = without_headers(rows, start..end, at);
        let weight = weight(&rows[rows_of.clone()], at)?;
        Some((weight, Split { rows: rows_of, at }))
    });
    splits.max_by_key(|(weight, _)| *weight).map(|(_, split)| split)
}

/// The gaps between the words of `rows` taken together, of `least` width.
fn free<'a>(rows: impl Iterator<Item = &'a Row>, least: f64) -> Vec<(f64, f64)> {
    let mut words: Vec<&Word> = rows.flat_map(|row| &row.words).collect();
    words.sort_by(|one, other| one.from.total_cmp(&other.from));
    let mut free = Vec::new();
    let mut reach = f64::INFINITY;
    for word in words {
        if word.from - reach >= least {
            free.push((reach, word.from));
        }
        reach = if reach.is_finite() { reach.max(word.to) } else { word.to };
    }
    free
}

/// Leaves of `gap` what `row` leaves free; false where that is no gap between columns any more.
fn narrows(gap: &mut (f64, f64), row: &Row, least: f64) -> bool {
    let (mut free, mut from) = ((0., 0.), gap.0);
    let taken = row.words.iter().filter(|word| word.to > gap.0 && word.from < gap.1);
    for (begins, ends) in taken.map(|word| (word.from, word.to)).chain([(gap.1, gap.1)]) {
        if begins - from > free.1 - free.0 {
            free = (from, begins);
        }
        from = from.max(ends);
    }
    let is_gap = free.1 - free.0 >= least;
    if is_gap {
        *gap = free;
    }
    is_gap
}

/// The words of a row on either side of `at`.
fn sides(row: &Row, at: f64) -> (&[Word], &[Word]) {
    row.words.split_at(row.words.partition_point(|word| word.to <= at))
}

fn width(words: &[Word]) -> f64 {
    words.last().map_or(0., |last| last.to - words[0].from)
}

/// From where to where the rows of a column go.
struct Extent {
    from: f64,
    to: f64,
}

impl Extent {
    fn of<'a>(rows: impl Iterator<Item = &'a [Word]>) -> Self {
        let mut extent = Self {
            from: f64::INFINITY,
            to: f64::NEG_INFINITY,
        };
        for row in rows {
            let (Some(first), Some(last)) = (row.first(), row.last()) else {
                continue;
            };
            (extent.from, extent.to) = (extent.from.min(first.from), extent.to.max(last.to));
        }
        extent
    }

    fn width(&self) -> f64 {
        self.to - self.from
    }

    /// Whether `row` begins where the column does; so does one without a word.
    fn begins(&self, row: &[Word], near: f64) -> bool {
        row.first().is_none_or(|first| first.from - self.from < near)
    }

    fn ends(&self, row: &[Word], near: f64) -> bool {
        row.last().is_none_or(|last| self.to - last.to < near)
    }
}

/// `of` without a page's header over the two columns at `at`, or its footer under them.
fn without_headers(rows: &[Row], mut of: Range<usize>, at: f64) -> Range<usize> {
    let gap = |upper: usize| (rows[upper + 1].base - rows[upper].base) / PARAGRAPH;
    let is_apart = |upper: usize| gap(upper) > rows[upper].size;
    for _ in 0..MOST_HEADERS {
        if of.len() <= COLUMN_ROWS {
            break;
        }
        let (top, foot) = (is_apart(of.start), is_apart(of.end - 2));
        if !top && !foot {
            break;
        }
        let steps = rows[of.clone()].windows(2).map(|pair| pair[1].base - pair[0].base);
        let step = middling(steps.collect()).unwrap_or(0.);
        let sides = || rows[of.clone()].iter().map(|row| sides(row, at));
        let left = Extent::of(sides().map(|(left, _)| left));
        let right = Extent::of(sides().map(|(_, right)| right));
        let is_header = |row: usize| {
            let (one, other) = self::sides(&rows[row], at);
            let near = rows[row].size;
            width(one) < left.width() * HEADER_FILL
                && width(other) < right.width() * HEADER_FILL
                && !(left.begins(one, near) && right.begins(other, near))
                && !(left.ends(one, near) && right.ends(other, near))
        };
        let top = top && gap(of.start) > step && is_header(of.start);
        let foot = foot && gap(of.end - 2) > step && is_header(of.end - 1);
        of = of.start + usize::from(top)..of.end - usize::from(foot);
    }
    of
}

/// How many rows the shorter of the two columns at `at` has, where both are running text. One of them may hold a table
/// or a listing beside its text.
fn weight(rows: &[Row], at: f64) -> Option<usize> {
    let before = Side::of(rows.iter().map(|row| sides(row, at).0))?;
    let behind = Side::of(rows.iter().map(|row| sides(row, at).1))?;
    let is_text = before.is_running || behind.is_running;
    (is_text && before.rows.max(behind.rows) >= COLUMN_ROWS).then_some(before.rows.min(behind.rows))
}

/// The text on one side of a gap.
struct Side {
    rows: usize,
    /// It is running text as a whole: long enough, most rows whole and nearly as wide as the widest. The rows of a table
    /// have gaps, or short words.
    is_running: bool,
}

impl Side {
    /// `None` where it is no running text, and has no stretch of it either.
    fn of<'a>(rows: impl Iterator<Item = &'a [Word]>) -> Option<Self> {
        struct Line {
            chars: f64,
            wide: f64,
            whole: bool,
        }
        let lines: Vec<Line> = rows
            .filter(|row| !row.is_empty())
            .map(|row| Line {
                chars: row.iter().map(|word| word.text.chars().count() + 1).sum::<usize>() as f64,
                wide: width(row),
                whole: gaps(row)[1..].iter().all(|gap| *gap < CELL_GAP),
            })
            .collect();
        let count = lines.len();
        let least = if count < FEW_ROWS { FEW_ROWS_CHARS } else { COLUMN_CHARS };
        let full = lines.iter().map(|line| line.wide).fold(0., f64::max) * COLUMN_FILL;
        let whole = lines.iter().filter(|line| line.whole).count();
        let is_more = |of: fn(&Line) -> f64, least: f64| {
            middling(lines.iter().map(of).collect()).is_some_and(|middling| middling >= least)
        };
        let is_running = count >= LAST_ROWS
            && whole * 3 > count * 2
            && is_more(|line| line.chars, least as f64)
            && is_more(|line| line.wide, full);
        let is_text = |line: &Line| line.whole && line.wide >= full && line.chars >= FEW_ROWS_CHARS as f64;
        // A short row here and there ends a paragraph, two are something else.
        let (mut stretch, mut longest, mut short) = (0, 0, 0);
        for line in &lines {
            (stretch, short) = match (is_text(line), short) {
                (true, _) => (stretch + 1, 0),
                (false, 0) => (stretch, 1),
                (false, _) => (0, 0),
            };
            longest = longest.max(stretch);
        }
        let side = Self {
            rows: count,
            is_running,
        };
        (is_running || longest >= COLUMN_ROWS).then_some(side)
    }
}
