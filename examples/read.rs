//! Reads a PDF as the plugin does: `read <file> [from] [to]` writes its words, `read <file> show <page> <out.ppm>` a
//! page.

use std::time::Instant;

use pdf::file::File;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).expect("the file");
    let began = Instant::now();
    let file = File::open(bytes).expect("a PDF");
    if args.get(2).is_some_and(|word| word == "show") {
        let picture = file.show(args[3].parse().unwrap(), 1568).expect("the page");
        eprintln!("{}x{} in {:?}", picture.width, picture.height, began.elapsed());
        let mut out = format!("P6\n{} {}\n255\n", picture.width, picture.height).into_bytes();
        out.extend(picture.points);
        return std::fs::write(&args[4], out).expect("written");
    }
    let about = file.about();
    eprintln!(
        "{:?}, {} pages, opened in {:?}",
        about.title,
        about.pages,
        began.elapsed()
    );
    for entry in &about.contents {
        eprintln!("{}{} {}", "  ".repeat(entry.level.into()), entry.name, entry.page);
    }
    let page = |at: usize, or: u32| args.get(at).map_or(or, |page| page.parse().expect("a page"));
    let (mut at, last) = ((page(2, 1), 0), page(3, about.pages));
    let began = Instant::now();
    loop {
        let stretch = file.read(at, last, 27_000).expect("read");
        for piece in stretch.pieces {
            println!(
                "== {} scanned {} drawn {} hidden {}",
                piece.page, piece.scanned, piece.drawn, piece.hidden
            );
            println!("{}", piece.text);
        }
        match stretch.next.filter(|next| next.0 <= last) {
            Some(next) => at = next,
            None => break,
        }
    }
    eprintln!("read in {:?}", began.elapsed());
}
