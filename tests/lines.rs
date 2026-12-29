//! How the rows of a page are written: tables with their cells, listings with their indents, lists with their depth.

mod made;

use made::{file, sheet, words};
use pdf::file::File;

/// The words of the one page `paints` makes.
fn written(paints: &str) -> String {
    let file = File::open(file(&[sheet(paints)], "", "", &[])).expect("a PDF");
    let read = file.read((1, 0), 1, 27_000).expect("read");
    read.pieces.into_iter().next().expect("a page").text
}

/// Rows from `y` down, each cell at its place of `at`; an empty one leaves nothing.
fn table<const N: usize>(y: f64, at: [f64; N], rows: &[[&str; N]]) -> String {
    let row = |(down, cells): (usize, &[&str; N])| -> String {
        let cells = cells.iter().zip(at).filter(|(cell, _)| !cell.is_empty());
        cells
            .map(|(cell, x)| words(x, y - 13. * down as f64, 10., cell))
            .collect()
    };
    rows.iter().enumerate().map(row).collect()
}

/// Rows from the top, each with its place from the left.
fn rows(rows: &[(f64, &str)]) -> String {
    let row = |(down, (x, says)): (usize, &(f64, &str))| words(*x, 700. - 13. * down as f64, 10., says);
    rows.iter().enumerate().map(row).collect()
}

#[test]
fn a_table_is_read_across_with_its_cells_apart() {
    let row = |y: f64, cells: [&str; 4]| -> String {
        let at = [50., 80., 380., 480.];
        cells.iter().zip(at).map(|(cell, x)| words(x, y, 10., cell)).collect()
    };
    let paints = [
        words(50., 780., 18., "Invoice"),
        row(700., ["1", "Bicycle repaired, brakes set anew", "49.00", "49.00"]),
        row(686., ["2", "Tube", "7.50", "15.00"]),
        row(672., ["3", "Work \\(hours\\)", "60.00", "90.00"]),
        row(658., ["4", "Light", "20.00", "20.00"]),
    ];
    let table = "1\tBicycle repaired, brakes set anew\t49.00\t49.00\n2\tTube\t7.50\t15.00\n";
    let text = written(&paints.concat());
    assert!(text.starts_with("Invoice\n\n"), "{text}");
    assert!(text.contains(table), "{text}");
}

#[test]
fn a_table_of_long_cells_is_read_across() {
    let rows = [
        ("Keep every file", "nothing is ever lost, and it takes a lot of room"),
        ("Keep the last ten of each", "a few are lost"),
        ("Throw all old ones away", "saves a great deal of room, for good"),
        ("Ask", "slow, but safe"),
    ];
    let row = |(at, (name, says)): (usize, &(&str, &str))| {
        let y = 700. - 14. * at as f64;
        words(50., y, 10., name) + &words(250., y, 10., says)
    };
    let text = written(&rows.iter().enumerate().map(row).collect::<String>());
    let whole: String = rows.iter().map(|(name, says)| format!("{name}\t{says}\n")).collect();
    assert_eq!(text, whole);
}

#[test]
fn a_word_set_wide_is_one_word() {
    let wide = |words: &str| written(&format!("BT /F 14 Tf 3 Tc 50 700 Td ({words}) Tj ET"));
    assert_eq!(wide("ANNUAL REPORT"), "ANNUAL REPORT\n");
    assert_eq!(written(&words(50., 700., 10., "a b c d")), "a b c d\n");
}

#[test]
fn the_dots_that_lead_to_a_page_number_are_left_out() {
    let dots = ". ".repeat(40);
    let text = written(&words(50., 700., 10., &format!("1.2 Brakes {dots} 17")));
    assert_eq!(text, "1.2 Brakes … 17\n");
    assert_eq!(
        written(&words(50., 700., 10., "So... it goes on, v1.2.3")),
        "So... it goes on, v1.2.3\n"
    );
}

#[test]
fn a_script_read_from_the_right_is_read_from_the_right() {
    // The file paints the letters from the left, as they stand; the first one read stands on the right.
    let text = written("BT /H 12 Tf 50 700 Td (dcba) Tj /F 12 Tf ( 2026 ) Tj /H 12 Tf (ab) Tj ET");
    assert_eq!(text, "בא 2026 אבגד\n");
    let table = |words: [&str; 2]| words.map(|word| format!("({word}) Tj")).join(" 200 0 Td ");
    let text = written(&format!("BT /H 12 Tf 50 700 Td {} ET", table(["ab", "cd"])));
    assert_eq!(text, "דג\tבא\n", "the cell on the right is the first");
}

