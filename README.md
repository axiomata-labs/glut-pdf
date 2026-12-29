# pdf

A plugin for [Glut](https://glut-ai.com): it reads PDF files for the model. Drop one into Glut's window or terminal,
name it with `@`, or let the model open one in your project with the tool it opens every file with.

- Pages come in the order they are read: columns one after the other, tables row by row, where an empty cell keeps its
  place, so a credit is not taken for a debit. Listings keep their indents, lists their depth.
- A document of more than ten pages is told by its table of contents first, and the model asks for the pages it needs.
- A scanned page comes as a picture where the model sees images. Of a page with a chart it is told so, and can ask for
  its picture.
- Words nobody sees on the page — white on white, under a black bar, tiny — are counted, and Glut tells the model.

## Install

```sh
glut plugin add axiomata-labs/glut-pdf
```

It needs Glut 0.7.0 or newer. In Glut itself: Settings → Plugins → *Add …* in the window, `/plugins add` in the
terminal.

Its rights are `read-pdf` and `pictures`: Glut reads the file itself, with every check a text file gets, and hands over
its bytes. The plugin never learns the file's path, remembers nothing from one call to the next, and reaches no file, no
command and no network. What it gives back goes to the model you picked, as with any file.

## What it cannot do

- It has no text recognition: a scan is a picture for a model that sees images, and nothing for one that does not. Words
  a scanner's own recognition has laid over the page are read, and counted as unseen, for that is what they are.
- A file that asks for a password stays closed.
- A PDF says where each letter stands and nothing of lines, columns or tables. The plugin goes by the gaps between them,
  and an unusual page may come out in an unusual order; the model can ask for its picture. A table of two columns of
  running text looks as two columns of a page do, and is read as those.
- It finds the usual ways to hide words, not every one. A file can name its letters other than they look, words painted
  with a pattern may pass where a line runs through them, and the title and the table of contents stand on no page at
  all. What a document says is never more than what a stranger wrote.
- A page that would take too long to paint, a map say, is read without a look at it. Words that are not surely seen
  there are counted as unseen.

## How it reads

[hayro](https://github.com/LaurenzV/hayro) takes the file apart and paints its pages, in Rust. `src/page.rs` gathers the
letters, `src/seen.rs` looks at a small picture of the page for those nobody sees (`src/effort.rs` says whether there is
time to paint it, `src/ground.rs` what is known without it). `src/layout.rs` puts them into rows and columns, and
`src/lines.rs` writes the rows, with `src/table.rs` for the cells of tables and `src/order.rs` for scripts read from the
right. `src/file.rs` holds the pages and the table of contents together, `src/plugin.rs` talks to Glut.

## Build

```sh
cargo test
cargo run --release --example read -- some.pdf 1 5       # the words of the pages 1 to 5
cargo run --release --example read -- some.pdf show 1 page.ppm
scripts/release.sh 0.1.0         # dist/plugin.wasm and dist/plugin.json (needs wasm32-wasip2, jq and python3)
glut plugin add ./dist           # try it from the folder
```

A tag `v0.1.0` publishes a release with both files (`.github/workflows/release.yml`). The interface in `wit/` is written
by `glut plugin wit wit`.

## Licence

MIT or Apache-2.0, as you like. `plugin.wasm` holds hayro (MIT or Apache-2.0) and the crates it needs, with the
typefaces of Foxit that stand in for those a file does not bring and Adobe's tables for Asian scripts, all under
permissive licences. Every release carries these in `THIRD-PARTY.txt`.
