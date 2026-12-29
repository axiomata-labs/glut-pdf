//! The columns of a table, told from the places of its cells: an empty cell leaves no mark in a PDF, and without its
//! place kept a credit would be read as a debit. A wrong place is worse than none, so where it is not clear there is no
//! table.

use std::cmp::Reverse;
use std::collections::HashSet;

/// More columns are none of a table one reads, and one of more rows is taken for several.
const MOST_COLUMNS: usize = 40;
const MOST_ROWS: usize = 500;
/// A cell stands in a column where the narrower of the two shares this much of its width.
const SHARED: f64 = 0.3;

/// Words side by side, from where to where.
#[derive(Debug, Clone)]
pub struct Cell {
    pub from: f64,
    pub to: f64,
    pub text: String,
}

impl Cell {
    fn middle(&self) -> f64 {
        (self.from + self.to) / 2.
    }
}

/// The lines the cells of a table stand on: where they begin, end or have their middle.
pub struct Edges {
    left: f64,
    size: f64,
    begins: HashSet<i64>,
    middles: HashSet<i64>,
    ends: HashSet<i64>,
    /// How many cells the first row has, and how many rows there are.
    first: usize,
    rows: usize,
}

impl Edges {
    pub fn of(row: &[Cell], size: f64) -> Self {
        let mut edges = Self {
            left: f64::INFINITY,
            size,
            begins: HashSet::new(),
            middles: HashSet::new(),
            ends: HashSet::new(),
            first: row.len(),
            rows: 0,
        };
        edges.add(row);
        edges
    }

    pub fn add(&mut self, row: &[Cell]) {
        for cell in row {
            self.left = self.left.min(cell.from);
            self.begins.insert(self.line(cell.from));
            self.middles.insert(self.line(cell.middle()));
            self.ends.insert(self.line(cell.to));
        }
        self.rows += 1;
    }

    fn line(&self, at: f64) -> i64 {
        (at / self.size * 2.).round() as i64
    }

    /// Whether `row` goes on with the table: one of its cells beside the first column stands in line with others. Under
    /// the first row, its headings, it need not: numbers may be set to the right of them.
    pub fn takes(&self, row: &[Cell]) -> bool {
        let is_near = |lines: &HashSet<i64>, at: f64| (-1..=1).any(|off| lines.contains(&(self.line(at) + off)));
        let mut beside = row.iter().filter(|cell| cell.from > self.left + self.size);
        let is_in_line = beside.any(|cell| {
            is_near(&self.begins, cell.from)
                || is_near(&self.ends, cell.to)
                || (row.len() > 1 && is_near(&self.middles, cell.middle()))
        });
        // The names of the rows may have no heading.
        let is_named = row[0].from < self.left - self.size;
        let columns = self.first + usize::from(is_named);
        let is_headed = self.rows == 1
            && columns > 2
            && (2..=columns).contains(&row.len())
            && (is_named || is_near(&self.begins, row[0].from));
        self.rows < MOST_ROWS && (is_in_line || is_headed)
    }
}

/// A column, and which rows have a cell in it.
#[derive(Clone)]
struct Column {
    from: f64,
    to: f64,
    rows: Vec<bool>,
}

impl Column {
    fn has(&self, cell: &Cell) -> bool {
        let shared = cell.to.min(self.to) - cell.from.max(self.from);
        shared > 0. && shared >= (self.to - self.from).min(cell.to - cell.from) * SHARED
    }

    fn join(&mut self, other: &Self) {
        (self.from, self.to) = (self.from.min(other.from), self.to.max(other.to));
        for (row, other) in self.rows.iter_mut().zip(&other.rows) {
            *row |= other;
        }
    }
}

/// The columns of a table, from the left.
pub struct Grid(Vec<Column>);

impl Grid {
    /// The columns of the rows with these cells; `None` where it is not clear which they are.
    pub fn of(rows: &[Vec<Cell>]) -> Option<Self> {
        let most = rows.iter().map(Vec::len).max()?;
        let several = rows.iter().filter(|row| row.len() > 1).count();
        // Two rows of two cells may be anything, and long text with a word beside it here and there is text.
        let is_two = most == 2 && (several == 2 || several * 3 < rows.len() * 2);
        if most < 2 || several < 2 || is_two {
            return None;
        }
        // The fullest rows tell the most: against them it shows which cell goes over several columns.
        let mut order: Vec<usize> = (0..rows.len()).filter(|row| rows[*row].len() > 1).collect();
        order.sort_by_key(|row| Reverse(rows[*row].len()));
        let mut columns: Vec<Column> = Vec::new();
        for row in order {
            for cell in &rows[row] {
                add(&mut columns, cell, row, rows.len())?;
            }
        }
        with_heads(&columns).map(Self)
    }

