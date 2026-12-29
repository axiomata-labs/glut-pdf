//! Rows of words as lines of text: the cells of a table under each other, a listing with its indents, a list with its
//! depth.

use crate::layout::{CELL_GAP, PARAGRAPH, Row, WORD_GAP, Word, is_pitch, middling};
use crate::order::{self, in_order};
use crate::table::{Cell, Edges, Grid};

/// Two numbers farther apart than this are in two cells: no space between the digits of one is as wide.
const NUMBERS_GAP: f64 = 0.6;
/// So many letters or more, each apart from the next by less than this, are one word set wide.
const SPACED: usize = 4;
const SPACED_GAP: f64 = 0.5;
/// The rows of a table stand no farther apart than this, in the common step from row to row and in their size.
const NEAR: f64 = 2.2;
const NEAR_SIZE: f64 = 3.;
/// So many rows of a single cell may come one after the other in a table, those not counted that go on with a cell.
const MOST_SINGLE: usize = 3;
/// How far a list is set in to be one within another, at the least and at the most, in the size of its letters.
const DEEPER: f64 = 0.8;
const MOST_DEEPER: f64 = 6.;
/// More lists within each other are written as if they were so many.
const MOST_LISTS: usize = 8;
/// More spaces between two words of a listing are written as so many.
const MOST_SPACES: usize = 80;
/// What takes a power beside single letters; behind any other word a small number names a note.
const POWERED: [&str; 15] = [
    "mc", "nm", "µm", "μm", "mm", "cm", "dm", "km", "ft", "yd", "sin", "cos", "tan", "log", "ln",
];
/// So many dots or more lead the eye to a page's number.
const LEAST_DOTS: usize = 4;
const MOST_PAGE: usize = 7;

/// How a row is written.
enum Form {
    Plain,
    /// Of letters all as wide as `pitch`: each stands where it stands, from `left` on.
    Listing {
        left: f64,
        pitch: f64,
    },
    /// Of the table that begins with row `table`, with a place for each cell.
    Cells {
        table: usize,
        cells: Vec<String>,
    },
    /// The beginning of an entry of a list, so many lists deep.
    Entry(usize),
}

/// Writes rows one below the other, with a free line where one paragraph ends.
pub fn write(rows: &[Row], from_right: bool, out: &mut String) {
    let steps = rows.windows(2).map(|pair| pair[1].base - pair[0].base);
    let step = middling(steps.collect()).unwrap_or(f64::INFINITY);
    let cells: Vec<Vec<Cell>> = rows.iter().map(cells).collect();
    let mut forms: Vec<Form> = rows.iter().map(|_| Form::Plain).collect();
    listings(rows, &mut forms);
    tables(rows, &cells, step, &mut forms);
    if !from_right {
        lists(rows, &mut forms);
    }
    let votes = cells.iter().flatten().map(|cell| order::votes_for_mirrored(&cell.text));
    let is_mirrored = votes.sum::<i32>() > 0;
    let mut before: Option<&Row> = None;
    // The table of the last row of several cells.
    let mut beside: Option<Option<usize>> = None;
    for ((row, cells), form) in rows.iter().zip(cells).zip(forms) {
        let table = match form {
            Form::Cells { table, .. } => Some(table),
            _ => None,
        };
        // The columns of one table say nothing of the next one's.
        let is_other = cells.len() > 1 && beside.is_some_and(|beside| beside != table);
        if cells.len() > 1 {
            beside = Some(table);
        }
        let is_apart = |before: &Row| row.base - before.base > step.max(before.size) * PARAGRAPH;
        if is_other || before.is_some_and(is_apart) {
            out.push('\n');
        }
        let is_listing = matches!(form, Form::Listing { .. });
        let mut cells: Vec<String> = match form {
            Form::Listing { left, pitch } => vec![listed(row, left, pitch)],
            Form::Cells { cells, .. } => cells,
            Form::Entry(depth) => {
                out.push_str(&"  ".repeat(depth));
                cells.into_iter().map(|cell| cell.text).collect()
            }
            Form::Plain => cells.into_iter().map(|cell| cell.text).collect(),
        };
        if from_right {
            cells.reverse();
        }
        let line = cells
            .iter()
            .map(|cell| in_order(cell, is_mirrored))
            .collect::<Vec<String>>()
            .join("\t");
        if is_listing {
            out.push_str(line.trim_end());
        } else {
            out.push_str(&without_leaders(&line));
        }
        out.push('\n');
        before = Some(row);
    }
}

