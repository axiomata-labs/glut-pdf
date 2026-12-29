//! PDF files written by hand, so each test shows on which marks of a page it stands.

// Each file of tests uses some of it.
#![allow(dead_code)]

/// A page: what is painted on it, and what its dictionary says beside.
pub struct Sheet {
    pub paints: String,
    pub says: &'static str,
    /// What its resources hold beside the typefaces.
    pub brings: String,
}

/// A page of A4's width and height, with the typefaces `/F` (Helvetica), `/B` (its bold), `/C` (Courier), `/H` (Hebrew)
/// and `/V` (written from above, two bytes a letter).
pub fn sheet(paints: impl Into<String>) -> Sheet {
    Sheet {
        paints: paints.into(),
        says: "/MediaBox [0 0 595 842]",
        brings: String::new(),
    }
}

/// A stream object with `says` in its dictionary.
pub fn stream(says: &str, holds: &str) -> String {
    format!("<< {says} /Length {} >>\nstream\n{holds}\nendstream", holds.len())
}

/// `words` from `x`, `y` on, in points from the lower left corner.
pub fn words(x: f64, y: f64, size: f64, words: &str) -> String {
    let words = words.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
    format!("BT /F {size} Tf {x} {y} Td ({words}) Tj ET\n")
}

/// The object a page is: the first page is `page(0)`.
pub fn page(index: usize) -> usize {
    FIRST_PAGE + index * 2
}

/// The first object free for what a test adds of its own.
pub fn free(sheets: usize) -> usize {
    page(sheets)
}

const FIRST_PAGE: usize = 10;

/// A file of `sheets`. `root` is said in its catalog, `trailer` in its trailer, and `more` are objects from [`free`]
/// on.
pub fn file(sheets: &[Sheet], root: &str, trailer: &str, more: &[String]) -> Vec<u8> {
    let kids: String = (0..sheets.len()).map(|at| format!("{} 0 R ", page(at))).collect();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {root} >>"),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", sheets.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_owned(),
        // Letters of Hebrew by their codes, as a file that names them brings them.
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding /Differences [97 /afii57664 \
         /afii57665 /afii57666 /afii57667] >> >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica /Encoding /Identity-V /DescendantFonts [7 0 R] /ToUnicode \
         8 0 R >>"
            .to_owned(),
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Helvetica /CIDSystemInfo << /Registry (Adobe) /Ordering \
         (Identity) /Supplement 0 >> /DW 1000 >>"
            .to_owned(),
        stream(
            "",
            "1 begincodespacerange <0000> <FFFF> endcodespacerange 1 beginbfrange <0020> <007E> <0020> endbfrange",
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_owned(),
    ];
    for (at, sheet) in sheets.iter().enumerate() {
        let content = page(at) + 1;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R {} /Resources << /Font << /F 3 0 R /B 4 0 R /H 5 0 R /V 6 0 R /C 9 0 R >> {} >> \
             /Contents {content} 0 R >>",
            sheet.says, sheet.brings
        ));
        objects.push(stream("", &sheet.paints));
    }
    objects.extend_from_slice(more);
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut places = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n", at + 1).bytes());
        // One byte a letter, as WinAnsi has it.
        out.extend(
            object
                .chars()
                .map(|letter| u8::try_from(letter).expect("a letter of Latin-1")),
        );
        out.extend(b"\nendobj\n");
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for place in places {
        out.extend(format!("{place:010} 00000 n \n").bytes());
    }
    let size = objects.len() + 1;
    out.extend(format!("trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{table}\n%%EOF\n").bytes());
    out
}