#[test]
fn an_empty_cell_keeps_its_place() {
    let account = [
        ["Date", "Text", "Debit", "Credit", "Balance"],
        ["1 March", "Rent", "900.00", "", "100.00"],
        ["2 March", "Salary", "", "1900.00", "2000.00"],
    ];
    assert_eq!(
        written(&table(700., [50., 120., 340., 420., 500.], &account)),
        "Date\tText\tDebit\tCredit\tBalance\n1 March\tRent\t900.00\t\t100.00\n2 March\tSalary\t\t1900.00\t2000.00\n"
    );
}

#[test]
fn numbers_set_to_the_right_of_their_headings_are_under_them() {
    let paints = [
        table(700., [50., 120., 300., 400.], &[["Date", "Text", "Debit", "Credit"]]),
        table(
            687.,
            [50., 120., 355., 455.],
            &[
                ["1.3.", "Rent", "900.00", ""],
                ["2.3.", "Salary", "", "2500.00"],
                ["3.3.", "Power", "80.00", ""],
            ],
        ),
    ];
    assert_eq!(
        written(&paints.concat()),
        "Date\tText\tDebit\tCredit\n1.3.\tRent\t900.00\n2.3.\tSalary\t\t2500.00\n3.3.\tPower\t80.00\n"
    );
}

/// Where a cell of `says` begins in a column from `x` on that is `wide`: at its left, in its middle or at its right.
fn set(x: f64, wide: f64, how: usize, says: &str) -> f64 {
    // Digits are all as wide as each other in Helvetica, and a dot is half of one.
    let own: f64 = says.chars().map(|letter| if letter == '.' { 2.78 } else { 5.56 }).sum();
    x + (wide - own) * how as f64 / 2.
}

#[test]
fn no_number_is_under_another_heading_than_its_own() {
    const RUNS: usize = 150;
    // The same numbers in every run, for a failure to be found again.
    let mut state = 20_261_229_u64;
    let mut next = |below: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    let mut told = 0;
    for run in 0..RUNS {
        let (columns, rows, heading, number) = (2 + next(4), 3 + next(6), next(3), next(3));
        let heads: Vec<String> = (0..columns).map(|column| format!("90{column}")).collect();
        let place = |column: usize| 160. + 80. * column as f64;
        let mut paints: String = (0..columns)
            .map(|column| {
                words(
                    set(place(column), 62., heading, &heads[column]),
                    780.,
                    10.,
                    &heads[column],
                )
            })
            .collect();
        let mut whole = vec![format!("\t{}", heads.join("\t"))];
        for row in 0..rows {
            let y = 766. - 14. * row as f64;
            paints += &words(50., y, 10., "Name of it");
            let mut line = "Name of it".to_owned();
            for column in 0..columns {
                line.push('\t');
                if next(10) < 4 {
                    continue;
                }
                let says = format!("{}{row}{column}.5", "7".repeat(next(5)));
                paints += &words(set(place(column), 62., number, &says), y, 10., &says);
                line += &says;
            }
            whole.push(line.trim_end().to_owned());
        }
        let text = written(&paints);
        told += usize::from(text.lines().eq(whole.iter()));
        let lines: Vec<Vec<&str>> = text.lines().map(|line| line.split('\t').collect()).collect();
        // Only where cells are left out does a line say which column a number is in, down to the end of the table.
        if !text.contains("\t\t") || text.contains("\n\n") {
            continue;
        }
        for cell in lines[1..].iter().flat_map(|line| line.iter().enumerate().skip(1)) {
            let (at, says) = cell;
            let own = says.strip_suffix(".5").and_then(|says| says.chars().last());
            let head = lines[0].get(at).and_then(|head| head.chars().last());
            assert!(
                own.is_none() || own == head,
                "run {run}, {says}:\n{text}\nfor\n{whole:#?}"
            );
        }
    }
    assert!(told * 4 > RUNS * 3, "{told} of {RUNS} were told as they are");
}

#[test]
fn where_the_columns_are_not_clear_none_is_told() {
    // Two headings and three places for numbers: nobody can say which belong together.
    let paints = [
        table(700., [50., 120., 300., 400.], &[["Date", "Text", "In", "Out"]]),
        table(
            687.,
            [50., 120., 330.],
            &[["1.3.", "Rent", "9.00"], ["2.3.", "Fare", ""]],
        ),
        table(661., [50., 120., 365.], &[["3.3.", "Food", "8.00"]]),
        table(648., [50., 120., 435.], &[["4.3.", "Fine", "7.00"]]),
    ];
    let text = written(&paints.concat());
    assert!(
        text.contains("Rent\t9.00") && text.contains("Food\t8.00") && text.contains("Fine\t7.00"),
        "{text}"
    );
}