/// The words of a row, with those far from each other in cells of their own.
fn cells(row: &Row) -> Vec<Cell> {
    let is_stretched = is_stretched(&row.words);
    let goes_on = |before: &Word, word: &Word, gap: f64| {
        let is_number = before.text.ends_with(is_of_number) && word.text.starts_with(is_of_number);
        is_stretched || gap < if is_number { NUMBERS_GAP } else { CELL_GAP }
    };
    let mut cells: Vec<Cell> = Vec::new();
    let mut last: Option<&Word> = None;
    for ((word, gap), is_spaced) in row.words.iter().zip(gaps(&row.words)).zip(spaced(&row.words)) {
        let before = last.filter(|before| goes_on(before, word, gap));
        let (Some(cell), Some(before)) = (cells.last_mut(), before) else {
            cells.push(Cell {
                from: word.from,
                to: word.to,
                text: word.text.clone(),
            });
            last = Some(word);
            continue;
        };
        if before.parted_after || word.parted_before || (gap >= WORD_GAP && !is_spaced) {
            cell.text.push(' ');
            cell.text.push_str(&word.text);
        } else {
            match raised(before, word) {
                Some(Raised::Power) => cell.text.extend(["^", &word.text]),
                Some(Raised::Mark) => cell.text.extend(["[", &word.text, "]"]),
                None => cell.text.push_str(&word.text),
            }
        }
        cell.to = cell.to.max(word.to);
        last = Some(word);
    }
    cells
}

/// How far each word stands from what reaches farthest before it, in the size of the larger. A sign may lie within a
/// word, and the next one follows the word. Nothing is before the first.
pub fn gaps(words: &[Word]) -> Vec<f64> {
    let mut reach = f64::NEG_INFINITY;
    let mut size = 0.;
    let gap = words.iter().map(|word| {
        let gap = (word.from - reach) / word.size.max(size);
        (reach, size) = (reach.max(word.to), word.size);
        gap
    });
    gap.collect()
}

/// Whether a number may begin or end with `letter`.
fn is_of_number(letter: char) -> bool {
    letter.is_ascii_digit() || "%€$£+-−".contains(letter)
}

/// Whether the words are a line pulled apart to fill its column: any two are as far from each other, but for the end of a
/// sentence. The cells of a table are not where their words are of several lengths.
fn is_stretched(words: &[Word]) -> bool {
    let gaps = &gaps(words)[1..];
    let Some(common) = middling(gaps.to_vec()).filter(|_| gaps.len() > 2) else {
        return false;
    };
    let is_common = |(gap, before): (&f64, &Word)| {
        let is_end = before.text.ends_with(['.', '!', '?', ':']);
        (gap - common).abs() < common * 0.02 || (is_end && *gap > common && *gap < common + CELL_GAP / 2.)
    };
    let wide = || words.iter().map(|word| word.to - word.from);
    let are_several = wide().fold(0., f64::max) > wide().fold(f64::INFINITY, f64::min) * 1.2;
    are_several
        && words.iter().all(|word| word.text.contains(char::is_alphabetic))
        && gaps.iter().zip(words).all(is_common)
}

/// Which words are but the next letter of a word set wide ("A N N U A L"), so no space is before them.
fn spaced(words: &[Word]) -> Vec<bool> {
    let is_letter = |word: &Word| {
        let mut letters = word.text.chars();
        letters.next().is_some_and(char::is_alphabetic) && letters.next().is_none()
    };
    let mut is_spaced = vec![false; words.len()];
    let gaps = gaps(words);
    let mut from = 0;
    while from < words.len() {
        let goes_on = |at: &usize| is_letter(&words[at - 1]) && is_letter(&words[*at]) && gaps[*at] < CELL_GAP;
        let end = (from + 1..words.len()).find(|at| !goes_on(at)).unwrap_or(words.len());
        if end - from >= SPACED {
            for at in from + 1..end {
                is_spaced[at] = gaps[at] < SPACED_GAP;
            }
        }
        from = end;
    }
    is_spaced
}

/// What a number is that is set small and high behind a word.
#[derive(Debug, PartialEq, Eq)]
enum Raised {
    /// Ten to the sixth is not a hundred and six.
    Power,
    /// It names a note.
    Mark,
}