    /// The text of a row's cells, each in its column's place; one over several stands in the first of them. `None` where
    /// two stand in the same.
    pub fn places(&self, row: &[Cell]) -> Option<Vec<String>> {
        let mut placed = Vec::new();
        for cell in row {
            let has = self.0.iter().position(|column| column.has(cell));
            // Only a heading set over the middle of several stands in none.
            let before = || self.0.partition_point(|column| column.from <= cell.from).checked_sub(1);
            let at = has.or_else(before)?;
            if at < placed.len() {
                return None;
            }
            placed.resize(at, String::new());
            placed.push(cell.text.clone());
        }
        Some(placed)
    }
}

/// Adds a cell of `row` to the column it stands in, or as one of its own; `None` where the rows are no table.
fn add(columns: &mut Vec<Column>, cell: &Cell, row: usize, rows: usize) -> Option<()> {
    let mut own = Column {
        from: cell.from,
        to: cell.to,
        rows: vec![false; rows],
    };
    own.rows[row] = true;
    let over: Vec<usize> = (0..columns.len()).filter(|at| columns[*at].has(cell)).collect();
    let Some(first) = over.first().copied() else {
        let at = columns.partition_point(|column| column.from < cell.from);
        columns.insert(at, own);
        return (columns.len() <= MOST_COLUMNS).then_some(());
    };
    let is_shared = |row: &usize| over.iter().filter(|at| columns[**at].rows[*row]).count() > 1;
    if over.len() > 1 && (0..rows).any(|row| is_shared(&row)) {
        // It goes over several columns.
        return Some(());
    }
    if over.iter().any(|at| columns[*at].rows[row]) {
        return None;
    }
    for at in over[1..].iter().rev() {
        let other = columns.remove(*at);
        own.join(&other);
    }
    columns[first].join(&own);
    Some(())
}

/// On which side of its heading a column's text stands, where the two have no place in common.
#[derive(Clone, Copy)]
enum Side {
    Before,
    Behind,
}

/// The columns with those joined that hold a heading alone and what stands under it: a heading may be set to the left
/// and its numbers to the right. In one table all are set the same way; `None` where it does not show which.
fn with_heads(columns: &[Column]) -> Option<Vec<Column>> {
    let is_head = |column: &Column| column.rows[0];
    let is_whole = |column: &Column| is_head(column) && column.rows[1..].contains(&true);
    // The names of a table's rows often have no heading.
    let names = usize::from(!is_head(columns.first()?));
    let joined = |side: Side| {
        let mut out = columns[..names].to_vec();
        for run in columns[names..].chunk_by(|one, other| !is_whole(one) && !is_whole(other)) {
            if run.iter().any(is_head) && !run.iter().all(is_head) {
                out.extend(pairs(run, is_head, side)?);
            } else {
                out.extend_from_slice(run);
            }
        }
        Some(out)
    };
    match (joined(Side::Behind), joined(Side::Before)) {
        (Some(one), Some(other)) if one.len() == other.len() && is_same(&one, &other) => Some(one),
        (Some(only), None) | (None, Some(only)) => Some(only),
        _ => None,
    }
}

fn is_same(one: &[Column], other: &[Column]) -> bool {
    one.iter().zip(other).all(|(one, other)| one.rows == other.rows)
}

/// The columns of `run` with each heading joined to the text on that `side` of it; `None` where text is left without
/// one.
fn pairs(run: &[Column], is_head: impl Fn(&Column) -> bool, side: Side) -> Option<Vec<Column>> {
    let mut out: Vec<Column> = Vec::new();
    // Whether the last of `out` is a heading, or text, that has not found the other yet.
    let mut is_open = false;
    for column in run {
        let comes_first = match side {
            Side::Behind => is_head(column),
            Side::Before => !is_head(column),
        };
        match (comes_first, is_open) {
            (false, true) => {
                out.last_mut()?.join(column);
                is_open = false;
            }
            (false, false) if !is_head(column) => return None,
            (true, true) if !is_head(column) => return None,
            _ => {
                out.push(column.clone());
                is_open = comes_first;
            }
        }
    }
    let is_left = matches!(side, Side::Before) && is_open;
    (!is_left).then_some(out)
}