#[test]
fn a_table_under_another_has_its_own_columns() {
    let parts = [
        ["Part", "Qty", "Price", "Sum"],
        ["Bolt", "4", "1.00", "4.00"],
        ["Nut", "4", "0.50", "2.00"],
    ];
    let ship = [["Ship to", "Ann Example"], ["Carrier", "Post"], ["Terms", "30 days"]];
    let paints = table(700., [50., 200., 300., 400.], &parts) + &table(661., [50., 250.], &ship);
    let text = written(&paints);
    assert!(
        text.ends_with("2.00\n\nShip to\tAnn Example\nCarrier\tPost\nTerms\t30 days\n"),
        "{text}"
    );
}

#[test]
fn what_does_not_fit_into_a_cell_goes_on_under_it() {
    let prices = [
        ["Item", "Description", "Price"],
        ["A-1", "Stainless steel bracket for the", "12.00"],
        ["", "outer wall, with four screws and", ""],
        ["", "the plugs that go with them, in a", ""],
        ["", "bag of its own that can be closed", ""],
        ["", "again", ""],
        ["B-2", "Hinge", "3.00"],
        ["", "Sum", "15.00"],
    ];
    let text = written(&table(700., [50., 130., 420.], &prices));
    let whole: String = prices
        .iter()
        .map(|row| format!("{}\n", row.join("\t").trim_end()))
        .collect();
    assert_eq!(text, whole);
}

#[test]
fn cells_that_do_not_stand_under_each_other_are_no_table() {
    let text = written(&rows(&[(50., "Ann"), (300., "Bob")]).replace("687", "700"));
    assert_eq!(text, "Ann\tBob\n");
    let sign = table(
        700.,
        [50., 90.],
        &[["!", "Read"], ["", "this"], ["", "page"], ["", "now"], ["?", "Ask"]],
    );
    let sign = written(&(sign + &table(635., [50., 90.], &[["!", "Go"], ["", "on"], ["", "and"], ["", "on"]])));
    assert_eq!(sign, "!\tRead\nthis\npage\nnow\n?\tAsk\n!\tGo\non\nand\non\n");
}

#[test]
fn a_listing_keeps_its_indents() {
    let code = [
        "def total(items):",
        "    s = {'a':    1}  # so far",
        "    for i in items:",
        "        s += i",
        "    return s",
    ];
    let courier = |by_spaces: bool| {
        let line = |(down, line): (usize, &&str)| {
            let (says, y) = (line.trim_start(), 700. - 12. * down as f64);
            let indent = (line.len() - says.len()) as f64 * 6.;
            let (x, says) = if by_spaces { (50., *line) } else { (50. + indent, says) };
            words(x, y, 10., says).replace("/F", "/C")
        };
        written(&code.iter().enumerate().map(line).collect::<String>())
    };
    let whole: String = code.iter().map(|line| format!("{line}\n")).collect();
    assert_eq!((courier(true), courier(false)), (whole.clone(), whole));
}

#[test]
fn a_numbered_listing_keeps_its_indents_too() {
    let line = |(down, (number, x, says)): (usize, &(&str, f64, &str))| {
        let y = 700. - 12. * down as f64;
        words(30., y, 6., number) + &words(*x, y, 10., says).replace("/F", "/C")
    };
    let code = [("9", 50., "while (i < n) {"), ("10", 74., "i += 2;"), ("11", 50., "}")];
    let text = written(&code.iter().enumerate().map(line).collect::<String>());
    assert_eq!(text, "9 while (i < n) {\n10     i += 2;\n11 }\n");
}

#[test]
fn a_table_of_letters_all_as_wide_begins_with_its_numbers() {
    let line = |(down, line): (usize, &&str)| words(50., 700. - 12. * down as f64, 10., line).replace("/F", "/C");
    let lines = [
        "100     5     rent, all",
        "       70     meals (own)",
        "110           fuel, car",
    ];
    let whole: String = lines.iter().map(|line| format!("{line}\n")).collect();
    assert_eq!(written(&lines.iter().enumerate().map(line).collect::<String>()), whole);
}

#[test]
fn a_list_in_a_list_is_set_in() {
    let list = [
        (50., "1. Install"),
        (68., "a) Unpack, and look"),
        (80., "at what is there"),
        (86., "- check the sum"),
        (86., "- and the name"),
        (68., "b) Copy"),
        (50., "2. Run"),
        (30., "The list ends here."),
        (68., "a) This one is of its own."),
        (290., "- 3 -"),
    ];
    assert_eq!(
        written(&rows(&list)),
        "1. Install\n  a) Unpack, and look\n  at what is there\n    - check the sum\n    - and the name\n  b) Copy\n2. Run\nThe list ends \
         here.\na) This one is of its own.\n- 3 -\n"
    );
}