/// Whether `next` stands small and high behind `last`, and as what: a power behind a number, a bracket or a sign such as
/// `m` or `mc`, a mark behind a word or a year.
fn raised(last: &Word, next: &Word) -> Option<Raised> {
    let is_raised = next.size < last.size * 0.85 && last.base - next.base > last.size * 0.2;
    let number = next.text.trim_start_matches(['-', '−']);
    if !is_raised || !number.starts_with(|letter: char| letter.is_ascii_digit()) {
        return None;
    }
    let base = &last.text[last.text.trim_end_matches(char::is_alphanumeric).len()..];
    let letters = base.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let is_year = base.len() == 4 && (base.starts_with("19") || base.starts_with("20"));
    let takes_power = if letters.is_empty() {
        last.text.ends_with(')') || (!base.is_empty() && !is_year && next.text != "1")
    } else {
        letters.chars().count() == 1 || POWERED.contains(&letters)
    };
    if takes_power {
        return Some(Raised::Power);
    }
    let is_mark = next.text.chars().all(|letter| letter.is_ascii_digit() || letter == ',');
    is_mark.then_some(Raised::Mark)
}

/// Finds the listings: rows whose letters are all as wide as each other, the narrow ones too.
fn listings(rows: &[Row], forms: &mut [Form]) {
    let pitches: Vec<Option<f64>> = rows.iter().map(pitch).collect();
    let mut from = 0;
    while from < rows.len() {
        let Some(pitch) = pitches[from] else {
            from += 1;
            continue;
        };
        let goes_on = |at: &usize| pitches[*at].is_some_and(|other| is_pitch(pitch, other));
        let end = (from..rows.len()).find(|at| !goes_on(at)).unwrap_or(rows.len());
        let words = || rows[from..end].iter().flat_map(|row| numbered(row).1);
        let has = |is: fn(char) -> bool| words().any(|word| word.text.contains(is));
        // Of a common typeface these would not be equally wide.
        let is_listing =
            has(|letter| "ijltf.,:;|!'()[]{}".contains(letter)) && has(|letter| "aemnosuw".contains(letter));
        if is_listing && are_counted(&rows[from..end]) {
            let left = words().map(|word| word.from).fold(f64::INFINITY, f64::min);
            forms[from..end].fill_with(|| Form::Listing { left, pitch });
        }
        from = end;
    }
}

/// The number of a listing's line where the row has one, of another typeface than the listing, and its other words.
fn numbered(row: &Row) -> (Option<&Word>, &[Word]) {
    let is_alike = |one: &Word, other: &Word| Some(is_pitch(one.pitch?, other.pitch?));
    match row.words.split_first() {
        Some((first, rest))
            if first.text.chars().all(|letter| letter.is_ascii_digit())
                && rest.first().is_some_and(|next| is_alike(first, next) != Some(true)) =>
        {
            (Some(first), rest)
        }
        _ => (None, &row.words),
    }
}

/// Whether the numbers of the rows, if there are any, count them.
fn are_counted(rows: &[Row]) -> bool {
    let numbers = rows.iter().filter_map(|row| numbered(row).0);
    let numbers: Vec<Option<u64>> = numbers.map(|number| number.text.parse().ok()).collect();
    // An empty line may have its number left out.
    let is_next = |pair: &[Option<u64>]| pair[0] < pair[1] && pair[1] <= pair[0].map(|number| number + 3);
    numbers.is_empty() || (numbers.len() > 1 && numbers.windows(2).all(is_next))
}

/// How wide the letters of a row are, where all are as wide as each other.
fn pitch(row: &Row) -> Option<f64> {
    let words = numbered(row).1;
    let first = words.first()?.pitch?;
    let is_alike = |word: &Word| word.pitch.is_some_and(|other| is_pitch(first, other));
    words.iter().all(is_alike).then_some(first)
}

/// A row of a listing, its words as far from each other as they stand.
fn listed(row: &Row, left: f64, pitch: f64) -> String {
    let (number, words) = numbered(row);
    let mut out = number.map_or_else(String::new, |number| format!("{} ", number.text));
    let mut reach = left;
    for (at, word) in words.iter().enumerate() {
        let spaces = ((word.from - reach) / pitch).round().max(0.) as usize;
        let spaces = spaces.min(MOST_SPACES);
        out.push_str(&" ".repeat(spaces.max(usize::from(at > 0))));
        out.push_str(&word.text);
        reach = word.to;
    }
    out
}

/// Finds the tables, and the place of each cell in them.
fn tables(rows: &[Row], cells: &[Vec<Cell>], step: f64, forms: &mut [Form]) {
    let is_free = |at: usize, forms: &[Form]| matches!(forms[at], Form::Plain);
    let is_near = |at: usize| {
        let far = rows[at].base - rows[at - 1].base;
        far <= (step * NEAR).max(rows[at].size * NEAR_SIZE)
    };
    let mut from = 0;
    while from < rows.len() {
        if cells[from].len() < 2 || !is_free(from, forms) {
            from += 1;
            continue;
        }
        let mut edges = Edges::of(&cells[from], rows[from].size);
        let (mut table, mut end, mut single) = (vec![from], from + 1, 0);
        while end < rows.len() && is_free(end, forms) && is_near(end) && single <= MOST_SINGLE {
            let is_in_line = edges.takes(&cells[end]);
            if cells[end].len() > 1 {
                if !is_in_line {
                    break;
                }
                edges.add(&cells[end]);
                single = 0;
            } else if !is_in_line {
                single += 1;
            }
            if is_in_line {
                table.push(end);
            }
            end += 1;
        }
        for (at, placed) in table.iter().zip(placed(&table, cells).into_iter().flatten()) {
            forms[*at] = Form::Cells {
                table: from,
                cells: placed,
            };
        }
        from = end;
    }
}

/// The cells of the rows `table`, each in its place, where they are a table.
fn placed(table: &[usize], cells: &[Vec<Cell>]) -> Option<Vec<Vec<String>>> {
    let rows: Vec<Vec<Cell>> = table.iter().map(|at| cells[*at].clone()).collect();
    // The entries of a list, each with its dot or number set apart from its text.
    let mut several = rows.iter().filter(|row| row.len() > 1);
    if several.all(|row| row.len() == 2 && is_bullet(&row[0].text)) {
        return None;
    }
    let grid = Grid::of(&rows)?;
    rows.iter().map(|row| grid.places(row)).collect()
}

/// Finds the entries of lists, and how deep each list lies in others.
fn lists(rows: &[Row], forms: &mut [Form]) {
    // Where the entries of the lists begin that the row is in, the outermost first.
    let mut open: Vec<f64> = Vec::new();
    for (row, form) in rows.iter().zip(forms) {
        let Some(first) = row.words.first().filter(|_| matches!(form, Form::Plain)) else {
            continue;
        };
        let (from, slight) = (first.from, row.size * DEEPER / 2.);
        if !is_bullet(&first.text) {
            // What goes on with an entry is set in as far.
            let lists = open.partition_point(|list| *list < from - slight);
            if open.first().is_some_and(|outer| from < outer - slight) {
                open.clear();
            } else if lists > 1 {
                *form = Form::Entry((lists - 1).min(MOST_LISTS));
            }
            continue;
        }
        open.retain(|list| *list < from + slight);
        match open.last() {
            Some(last) if from - last < slight * 2. => {}
            Some(last) if from - last < row.size * MOST_DEEPER => open.push(from),
            _ => open = vec![from],
        }
        if open.len() > 1 {
            *form = Form::Entry((open.len() - 1).min(MOST_LISTS));
        }
    }
}

/// Whether a word begins an entry of a list: a dot or a dash, `1.`, `a)`, `(iv)`.
fn is_bullet(word: &str) -> bool {
    if matches!(word, "•" | "◦" | "▪" | "‣" | "·" | "○" | "■" | "-" | "–" | "—" | "*") {
        return true;
    }
    let Some(name) = word.strip_suffix(['.', ')']) else {
        return false;
    };
    let name = name.strip_prefix('(').unwrap_or(name);
    let is_number = name.chars().all(|letter| letter.is_ascii_digit()) && name.len() <= 3;
    let is_letter = name.chars().count() == 1 && name.chars().all(char::is_alphabetic);
    !name.is_empty() && (is_number || is_letter || (is_roman(name) && name.len() <= 5))
}

fn is_roman(name: &str) -> bool {
    name.chars().all(|letter| "ivxlcIVXLC".contains(letter))
}

/// A line without the row of dots that leads the eye to a page's number.
fn without_leaders(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find('.') {
        let leads = |letter: char| !matches!(letter, '.' | ' ' | '\t');
        let end = rest[at..].find(leads).map_or(rest.len(), |end| at + end);
        let dots = rest[at..end].matches('.').count();
        if dots >= LEAST_DOTS && is_page(&rest[end..]) {
            out.push_str(rest[..at].trim_end());
            out.push_str(" … ");
        } else {
            out.push_str(&rest[..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.trim_end().to_owned()
}

/// Whether nothing comes in `rest` before the next cell but the name of a page, as `12`, `iv` or `A-3`.
fn is_page(rest: &str) -> bool {
    let name: String = rest
        .chars()
        .take_while(|letter| *letter != '\t')
        .take(MOST_PAGE + 1)
        .collect();
    let name = name.trim_end();
    let is_short = name.chars().count() <= MOST_PAGE
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || "-–.".contains(letter));
    is_short && (is_roman(name) || name.contains(|letter: char| letter.is_ascii_digit()))
}