#[test]
fn a_space_that_moves_letters_together_parts_no_word() {
    let text = |shown: &str| written(&format!("BT /F 10 Tf 50 700 Td {shown} ET"));
    assert_eq!(text("[(ev ) 270 (al builtin)] TJ"), "eval builtin\n");
    assert_eq!(text("-2.3 Tw (ev al) Tj 0 Tw ( builtin) Tj"), "eval builtin\n");
    assert_eq!(text("-1.2 Tw (set tight) Tj"), "set tight\n");
}

#[test]
fn a_line_pulled_apart_to_fill_its_column_is_no_table() {
    let wide = |shown: &str| written(&format!("BT /F 10 Tf 13 Tw 50 700 Td ({shown}) Tj ET"));
    assert_eq!(wide("a short line set wide"), "a short line set wide\n");
    assert_eq!(wide("one line. And the next"), "one line. And the next\n");
    assert_eq!(wide("1 2 3 4"), "1\t2\t3\t4\n");
    assert_eq!(wide("O O O O"), "O\tO\tO\tO\n");
}

#[test]
fn a_small_number_set_high_is_a_power_or_names_a_note() {
    let raised = |base: &str, number: &str| {
        let shown = format!("({base}) Tj /F 7 Tf 4 Ts ({number}) Tj /F 10 Tf 0 Ts ( and on) Tj");
        let text = written(&format!("BT /F 10 Tf 50 700 Td {shown} ET"));
        text.trim_end().trim_end_matches(" and on").to_owned()
    };
    for (base, number, is) in [
        ("E = mc", "2", "E = mc^2"),
        ("10", "-24", "10^-24"),
        ("\\(a + b\\)", "2", "(a + b)^2"),
        ("Founded in 1995", "3", "Founded in 1995[3]"),
        ("as others say", "4,5", "as others say[4,5]"),
        ("the end.", "6", "the end.[6]"),
        ("of the US", "3", "of the US[3]"),
        ("a line of 5 km", "2", "a line of 5 km^2"),
    ] {
        assert_eq!(raised(base, number), is);
    }
}

#[test]
fn dots_that_lead_nowhere_stay() {
    let shown = |says: &str| written(&words(50., 700., 10., says)).trim_end().to_owned();
    for stays in ["print(\"Loading....\")", "So..... it goes on", "a .... b"] {
        assert_eq!(shown(stays), stays);
    }
    for (leads, is) in [("Preface ..... iv", "Preface … iv"), ("Parts ..... A-3", "Parts … A-3")] {
        assert_eq!(shown(leads), is);
    }
}

#[test]
fn signs_beside_a_script_read_from_the_right_are_read_as_they_are_seen() {
    // From the left, as the line stands: Hebrew, `latin`, Hebrew.
    let line = |latin: &str| {
        let latin = latin.replace('(', "\\(").replace(')', "\\)");
        let shown = format!("(dcba dcba dcba dcba ) Tj /F 10 Tf ({latin}) Tj /H 10 Tf ( ba) Tj");
        let written = written(&format!("BT /H 10 Tf 50 700 Td {shown} ET"));
        let written = written.trim_end().trim_start_matches("אב ");
        written.trim_end_matches(" אבגד").to_owned()
    };
    for same in [
        "50%",
        "$100",
        "-5",
        "C++",
        "https://a.org/x/",
        "(SLA)",
        "2026",
        "(03) 555",
    ] {
        assert_eq!(line(same), same);
    }
    // A hyphen that joins both, and a bracket around Hebrew.
    assert_eq!(
        written("BT /F 10 Tf 50 700 Td (API-) Tj /H 10 Tf (a dcba) Tj ET"),
        "אבגד א-API\n"
    );
    assert_eq!(written("BT /H 10 Tf 50 700 Td (\\(ba\\) dcba) Tj ET"), "אבגד (אב)\n");
}

#[test]
fn a_page_made_to_be_long_is_written_short() {
    let row = |down: usize, x: f64, says: &str| words(x, 800. - 1.5 * down as f64, 1., says);
    // Lists within lists without an end, and a listing whose words stand a thousand letters apart.
    let steps: String = (0..100).map(|at| row(at, 10. + 5. * at as f64, "- deeper")).collect();
    let far: String = (0..100).map(|at| row(at, 10., "is.") + &row(at, 580., "far")).collect();
    for page in [steps, far.replace("/F 1", "/C 1")] {
        let written = written(&page);
        assert!(written.len() < 100 * 100, "{} characters", written.len());
        assert_eq!(written.lines().count(), 100);
    }
}
